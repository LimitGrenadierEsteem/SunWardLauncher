//! Common installed-engine selection and the home-screen selector.
use super::*;

impl Launcher {
    pub fn managed_selected(&self) -> bool {
        self.config.runtime_mode == manager::MODE
    }

    pub fn managed_entry(&self) -> Option<&manager::Installed> {
        if !self.managed_selected() {
            return None;
        }
        self.engine_picker
            .installed
            .iter()
            .find(|e| e.id == self.config.managed_engine)
    }

    pub(crate) fn engine_selection_locked(&self) -> bool {
        self.running.is_some()
            || self.engine_picker.installing
            || self.updates.update_busy
            || self.saves_busy
            || self.verify_busy
    }

    pub(super) fn current_choice(&self) -> Choice {
        if self.managed_selected() {
            Choice::Managed(self.config.managed_engine.clone())
        } else if !self.world_selected() {
            Choice::Classic
        } else if self.config.runtime_mode == LOCAL {
            Choice::Local
        } else {
            Choice::Bundled
        }
    }

    pub(super) fn choice_ready(&self, choice: &Choice) -> bool {
        match choice {
            Choice::Bundled => {
                self.runtime.world_hash.is_some() && crate::runtime::scarlett_exe().is_file()
            }
            Choice::Classic => {
                self.runtime.runtime_hash.is_some() && crate::runtime::xcl_exe().is_file()
            }
            Choice::Local => {
                !self.config.local_exe.trim().is_empty()
                    && std::path::Path::new(self.config.local_exe.trim()).is_file()
            }
            Choice::Managed(id) => self
                .engine_picker
                .installed
                .iter()
                .any(|e| &e.id == id && e.path(&self.providers.engines.root()).is_file()),
        }
    }

    /// Home-page choices are independent of GitHub discovery. Only runnable
    /// installed builds appear here; a missing saved choice is never replaced
    /// automatically, and changing a choice does not launch a process.
    pub(super) fn installed_choices(&self) -> Vec<Choice> {
        ready_choices(&self.engine_picker.installed, |choice| {
            self.choice_ready(choice)
        })
    }

    pub(super) fn quick_choice_label(&self, choice: &Choice) -> String {
        match choice {
            Choice::Bundled => {
                match self
                    .runtime
                    .capabilities
                    .report(&crate::runtime_capabilities::Target::Bundled)
                    .and_then(|r| r.version())
                {
                    Some(version) => format!("SunWardEngine ({version})"),
                    None => "SunWardEngine".into(),
                }
            }
            Choice::Classic => self
                .runtime
                .capabilities
                .report(&crate::runtime_capabilities::Target::Classic)
                .and_then(|r| r.version())
                .map(|v| format!("Classic XCL ({v})"))
                .unwrap_or_else(|| "Classic XCL".into()),
            Choice::Local => {
                if !self.local_ok() {
                    return format!(
                        "{} · {}",
                        self.choice_name(choice),
                        self.config.language.tr("EXE missing", "EXE отсутствует")
                    );
                }
                if !self.runtime.local_desc.is_empty() {
                    return format!("{} · {}", self.choice_name(choice), self.runtime.local_desc);
                }
                let name = std::path::Path::new(self.config.local_exe.trim())
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("EXE");
                format!("{} · {name}", self.choice_name(choice))
            }
            Choice::Managed(id) => self
                .engine_picker
                .installed
                .iter()
                .find(|e| &e.id == id)
                .map(|e| format!("{} · {}", e.label(), e.id.get(..8).unwrap_or(&e.id)))
                .unwrap_or_else(|| self.choice_name(choice)),
        }
    }

    pub(crate) fn installed_engine_selector(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        id: &str,
        running: Option<RunKind>,
    ) {
        let lang = self.config.language;
        let current = self.current_choice();
        let choices = self.installed_choices();
        let ready = choices.contains(&current);
        let enabled = !self.engine_selection_locked()
            && running.is_none()
            && !self.engine_picker.open
            && !self.confirm_precompile;
        let label = if ready || running.is_some() {
            format!(
                "{} · {}",
                lang.tr("Engine", "Движок"),
                self.quick_choice_label(&current)
            )
        } else {
            format!(
                "{} · {}",
                self.quick_choice_label(&current),
                lang.tr("Unavailable", "Недоступен")
            )
        };
        let mut next = current.clone();
        let opened;
        {
            // The caller already owns this rectangle (including on the settings
            // scroll page). Do not advance its parent layout a second time.
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(("installed-engine-select", id))
                    .max_rect(rect)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            let ui = &mut child;
            gta::apply(ui);
            ui.set_width(rect.width());
            let response = ui
                .add_enabled_ui(enabled, |ui| {
                    gta::combo(ui, "installed-engine", &label, |ui| {
                        if choices.is_empty() {
                            gta::muted(
                                ui,
                                lang.tr(
                                    "No installed engines. Use Manage engines to install one.",
                                    "Нет установленных движков. Установите сборку в менеджере.",
                                ),
                            );
                        }
                        for choice in &choices {
                            let text = self.quick_choice_label(choice);
                            if gta::option(ui, &next == choice, &text).clicked() {
                                next = choice.clone();
                            }
                        }
                    })
                })
                .inner;
            opened = response.response.clicked();
            response.response.on_hover_text(&label);
        }
        // Refresh externally deployed packages only on an explicit interaction,
        // not on every rendered frame. The next frame updates the open list.
        if opened && enabled {
            self.dispatch(crate::providers::commands::Command::RefreshInstalledEngines);
        }
        if enabled && next != current {
            self.dispatch(crate::providers::commands::Command::SelectEngine(next));
        }
    }

