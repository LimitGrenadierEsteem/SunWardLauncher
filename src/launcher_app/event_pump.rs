use super::*;


#[path = "event_pump/run_ended.rs"]
mod run_ended;

/// Follow-up application actions are dispatched after the message's state
/// transition, in order, before the next queued message is processed.
enum AppCommand {
    SaveConfig,
    WritePrepStamp { deferred: bool },
    ResumePlay { skip: bool, policy: ArchivePolicy },
    ConfirmWizardPlay,
    RestartIntoUpdate,
    ProbeTranslator,
    UseFolder { path: PathBuf, verify: FolderVerification },
    RefreshLocal,
    RefreshSaves { slot: Option<String> },
}

impl AppCommand {
    fn after_preparation(pending: Option<PendingPlay>) -> Result<Self, &'static str> {
        match pending {
            Some(PendingPlay::Authorized(policy)) => Ok(Self::ResumePlay { skip: true, policy }),
            Some(PendingPlay::ConfirmWizard) => Ok(Self::ConfirmWizardPlay),
            None => Err("Launch continuation lost its file-check authorization. Press Play to start a new request."),
        }
    }
}

enum FolderVerification {
    WelcomeOnly,
    Always,
}

impl Launcher {
    fn execute_app_command(&mut self, command: AppCommand, ctx: &egui::Context) {
        match command {
            AppCommand::SaveConfig => self.save(),
            AppCommand::WritePrepStamp { deferred } => {
                let cache = self.scarlett_cache();
                let stamp = self.prep_stamp();
                let result = if deferred { prep::write_deferred(&cache, &stamp) } else { prep::write(&cache, &stamp) };
                if let Err(e) = result {
                    self.log(format!("Cannot save preparation state: {e}"), LogKind::Error);
                }
            }
            AppCommand::ResumePlay { skip, policy } => {
                self.authorized_play(skip, policy);
            }
            AppCommand::ConfirmWizardPlay => self.start_selected_game(true),
            AppCommand::RestartIntoUpdate => self.restart_into_update(ctx),
            AppCommand::ProbeTranslator => {
                let (tx, exe) = (self.tx.clone(), runtime::scarlett_exe());
                let provider = self.providers.runtime.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Message::Translator(None, provider.fingerprint(&exe)));
                });
            }
            AppCommand::UseFolder { path, verify } => {
                self.use_folder(path);
                if matches!(verify, FolderVerification::Always)
                    || (self.page == Page::Welcome && self.game_ok)
                {
                    self.run_verify();
                }
            }
            AppCommand::RefreshLocal => self.refresh_local(),
            AppCommand::RefreshSaves { slot } => {
                self.refresh_saves();
                if let Some(slot) = slot {
                    self.list_backups(&slot);
                }
            }
        }
    }

    fn poll_filesystem(&mut self, ctx: &egui::Context) {
        if !self.game_ok {
            self.journal = None;
        } else if !self.journal_poll_pending && self.journal.is_none_or(|(t, _)| t.elapsed().as_secs() >= 2) {
            let path = PathBuf::from(&self.config.game_path);
            let (provider, tx, ctx) = (self.providers.files.clone(), self.tx.clone(), ctx.clone());
            self.journal_poll_pending = std::thread::Builder::new().name("journal-poll".into()).spawn(move || {
                let value = provider.journal_len(&path);
                if tx.send(Message::JournalPolled(path, value)).is_ok() { ctx.request_repaint(); }
            }).is_ok();
        }
        if !self.cache_poll_pending && self.cache_free.is_none_or(|(t, _)| t.elapsed().as_secs() >= 3) {
            let path = PathBuf::from(self.config.cache_dir.trim());
            let (provider, tx, ctx) = (self.providers.files.clone(), self.tx.clone(), ctx.clone());
            self.cache_poll_pending = std::thread::Builder::new().name("cache-space-poll".into()).spawn(move || {
                let value = provider.free_space(&path);
                if tx.send(Message::CacheSpacePolled(path, value)).is_ok() { ctx.request_repaint(); }
            }).is_ok();
        }
    }

    pub(super) fn pump(&mut self, ctx: &egui::Context) {
        // eframe may suspend App::update while hidden. Output workers keep the
        // complete file and a bounded newest tail; drain that tail on resuming.
        let output_changed = self.drain_play_output(false);
        self.poll_filesystem(ctx);
        use crate::providers::web::events::Event;
        let mut provider_changed = false;
        for event in self.provider_events.drain() {
            match event {
                Event::ConfigChanged(change) => {
                    self.config_revision = self.config_revision.max(change.revision);
                }
                Event::ResyncRequired => {
                    // Views already read provider snapshots on demand; recover
                    // the latest committed local revision after queue overflow.
                    self.config_revision = self.settings_state.revision();
                }
                Event::UiStateChanged(_) => continue,
                Event::CatalogChanged | Event::AccountChanged | Event::CloudConfigChanged => {}
            }
            provider_changed = true;
        }
        let mut native_changed = false;
        let mut budget_exhausted = false;
        let started = Instant::now();
        // Bound each pass without dequeuing messages that cannot be handled.
        for index in 0..128 {
            let Ok(message) = self.rx.try_recv() else { break };
            // Only pure assignments or already-ignored events may be skipped.
            // Shader ETA samples and all lifecycle events retain FIFO semantics.
            let redundant = match &message {
                Message::World { done, left } => self.world_progress == Some((*done, *left)),
                Message::Pipelines(n) => self.pipelines == Some(*n),
                Message::Fps(_) => self.running != Some(RunKind::Play),
                _ => false,
            };
            if !redundant {
                native_changed = true;
                for command in self.handle_message(message, ctx) {
                    self.execute_app_command(command, ctx);
                }
            }
            if index == 127 || started.elapsed() >= std::time::Duration::from_millis(4) {
                budget_exhausted = true;
                break;
            }
        }
        if native_changed { self.ui_state.invalidate_native(); }
        // Even a full batch of redundant events must wake the next pass.
        if output_changed || provider_changed || native_changed || budget_exhausted { ctx.request_repaint(); }
    }

    fn handle_message(&mut self, message: Message, ctx: &egui::Context) -> Vec<AppCommand> {
        let mut commands = Vec::new();
        match message {
            Message::JournalPolled(path, value) => {
                self.journal_poll_pending = false;
                if self.game_ok && path == PathBuf::from(&self.config.game_path) {
                    self.journal = Some((Instant::now(), value));
                }
            }
            Message::CacheSpacePolled(path, value) => {
                self.cache_poll_pending = false;
                if path == PathBuf::from(self.config.cache_dir.trim()) {
                    self.cache_free = Some((Instant::now(), value));
                }
            }
            Message::StartupDiagnostics(lines, report) => {
                if self.play_since.is_none() && self.run_log.is_none() {
                    self.last_log = lines;
                    if !benchmark_ui::selected() { self.diagnostics.perf = report; }
                }
            }
            Message::CrashDiagnostics { session, report, crash, lines, reason } => {
                if self.play_since == session && self.running != Some(RunKind::Play) {
                    self.last_log = lines;
                    self.diagnostics.crash_report = report;
                    self.diagnostics.crash_log = Some(crash);
                    self.diagnostics.crash_prompt = true;
                    self.diagnostics.stop_reason = reason.clone();
                    if self.running.is_none() && !self.launch_failed {
                        if let Some(r) = &reason { self.status = r.clone(); }
                        else if self.diagnostics.crash_report.is_some() { self.status = "The game crashed - a report was saved.".into(); }
                    }
                    if let Some(r) = reason { self.log(r, LogKind::Error); }
                }
            }
            Message::SessionDiagnostics(session, lines, report) => {
                if self.play_since == session && self.running != Some(RunKind::Play) {
                    self.last_log = lines;
                    if let Some(p) = report {
                        if let Some(l) = p.line() { self.log(format!("Performance: {l}"), LogKind::Info); }
                        self.diagnostics.perf = Some(p);
                    }
                }
            }
            Message::Log(t, k) => {
                parse_line(&t, &self.tx);
                if self.running == Some(RunKind::Play) {
                    if let Some(output) = &self.play_output {
                        output.write_line(&t);
                    }
                }
                self.log(t, k);
            }
            Message::Fps(f) => {
                // A drained tail can enqueue telemetry after Ended was
                // queued. Do not revive a completed session's live FPS pill.
                if self.running == Some(RunKind::Play) {
                    self.fps = Some(f);
                    self.status = format!("Running  ·  {f:.1} fps");
                }
            }
            Message::Shader { done, total, secs } => {
                self.shader = Some((done, total, secs));
                self.eta_secs = self.eta.remaining_secs(done, total, secs);
            }
            Message::World { done, left } => self.world_progress = Some((done, left)),
            Message::Pipelines(n) => self.pipelines = Some(n),
            Message::Ended { kind, code, output_complete, stop_requested, wait_error } => {
                self.handle_run_ended(kind, code, output_complete, stop_requested, wait_error, ctx, &mut commands);
            }
            Message::Build(p) => self.build = Some(p),
            Message::BuildEnded(r) => {
                if self.running != Some(RunKind::Precompile) { return commands; }
                self.running = None;
                if let Some(path) = self.fps_control_file.take() {
                    let _ = std::fs::remove_file(path);
                }
                self.stop = None;
                let then_play = std::mem::take(&mut self.play_after_build);
                let policy = self.play_archive_policy.take();
                let ok = r.is_ok();
                let deferred = matches!(&r, Ok(shaderbuild::BuildCompletion::AwaitingInventory(_)));
                match r {
                    Ok(completion) => {
                        let note = match completion {
                            shaderbuild::BuildCompletion::Prepared(note)
                            | shaderbuild::BuildCompletion::AwaitingInventory(note) => note,
                        };
                        // Deferred recording is not a completed pipeline build.
                        if !deferred {
                            if let Some(b) = &mut self.build {
                                b.phase = b.phases;
                                b.name = "Done";
                                b.overall = 1.;
                                b.done = b.total;
                            }
                        }
                        if self.world_selected() {
                            commands.push(AppCommand::WritePrepStamp { deferred });
                        }
                        if self.managed_selected() {
                            let id = self.config.managed_engine.clone();
                            self.config.managed_shaders.insert(id.clone(), id);
                        } else if self.world_selected() && self.local_selected() {
                            self.config.local_shaders_hash = self.shader_key();
                        } else if self.world_selected() {
                            self.config.world_shaders_hash = self.shader_key();
                        } else {
                            self.config.shaders_hash = self.runtime.runtime_hash.clone().unwrap_or_default();
                        }
                        commands.push(AppCommand::SaveConfig);
                        self.log(format!("Shader build ended. {note}"), LogKind::Info);
                        self.status = note;
                    }
                    Err(e) => {
                        self.log(format!("Shader build ended. {e}"), LogKind::Error);
                        self.status = e;
                    }
                }
                if then_play && (ok || self.prep_skip) {
                    if !ok {
                        self.log("Preparation skipped this time; shaders compile in game. The next Play prepares again.", LogKind::Info);
                    }
                    self.prep_skip = false;
                    match AppCommand::after_preparation(policy) {
                        Ok(command) => commands.push(command),
                        Err(error) => {
                            self.launch_failed = true;
                            self.status = error.into();
                            self.log(self.status.clone(), LogKind::Error);
                        }
                    }
                } else {
                    self.prep_skip = false;
                    if then_play && !ok { self.launch_failed = true; }
                }
            }
            Message::RuntimeReady(r) => match r {
                Ok(found) => {
                    self.runtime.runtime_note = found.dir.display().to_string();
                    self.runtime.world_dir = found.world.is_some().then(|| found.dir.clone());
                    if found.world.is_some() {
                        commands.push(AppCommand::ProbeTranslator);
                    }
                    self.runtime.world_hash = found.world;
                    self.runtime.runtime_hash = found.classic;
                    self.runtime.runtime_dir = Some(found.dir);
                }
                Err(e) => {
                    self.runtime.runtime_note = e;
                    self.log(self.runtime.runtime_note.clone(), LogKind::Error);
                }
            },
            Message::EngineMetadata(repo, result) => {
                if let Some(repo) = self.engine_picker.received(repo, result) {
                    if engine_registry::remember_source(&mut self.config.engine_sources, &repo) {
                        commands.push(AppCommand::SaveConfig);
                    }
                }
            },
            Message::EngineDownload(got, total) => self.engine_picker.progress(got, total),
            Message::EngineInstalled(result) => self.engine_picker.finished(result),
            Message::UpdateFound(r) => { self.updates.checking_update = false; self.updates.update = None; match r {
                Ok(Some(rel)) => {
                    self.log(format!("Update available: {} ({})", rel.version, rel.page), LogKind::Info);
                    self.updates.prompt_update = self.updates.manual_update_check || (self.config.auto_update && self.config.skipped_update_version != rel.version);
                    self.updates.update = Some(rel); self.updates.update_note.clear();
                }
                Ok(None) => self.updates.update_note = format!("You have the newest launcher (v{VERSION})."),
                Err(e) => self.updates.update_note = i18n::catalog::message("update.check_error",&[("error",&e.to_string())]),
            } },
            Message::ReleaseCatalog(result) => self.receive_release_catalog(result),
            Message::ReleaseNotes(version, digest, result) => self.receive_release_notes(version, digest, result),
            Message::UpdateProgress(got, total) => {
                self.updates.update_note = if total > 0 { format!("Downloading… {} of {}", game::human(got), game::human(total)) } else { format!("Downloading… {}", game::human(got)) };
            }
            Message::UpdateDone(r) => {
                self.updates.update_busy = false;
                let restart = std::mem::take(&mut self.updates.restart_after_update) && r.is_ok();
                self.updates.update_note = match r {
                    Ok(v) => i18n::catalog::message("update.downloaded",&[("version",&v.to_string())]),
                    Err(e) => format!("Update failed: {e}"),
                };
                self.log(self.updates.update_note.clone(), LogKind::Info);
                if restart {
                    commands.push(AppCommand::RestartIntoUpdate);
                }
            }
            Message::Picked(p) => {
                self.folder_busy = false;
                if let Some(p) = p {
                    commands.push(AppCommand::UseFolder { path: p, verify: FolderVerification::WelcomeOnly });
                }
            }
            Message::PickedExe(p) => {
                if let Some(p) = p.filter(|_| !self.engine_selection_locked()) {
                    self.invalidate_save_listing();
                    self.config.local_exe = p.display().to_string();
                    self.config.runtime_mode = LOCAL.into();
                    self.config.engine = engine::WORLD.into();
                    commands.push(AppCommand::SaveConfig);
                    commands.push(AppCommand::RefreshLocal);
                }
            }
            Message::PickedCache(p) => {
                if let Some(p) = p {
                    self.config.local_cache = p.display().to_string();
                    commands.push(AppCommand::SaveConfig);
                }
            }
            Message::Local(path, hash, desc) => {
                if std::path::Path::new(self.config.local_exe.trim()) == path {
                    self.runtime.local_hash = hash;
                    self.runtime.local_desc = desc;
                }
            }
            Message::Translator(path, t) => {
                match path {
                    Some(path) if std::path::Path::new(self.config.local_exe.trim()) == path => self.runtime.local_translator = t,
                    Some(_) => {},
                    None => self.runtime.world_translator = t,
                }
            }
            Message::GameFound(p) => {
                if !self.wizard.found_games.contains(&p) {
                    self.wizard.found_games.push(p);
                }
                // the first one found is taken when no folder is set yet (Browse still changes it)
                if !self.game_ok && self.wizard.found_games.len() == 1 {
                    commands.push(AppCommand::UseFolder { path: self.wizard.found_games[0].clone(), verify: FolderVerification::Always });
                }
            }
            Message::SearchEnded(done) => {
                self.wizard.search = None;
                self.wizard.search_end = Some(done);
            }
            Message::Verified(path, r) => {
                self.verify_busy = false;
                let current = path == PathBuf::from(&self.config.game_path);
                let resume = self.play_check.completed(current, r.problems());
                if !current { return commands; }
                self.refresh_game_checks();
                self.log(format!("Verify game files: {} problem(s){}", r.problems(), if r.pack_problem { "; pack\\ is incomplete or split" } else { "" }), if r.problems() > 0 { LogKind::Warning } else { LogKind::Info });
                self.verify = Some(r);
                if let Some(skip) = resume {
                    commands.push(AppCommand::ResumePlay { skip, policy: ArchivePolicy::Verified });
                }
            }
            Message::Saves(r) => {
                self.saves_busy = false;
                self.saves = Some(r);
            }
            Message::Backups(generation, slot, r) => {
                if generation == self.save_listing_generation { self.backups = Some((slot, r)); }
            },
            Message::SavesDone(r) => {
                self.saves_busy = false;
                self.saves_msg = match r {
                    Ok(t) => t.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("Done.").trim().to_string(),
                    Err(e) => format!("Failed: {e}"),
                };
                self.log(format!("Saves: {}", self.saves_msg), LogKind::Info);
                let slot = self.backups.as_ref().map(|(s, _)| s.clone());
                commands.push(AppCommand::RefreshSaves { slot });
            }
            Message::Crashes(r) => {
                self.crashes_busy = false;
                self.crashes = Some(r);
            }
        }
        commands
    }
}

#[cfg(test)]
mod launch_continuation_tests {
    use super::*;

    #[test]
    fn authorized_preparation_resumes_once_with_original_policy() {
        for policy in [ArchivePolicy::Required, ArchivePolicy::Verified, ArchivePolicy::Skipped] {
            let mut pending = Some(PendingPlay::Authorized(policy));
            assert!(matches!(AppCommand::after_preparation(pending.take()),
                Ok(AppCommand::ResumePlay { skip: true, policy: actual }) if actual == policy));
            assert!(AppCommand::after_preparation(pending.take()).is_err());
        }
    }
    #[test]
    fn wizard_confirmation_requires_explicit_pending_request() {
        let mut pending = Some(PendingPlay::ConfirmWizard);
        assert!(matches!(AppCommand::after_preparation(pending.take()), Ok(AppCommand::ConfirmWizardPlay)));
        assert!(AppCommand::after_preparation(pending.take()).is_err());
    }
}
