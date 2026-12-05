use super::*;

impl Launcher {
    pub fn check_update(&mut self) {
        self.updates.update_note = "Checking for updates…".into();
        let tx = self.tx.clone();
        let provider = self.providers.updates.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Message::UpdateFound(provider.check()));
        });
    }

    /// Downloads, verifies and stages the update found by check_update.
    pub fn download_update(&mut self) {
        if self.engine_picker.installing { return; }
        let Some(rel) = self.updates.update.clone() else { return };
        self.updates.update_busy = true;
        self.updates.update_note = "Downloading…".into();
        let tx = self.tx.clone();
        let provider = self.providers.updates.clone();
        std::thread::spawn(move || {
            let ptx = tx.clone();
            let r = provider.download(&rel, &move |got, total| {
                let _ = ptx.send(Message::UpdateProgress(got, total));
            });
            let _ = tx.send(Message::UpdateDone(r.map(|_| rel.version.clone())));
        });
    }

    /// "Update now": downloads the update if needed, then restarts into it.
    pub fn update_now(&mut self, ctx: &egui::Context) {
        if self.providers.updates.staged().is_some() {
            self.restart_into_update(ctx);
        } else {
            self.updates.restart_after_update = true;
            self.download_update();
        }
    }

    /// Starts a new launcher that waits for this one to close, swaps the staged update in
    /// (keeping this version for a rollback) and opens; then closes this one. Not while the
    /// game or a build runs.
    pub fn restart_into_update(&mut self, ctx: &egui::Context) {
        if self.running.is_some() || self.engine_picker.installing {
            self.updates.update_note = "The update installs when the game or the build has ended (or the next time you start the launcher).".into();
            return;
        }
        let Ok(exe) = std::env::current_exe() else { return };
        match Command::new(exe).arg(format!("--after={}", std::process::id())).spawn() {
            Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => self.updates.update_note = i18n::catalog::message("update.restart_error",&[("error",&e.to_string())]),
        }
    }


    pub fn unpack_runtime(&self) {
        let tx = self.tx.clone();
        let provider = self.providers.runtime.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Message::RuntimeReady(provider.locate()));
        });
    }
}