    pub(crate) fn select_engine_command(&mut self, choice: Choice, close: bool) {
        if self.apply_choice(&choice) {
            self.engine_picker.choice=choice;
            self.engine_picker.acknowledge=false;
            if close { self.engine_picker.open=false; }
        }
    }

    pub(crate) fn close_engine_picker_command(&mut self) {
        if !self.engine_picker.installing { self.engine_picker.open=false; self.prep_skip=false; }
    }

    pub(crate) fn apply_choice(&mut self, choice: &Choice) -> bool {
        if self.engine_selection_locked() || !self.choice_ready(choice) {
            return false;
        }
        let old_id = self.config.managed_engine.clone();
        let (mode, family) = match choice {
            Choice::Bundled => (BUNDLED, engine::WORLD),
            Choice::Classic => (BUNDLED, engine::CLASSIC),
            Choice::Local => (LOCAL, engine::WORLD),
            Choice::Managed(id) => {
                let Some(entry) = self.engine_picker.installed.iter().find(|e| &e.id == id) else {
                    return false;
                };
                self.config.managed_engine = id.clone();
                (
                    manager::MODE,
                    if entry.classic() {
                        engine::CLASSIC
                    } else {
                        engine::WORLD
                    },
                )
            }
        };
        let changed = self.config.runtime_mode != mode
            || self.config.engine != family
            || self.config.managed_engine != old_id;
        self.config.runtime_mode = mode.to_owned();
        self.config.engine = family.to_owned();
        if changed {
            self.wizard.setup_notes.clear();
            self.launch_failed = false;
            self.invalidate_save_listing();
            self.save();
            if mode == LOCAL {
                self.refresh_local();
            }
        }
        true
    }

    pub(crate) fn selected_engine_ready(&self) -> bool {
        let choice = self.current_choice();
        self.choice_ready(&choice)
            && (!self.managed_selected() || self.choice_classic(&choice) != self.world_selected())
    }

    pub(crate) fn selected_engine_label(&self) -> String {
        self.quick_choice_label(&self.current_choice())
    }

    pub(super) fn choice_path(&self, choice: &Choice) -> Option<std::path::PathBuf> {
        match choice {
            Choice::Bundled => Some(crate::runtime::scarlett_exe()),
            Choice::Classic => Some(crate::runtime::xcl_exe()),
            Choice::Local if self.local_ok() => {
                Some(std::path::PathBuf::from(self.config.local_exe.trim()))
            }
            Choice::Local => None,
            Choice::Managed(id) => self
                .engine_picker
                .installed
                .iter()
                .find(|e| &e.id == id)
                .map(|e| e.path(&self.providers.engines.root())),
        }
        .filter(|path| path.is_file())
    }

    pub(super) fn choice_classic(&self, choice: &Choice) -> bool {
        matches!(choice, Choice::Classic)
            || matches!(choice, Choice::Managed(id) if self.engine_picker.installed.iter().any(|e| &e.id == id && e.classic()))
    }

    pub(super) fn choice_name(&self, choice: &Choice) -> String {
        match choice {
            Choice::Bundled => "SunWardEngine".into(),
            Choice::Classic => "Classic XCL".into(),
            Choice::Local => self
                .config
                .language
                .tr("Local build", "Локальная сборка")
                .into(),
            Choice::Managed(id) => self
                .engine_picker
                .installed
                .iter()
                .find(|e| &e.id == id)
                .map(|e| e.display_name().to_owned())
                .unwrap_or_else(|| {
                    self.config
                        .language
                        .tr("Missing build", "Сборка отсутствует")
                        .into()
                }),
        }
    }
}

/// Keep the bundled/local slots in a stable order and filter all entries
/// using the same launch-readiness predicate as the full engine picker.
pub(super) fn ready_choices(
    installed: &[manager::Installed],
    ready: impl Fn(&Choice) -> bool,
) -> Vec<Choice> {
    [Choice::Bundled, Choice::Classic, Choice::Local]
        .into_iter()
        .chain(installed.iter().map(|e| Choice::Managed(e.id.clone())))
        .filter(ready)
        .collect()
}
