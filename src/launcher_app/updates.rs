use super::*;

impl Launcher {
    pub fn check_update(&mut self) {
        self.begin_update_check(true);
    }

    pub(super) fn check_update_on_startup(&mut self) {
        self.begin_update_check(false);
    }

    fn begin_update_check(&mut self, manual: bool) {
        if self.updates.checking_update || self.updates.update_busy { return; }
        self.updates.checking_update = true;
        self.updates.manual_update_check = manual;
        self.updates.update_note = "Checking for updates…".into();
        let tx = self.tx.clone();
        let provider = self.providers.updates.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Message::UpdateFound(provider.check()));
        });
    }

    fn can_install_release(&self) -> bool {
        !self.engine_picker.installing && !self.updates.update_busy && self.running.is_none()
    }

    pub fn download_update(&mut self) {
        let Some(rel) = self.updates.update.clone() else { return };
        self.download_release(rel, false);
    }

    fn download_release(&mut self, rel: update::Release, restart: bool) {
        if !self.can_install_release() { return; }
        self.updates.update_busy = true;
        self.updates.restart_after_update = restart;
        self.updates.update_note = format!("Downloading v{}...", rel.version);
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

    pub(super) fn install_catalog_release(&mut self, ctx: &egui::Context, rel: update::Release) {
        if !self.can_install_release() || rel.version == VERSION { return; }
        if self.providers.updates.staged().as_deref() == Some(rel.version.as_str()) {
            self.restart_into_update(ctx);
        } else {
            self.download_release(rel, true);
        }
    }

    pub fn update_now(&mut self, ctx: &egui::Context) {
        if !self.can_install_release() { return; }
        if self.providers.updates.staged().is_some() {
            self.restart_into_update(ctx);
        } else if let Some(rel) = self.updates.update.clone() {
            self.install_catalog_release(ctx, rel);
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
        let helper = exe.with_file_name(format!(".sunward-updater-{}.exe", std::process::id()));
        if let Err(e) = std::fs::copy(&exe, &helper) {
            self.updates.update_note = format!("Cannot prepare updater: {e}");
            return;
        }
        match Command::new(&helper).arg(format!("--after={}", std::process::id())).spawn() {
            Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => self.updates.update_note = i18n::catalog::message("update.restart_error",&[("error",&e.to_string())]),
        }
    }


    pub(super) fn draw_update_prompt(&mut self, ctx: &egui::Context) {
        if !self.updates.prompt_update || !self.can_install_release() || self.modal_state().blocks() { return; }
        let Some(release) = self.updates.update.as_ref() else { self.updates.prompt_update = false; return; };
        let Some(choice) = super::update_dialog::show(ctx, VERSION, release) else { return; };
        self.updates.prompt_update = false;
        match choice {
            super::update_dialog::Choice::Install => {
                let release = release.clone();
                self.install_catalog_release(ctx, release);
            }
            super::update_dialog::Choice::Later => {},
            super::update_dialog::Choice::SkipVersion => {
                self.config.skipped_update_version = release.version.clone();
                self.save();
            },
            super::update_dialog::Choice::DisableNotices => { self.config.auto_update = false; self.save(); },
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
