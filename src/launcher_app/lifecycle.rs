use super::*;

impl Launcher {
    pub(super) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_providers(cc, providers::Providers::local(ui_profile::enabled()))
    }

    pub(crate) fn with_providers(cc: &eframe::CreationContext<'_>, providers: providers::Providers) -> Self {
        let profiling = ui_profile::enabled();
        window_placement::center_on_start(cc);
        providers.design.install(&cc.egui_ctx);
        let (tx, rx) = channel();
        let mark = {
            let img = image::load_from_memory(include_bytes!("../../assets/logo.png")).unwrap().to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            cc.egui_ctx.load_texture("mark", egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), egui::TextureOptions::LINEAR)
        };
        let art = skin::artwork(&cc.egui_ctx);
        let (tray, tray_error) = if profiling {
            (None, None)
        } else {
            match tray::Tray::new(cc) {
                Ok(tray) => (Some(tray), None),
                Err(error) => (None, Some(error)),
            }
        };
        let mut config = providers.settings.load();
        providers.theme.apply(&cc.egui_ctx, config.theme);
        let settings_state = providers::settings_state::SettingsState::new(&config);
        let repaint = cc.egui_ctx.clone();
        let provider_events = providers.web.events.subscribe_providers(Some(Arc::new(move || repaint.request_repaint())));
        i18n::catalog::set_language(config.language);
        if let Some(base) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            // Settings moved over from the former data folder still point into it.
            for p in [&mut config.cache_dir, &mut config.local_cache] {
                *p = runtime::migrate_data_path(p, &base);
            }
        }
        if !config.engine_v2 {
            // The World engine is the default now: its shader build takes minutes, not hours.
            config.engine = engine::WORLD.to_string();
            config.engine_v2 = true;
        }
        let fresh_cache = config.cache_dir.trim().is_empty();
        if fresh_cache {
            config.cache_dir = game::default_cache();
        }
        let game_ok = !config.game_path.is_empty() && valid_game(std::path::Path::new(&config.game_path));
        let game_checks = if game_ok { providers.files.quick_check(std::path::Path::new(&config.game_path)) } else { Vec::new() };
        if game_ok {
            game_files::remember_game_folder(&mut config.recent_game_folders, &config.game_path);
        } else {
            config.recent_game_folders.truncate(6);
        }
        let game_edit = config.game_path.clone();
        let sys = providers.hardware.system();
        let sync_diagnostics = profiling || std::env::args().any(|a| a.starts_with("--screenshot="));
        let (last_log, last_perf) = if sync_diagnostics { perf::last_diagnostics() } else { (Vec::new(), None) };
        let l = Launcher {
            providers: providers.clone(),
            command_bus: providers::commands::CommandBus::new(cc.egui_ctx.clone()),
            ui_state: Default::default(),
            module_lifecycle: Default::default(),
            settings_state,
            config_revision: 0,
            provider_events,
            ui_profile: ui_profile::UiProfile::new(),
            benchmark_auto_intro: false,
            benchmark_live_world: false,
            benchmark_world_profile: false,
            page: Page::Play,
            settings_return: Page::Play,
            tools_return: Page::Session,
            motion: motion::MotionController::default(),
            settings_search: String::new(),
            // in the past: the first frame is fully drawn (no fade-in), even if frames are throttled
            page_at: Instant::now() - std::time::Duration::from_secs(1),
            started: Instant::now(),
            config,
            engine_picker: engine_picker::Picker::new(providers.engines.clone()),
            runtime: RuntimeState {
                capabilities: Default::default(),
                runtime_dir: None,
                runtime_note: "Looking for the engines…".into(),
                world_dir: None,
                world_hash: None,
                runtime_hash: None,
                world_translator: None,
                local_translator: None,
                local_hash: None,
                local_desc: String::new(),
                gpu_name: sys.gpu.clone(),
                driver: sys.driver.clone(),
            },
            updates: UpdateState {
                catalog: Default::default(),
                update: None,
                update_note: providers.updates.staged().map(|version| i18n::catalog::message("update.staged", &[("version", &version.to_string())])).unwrap_or_default(),
                update_busy: false,
                checking_update: false,
                manual_update_check: false,
                prompt_update: false,
                restart_after_update: false,
            },
            diagnostics: DiagnosticsState {
                report_note: String::new(),
                crash_report: None,
                crash_prompt: false,
                crash_log: None,
                stop_reason: None,
                report_copied: None,
                diagnostic_launch_pending: std::env::args().any(|arg| arg == "--launch-diagnostics" || arg == "--launch-diagnostics-debug"),
                perf: last_perf,
                run_tod: None,
            },
            wizard: WizardState {
                step: 0,
                search: None,
                search_started: None,
                found_games: Vec::new(),
                search_end: None,
                setup_notes: Vec::new(),
            },
            build: None,
            header: None,
            header_for: None,
            presence: (providers.presence)(),
            presence_last: None,
            run_started: 0,
            play_after_build: false,
            prep_skip: false,
            game_ok,
            game_checks,
            eta: flow::Eta::default(),
            eta_secs: None,
            world_progress: None,
            cache_free: None,
            journal: None,
            journal_poll_pending: false,
            cache_poll_pending: false,
            game_edit,
            folder_note: (String::new(), true),
            folder_busy: false,
            settings_tab: 0,
            monitors: providers.hardware.monitors(),
            dd: None,
            dd_scroll: 0,
            running: None,
            stop: None,
            logs: Default::default(),
            fps: None,
            shader: None,
            pipelines: None,
            status: String::new(),
            confirm_precompile: false,
            play_check: PlayCheck::Idle,
            play_archive_policy: None,
            launch_failed: false,
            copied_at: None,
            tx,
            rx,
            mark,
            art,
            shot: std::env::args().find_map(|a| a.strip_prefix("--screenshot=").map(|p| (p.to_string(), 0))),
            save_note: String::new(),
            play_since: None,
            play_visibility: play_visibility::PlayVisibility::default(),
            tray,
            tray_error,
            hidden_to_tray: false,
            verify: None,
            verify_busy: false,
            saves: None,
            backups: None,
            save_listing_generation: 0,
            saves_busy: false,
            saves_msg: String::new(),
            crashes: None,
            crashes_busy: false,
            log_filter: String::new(),
            last_log,
            run_log: None,
            fps_control_file: None,
            play_output: None,
            page_bottom: 0.,
            tuning_at_start: None,
            shot_wait: 0,
            pause: Arc::new(AtomicBool::new(false)),
            name_edit: String::new(),
        };
        if fresh_cache {
            l.save();
        }
        if !profiling { l.unpack_runtime(); }
        let mut l = l;
        if !sync_diagnostics {
            let tx = l.tx.clone();
            let ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || {
                let (lines, report) = perf::last_diagnostics();
                if tx.send(Message::StartupDiagnostics(lines, report)).is_ok() { ctx.request_repaint(); }
            });
        }
        if !profiling && !benchmark_ui::selected() && l.config.auto_update && l.updates.update_note.is_empty() {
            l.check_update_on_startup();
        }
        l.name_edit = l.config.player_name.clone();
        // `--page=settings` opens Settings on its Display tab (`--tab=game|display|options|about`)
        if std::env::args().any(|a| a == "--page=settings") {
            l.page = Page::Settings;
            l.settings_tab = 1;
        }
        if let Some(t) = std::env::args().find_map(|a| a.strip_prefix("--tab=").map(str::to_string)) {
            l.settings_tab = providers::navigation::tab_index(&t).unwrap_or(l.settings_tab);
        }
        // A setup from before the wizard skips it; one left mid-way resumes where it was.
        if !l.config.wizard_done && l.game_ok && l.config.wizard_step.is_none() {
            l.config.wizard_done = true;
            l.save();
        }
        if !l.config.wizard_done {
            l.wizard.step = resume_step(l.config.wizard_step, l.game_ok);
            if !std::env::args().any(|a| a.starts_with("--page=")) {
                l.page = Page::Welcome;
            }
        }
        // `--page=<name>` opens a page (screenshots, support); `--wizard=N` a wizard step.
        if let Some(p) = std::env::args().find_map(|a| a.strip_prefix("--page=").map(str::to_string)) {
            l.page = providers::modules::ModuleRegistry::route(&p).unwrap_or(l.page);
            if crate::view::is_tools_page(l.page) && l.page != Page::Logs { l.tools_return = l.page; }
            match l.page {
                Page::Saves => l.refresh_saves(),
                Page::Verify => l.run_verify(),
                Page::Logs => l.refresh_crashes(),
                _ => {}
            }
        }
        if let Some(n) = std::env::args().find_map(|a| a.strip_prefix("--wizard=").and_then(|n| n.parse().ok())) {
            l.page = Page::Welcome;
            l.wizard.step = n;
        }
        if !profiling && l.local_selected() { l.refresh_local(); }
        if !profiling && l.shot.is_some() && std::env::args().any(|a| a == "--engine-picker") { l.open_engine_picker(); }
        if !profiling && l.shot.is_some() {
            if let Some(preview) = std::env::args().find_map(|arg| {
                arg.strip_prefix("--play-check-preview=").map(str::to_owned)
                    .or_else(|| (arg == "--play-check-preview").then(|| "choose".to_owned()))
            }) {
                // Visual QA only. No verification worker or game is started.
                l.play_check = match preview.as_str() {
                    "checking" => PlayCheck::Checking { skip_preparation: false },
                    "problems" => {
                        l.verify = Some(verify::Report { findings: vec![verify::Finding {
                            level: verify::Level::Bad, title: "levels.rpf: example read error".into(),
                            detail: "Screenshot preview of a verification finding.".into(), path: None,
                        }], ..Default::default() });
                        PlayCheck::Problems { skip_preparation: false, count: 1 }
                    },
                    _ => PlayCheck::Choose { skip_preparation: false },
                };
            }
        }
        ui_profile::configure(&mut l);
        l
    }

    fn presence_now(&mut self) -> Option<discord::Activity> {
        if !self.config.discord {
            return None;
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        // Preserve the existing active-run lifecycle; expose only its elapsed time.
        self.running?;
        if self.run_started == 0 {
            self.run_started = now;
        }
        Some(discord::Activity { start: self.run_started })
    }

    fn update_presence(&mut self) {
        let want = self.presence_now();
        if want.is_none() {
            self.run_started = 0;
        }
        if want != self.presence_last {
            self.presence.set(want.clone());
            self.presence_last = want;
        }
    }
}

