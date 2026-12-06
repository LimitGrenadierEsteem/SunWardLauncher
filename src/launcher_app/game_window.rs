use super::*;

impl Launcher {
    /// Loads the header picture from the game folder when the folder changed (`art::from_game`).
    pub(super) fn refresh_header(&mut self, ctx: &egui::Context) {
        let want = if self.game_ok { Some(self.config.game_path.clone()) } else { None };
        if self.header_for == want {
            return;
        }
        self.header_for = want.clone();
        self.header = want.and_then(|g| art::from_game(std::path::Path::new(&g))).map(|img| ctx.load_texture("game-art", img, egui::TextureOptions::LINEAR));
    }

    /// `--screenshot=FILE` renders the window to a PNG (the launcher's own framebuffer, so
    /// nothing in front of it can end up in the picture), then exits.
    pub(super) fn screenshot(&mut self, ctx: &egui::Context) {
        let busy = self.verify_busy || self.saves_busy || self.crashes_busy || self.runtime.local_desc.is_empty() && self.local_ok()
            || self.engine_picker.screenshot_waits_for_metadata();
        let Some((path, frames)) = &mut self.shot else { return };
        *frames += 1;
        if *frames == 90 && busy {
            *frames = 89; // wait for the page's background work (up to the cap below)
            self.shot_wait += 1;
        }
        if *frames == 90 || self.shot_wait > 2400 {
            self.shot_wait = 0;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = image {
            let ppp = ctx.pixels_per_point();
            let _ = ppp;
            let [w, h] = img.size;
            if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, img.as_raw().to_vec()) {
                let _ = buf.save(&*path);
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }

    pub(super) fn restore_launcher(&mut self, ctx: &egui::Context) {
        self.hidden_to_tray = false;
        if let Some(tray) = &self.tray {
            tray.restore();
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    /// Register the recovery icon first. If Explorer refuses it, never
    /// automatically hide the only usable launcher window.
    fn hide_launcher_to_tray(&mut self, ctx: &egui::Context) -> bool {
        let registered = match self.tray.as_mut() {
            Some(tray) => tray.show(),
            None => Err(self.tray_error.clone().unwrap_or_else(|| "Tray support is unavailable.".into())),
        };
        match registered {
            Ok(()) => {
                self.hidden_to_tray = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                true
            }
            Err(error) => {
                self.log(format!("Tray unavailable; launcher kept open: {error}"), LogKind::Info);
                false
            }
        }
    }

    /// During a game the minimize button returns a manually reopened window
    /// to the same tray session. Outside a game it minimizes normally.
    pub(crate) fn minimize_launcher(&mut self, ctx: &egui::Context) {
        if self.running == Some(RunKind::Play) && self.config.minimize_on_play {
            if self.hide_launcher_to_tray(ctx) {
                return;
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }

    /// Hide a successfully started game session in the notification area, and
    /// restore on exit before offering any crash report. Opening from the tray
    /// leaves the per-run latch consumed, so the next frame does not rehide it.
    pub(super) fn follow_game(&mut self, ctx: &egui::Context) {
        match self.tray.as_ref().and_then(tray::Tray::take_event) {
            Some(tray::Event::Open) => self.restore_launcher(ctx),
            Some(tray::Event::Exit) => {
                self.restore_launcher(ctx);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            None => {}
        }
        let playing = self.running == Some(RunKind::Play);
        if playing && !self.config.minimize_on_play {
            // Disabling the preference disarms completion restoration too.
            if self.hidden_to_tray {
                self.restore_launcher(ctx);
            }
            if let Some(tray) = self.tray.as_mut() {
                tray.remove();
            }
        }
        match self.play_visibility.update(playing, self.config.minimize_on_play) {
            play_visibility::Action::HideToTray => {
                self.diagnostics.crash_prompt = false;
                self.hide_launcher_to_tray(ctx);
            }
            play_visibility::Action::Restore => {
                if self.hidden_to_tray || self.config.minimize_on_play {
                    self.restore_launcher(ctx);
                }
                if let Some(tray) = self.tray.as_mut() {
                    tray.remove();
                }
            }
            play_visibility::Action::None => {}
        }
        let id = egui::Id::new(crate::providers::modals::spec(crate::providers::modals::ModalId::Crash).key);
        if !self.diagnostics.crash_prompt || playing {
            notification::reset(ctx, id);
            return;
        }
        // A crash must also restore a manually minimized launcher. Restore
        // once, not every frame (the user may deliberately minimize again).
        if self.diagnostics.crash_log.is_none() {
            self.diagnostics.crash_prompt = false;
            return;
        }
        if !ctx.data(|d| d.get_temp::<bool>(id.with("shown")).unwrap_or(false)) {
            self.restore_launcher(ctx);
            ctx.data_mut(|d| d.insert_temp(id.with("shown"), true));
        }
        let what = match self.diagnostics.crash_report.as_ref().and_then(|r| r.file_name()) {
            _ if self.diagnostics.stop_reason.is_some() => self.diagnostics.stop_reason.clone().unwrap_or_default(),
            Some(n) => i18n::catalog::message("crash.saved", &[("file", &n.to_string_lossy())]),
            None => i18n::catalog::tr("The game stopped with an error.").to_owned(),
        };
        let Some(crash) = self.diagnostics.crash_log.as_ref() else { return };
        match notification::crash(ctx, id, &what, crash) {
            notification::Decision::Confirm => {
                self.hardware_report(ctx);
                self.diagnostics.crash_prompt = false;
            }
            notification::Decision::Dismiss => self.diagnostics.crash_prompt = false,
            notification::Decision::Pending => {}
        }
    }

    pub(super) fn drain_play_output(&mut self, final_batch: bool) -> bool {
        let Some(output) = self.play_output.as_ref() else { return false; };
        let lines = if final_batch { output.drain().into() } else { output.drain_batch(256, 256 * 1024) };
        if lines.is_empty() { return false; }
        for line in lines {
            parse_line(&line, &self.tx);
            push_bounded_log(&mut self.logs, (line, LogKind::Out), MAX_LOG);
        }
        // Invalidate once per batch, not once per line.
        self.ui_state.invalidate_native();
        true
    }
}