impl eframe::App for Launcher {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // opaque: a transparent window showed whatever was behind it when frames were late
        // (another D3D12 app holding the GPU); BG_000
        [22. / 255., 16. / 255., 33. / 255., 1.]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut timing = self.ui_profile.begin_frame();
        if i18n::catalog::language() != self.config.language { i18n::catalog::set_language(self.config.language); }
        self.pump(ctx);
        if !ui_profile::enabled() && !self.hidden_to_tray && !self.managed_selected() {
            let target = self.capability_target();
            self.runtime.capabilities.tick(target, ctx);
        }
        if self.diagnostics.diagnostic_launch_pending && !self.launch_modal_open() {
            // Discovery and translator fingerprint are asynchronous. Wait until
            // the normal Play path can validate the correct engine/cache.
            let fingerprint_ready = if self.managed_selected() { true } else if self.local_selected() {
                self.runtime.local_translator.is_some()
            } else {
                self.runtime.world_translator.is_some()
            };
            if self.engine_ready() && (!self.world_selected() || fingerprint_ready) {
                self.diagnostics.diagnostic_launch_pending = false;
                self.start(RunKind::Play);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
        }
        self.follow_game(ctx);
        self.update_presence();
        if !self.hidden_to_tray&&!ui_profile::enabled()&&self.providers.theme.tick(ctx,self.config.theme){
            self.ui_state.invalidate_native();
        }
        if !self.hidden_to_tray&&!ui_profile::enabled()&&!self.modal_state().blocks()&&self.dd.is_none()
            &&!ctx.wants_keyboard_input()&&!ctx.memory(|m|m.any_popup_open())
            &&ctx.input(|i|i.events.is_empty()&&!i.pointer.any_down())
            &&self.providers.presentation.refresh(false){
            self.ui_state.invalidate_native();ctx.request_repaint();
        }
        self.sync_ui_state();
        self.sync_module_lifecycle();
        if self.hidden_to_tray {
            // Rendering can stop entirely. Output collection/file writes run
            // on the pipe readers; the tray and completion watcher wake us.
            if let Some(timer) = timing.as_mut() { timer.events_finished(); }
            self.ui_profile.finish_frame(ctx, timing, self.config.language, self.config.reduced_motion);
            return;
        }
        self.refresh_header(ctx);
        if let Some(timer) = timing.as_mut() { timer.events_finished(); }
        self.draw(ctx);
        self.draw_update_prompt(ctx);
        if ctx.input(|i| !i.events.is_empty()) { self.sync_ui_state(); self.sync_module_lifecycle(); }
        if let Some(timer) = timing.as_mut() { timer.draw_finished(); }
        self.screenshot(ctx);
        self.ui_profile.finish_frame(ctx, timing, self.config.language, self.config.reduced_motion);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Invalidate worker wake handles before stopping the child process.
        let _ = self.module_lifecycle.stop();
        drop(self.tray.take());
        self.stop_run();
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}
