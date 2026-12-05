//! Engine manager modal, worker dispatch and confirmation.
use super::*;

impl Launcher {
    pub fn open_engine_picker(&mut self) {
        if self.engine_selection_locked() {
            return;
        }
        self.engine_picker.refresh_installed();
        self.engine_picker.choice = self.current_choice();
        self.engine_picker.acknowledge = false;
        self.engine_picker.open = true;
        self.engine_picker.tab = Tab::Installed;
        // The existing framebuffer screenshot workflow can inspect every tab
        // without executing an engine or changing the user's selection.
        if self.shot.is_some() {
            if let Some(tab) = std::env::args()
                .find_map(|arg| arg.strip_prefix("--engine-picker-tab=").map(str::to_owned))
            {
                self.engine_picker.tab = match tab.as_str() {
                    "discover" => Tab::Discover,
                    "url" => Tab::Direct,
                    _ => Tab::Installed,
                };
            }
        }
        // The catalog is verified lazily on the first Discover visit, not
        // while the player is choosing an already installed local engine.
    }

    pub(crate) fn request_metadata(&mut self, repos: Vec<String>) {
        if self.engine_picker.pending != 0 {
            return;
        }
        self.engine_picker.pending = repos.len();
        // Keep the worker count bounded, avoiding a burst of GitHub API calls.
        let tx = self.tx.clone();
        let queue = std::sync::Arc::new(std::sync::Mutex::new(repos.into_iter()));
        let services = self.providers.engines.clone();
        for _ in 0..3 {
            let tx = tx.clone();
            let queue = queue.clone();
            let services = services.clone();
            std::thread::spawn(move || loop {
                let repo = queue.lock().ok().and_then(|mut q| q.next());
                let Some(repo) = repo else {
                    break;
                };
                let result = services.fetch(&repo);
                if tx.send(Message::EngineMetadata(repo, result)).is_err() {
                    break;
                }
            });
        }
    }

    pub(crate) fn install_engine(&mut self, asset: manager::Asset, hash: String) {
        if self.engine_selection_locked() {
            return;
        }
        self.engine_picker.installing = true;
        self.engine_picker.download_bytes = None;
        self.engine_picker.note = format!("Checking checksum and downloading {}…", asset.name);
        let tx = self.tx.clone();
        let services = self.providers.engines.clone();
        std::thread::spawn(move || {
            let result = services.install(&asset, &hash, &|got, total| {
                let _ = tx.send(Message::EngineDownload(got, total));
            });
            let _ = tx.send(Message::EngineInstalled(result));
        });
    }

    pub fn engine_picker_modal(&mut self, ctx: &egui::Context) {
        let paint_tokens=crate::providers::theme_provider::palette(ctx);
        if !self.engine_picker.open {
            return;
        }
        let lang = self.config.language;
        let mut next = self.engine_picker.choice.clone();
        let mut actions = PickerActions::default();
        let idle = !self.engine_selection_locked();
        let screen = ctx.screen_rect();
        let width = (screen.width() - 72.).clamp(280., 760.);
        let max_inner = (screen.height() - 64.).max(180.);
        let modal_id=egui::Id::new(crate::providers::modals::spec(crate::providers::modals::ModalId::Engines).key);
        let chrome=crate::theme::adaptive::ModalChrome::new(ctx,modal_id);
        let response=egui::Modal::new(modal_id)
            .frame(chrome.frame(ctx)).backdrop_color(chrome.scrim())
            .show(ctx,|ui|{
                chrome.apply(ui);
                ui.set_width(width);
                let top = ui.next_widget_position().y;
                ui.label(
                    RichText::new("SUNWARD   /   ENGINE SELECT")
                        .font(font(11., "semibold"))
                        .color(paint_tokens.color(gta::PINK)),
                );
                ui.label(
                    RichText::new(lang.tr("Manage engines", "Управление движками"))
                        .font(font(26., "bold"))
                        .color(gta::TEXT),
                );
                gta::muted(
                    ui,
                    lang.tr(
                        "Select, discover or install a build.",
                        "Выберите, найдите или установите сборку.",
                    ),
                );
                chrome.rule(ui,width);
                ui.horizontal(|ui| {
                    let tab_width = (ui.available_width() - 2. * ui.spacing().item_spacing.x) / 3.;
                    for (id, label) in [
                        (Tab::Installed, lang.tr("My engines", "Мои движки")),
                        (Tab::Discover, lang.tr("Discover", "Каталог")),
                        (Tab::Direct, lang.tr("Install from URL", "По ссылке")),
                    ] {
                        if gta::button(
                            ui,
                            label,
                            gta::Tone::Tab(self.engine_picker.tab == id),
                            !self.engine_picker.installing,
                            tab_width,
                        )
                        .clicked()
                        {
                            self.engine_picker.tab = id;
                        }
                    }
                });
                ui.separator();

                // Keep the footer stationary; the manager only selects or installs.
                let used = ui.next_widget_position().y - top;
                let reserve = 72.;
                let notice = if self.engine_picker.note.is_empty() && !self.engine_picker.installing
                {
                    0.
                } else {
                    38.
                };
                let progress_height = if self
                    .engine_picker
                    .download_bytes
                    .is_some_and(|(_, total)| total > 0)
                {
                    24.
                } else {
                    0.
                };
                let height =
                    (max_inner - used - reserve - notice - progress_height).clamp(80., 440.);
                let tab_phase=crate::motion::tab_phase(ui.ctx(),modal_id.with("tab"),self.engine_picker.tab as usize);
                ui.scope(|ui|{
                ui.set_opacity(crate::motion::opacity(tab_phase));
                if self.engine_picker.tab == Tab::Discover {
                    ui.add_enabled_ui(idle, |ui| {
                        self.draw_engine_registry(ui, &mut actions, height)
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt(("engine-picker-scroll", self.engine_picker.tab))
                        .max_height(height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_enabled_ui(idle, |ui| match self.engine_picker.tab {
                                Tab::Installed => {
                                    self.draw_installed_engines(ui, &mut next, &mut actions)
                                }
                                Tab::Direct => self.draw_direct_install(ui, &mut actions),
                                Tab::Discover => unreachable!(),
                            });
                        });
                }
                });
                if !self.engine_picker.note.is_empty() || self.engine_picker.installing {
                    ui.horizontal(|ui| {
                        if self.engine_picker.installing {
                            if crate::motion::reduced(ui.ctx()){
                                let (rect,_)=ui.allocate_exact_size(egui::vec2(18.,18.),egui::Sense::hover());
                                crate::theme::icon(ui.painter(),crate::theme::Icon::Refresh,rect.center(),14.,paint_tokens.accent);
                            }else{ui.spinner();}
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new(&self.engine_picker.note).color(gta::MUTED),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&self.engine_picker.note);
                    });
                }
                if let Some((got, total)) =
                    self.engine_picker.download_bytes.filter(|(_, t)| *t > 0)
                {
                    let fraction = (got as f64 / total as f64).clamp(0., 1.) as f32;
                    ui.add(
                        egui::ProgressBar::new(fraction)
                            .desired_width(ui.available_width())
                            .desired_height(14.)
                            .fill(paint_tokens.color(gta::CYAN))
                            .show_percentage(),
                    );
                }
                ui.separator();
                self.draw_engine_footer(ui, &next, idle, &mut actions);
            });

        if let Some(id) = actions.select_installed {
            next = Choice::Managed(id);
            self.engine_picker.tab = Tab::Installed;
            self.engine_picker.acknowledge = false;
            self.engine_picker.note.clear();
        }
        self.engine_picker.choice = next.clone();
        if let Some(repo) = actions.forget_source {
            self.config
                .engine_sources
                .retain(|s| !s.eq_ignore_ascii_case(&repo));
            self.engine_picker.forget_repo(&repo);
            self.dispatch(crate::providers::commands::Command::CommitSettings);
        }
        if self.engine_picker.pending == 0 {
            if let Some(repo) = actions.load {
                self.dispatch(crate::providers::commands::Command::RequestEngineMetadata(vec![repo]));
            } else if actions.load_all
                || (self.engine_picker.tab == Tab::Discover && !self.engine_picker.catalog_started)
            {
                self.engine_picker.catalog_started = true;
                self.dispatch(crate::providers::commands::Command::RequestEngineMetadata(self.engine_picker.scan_sources(&self.config.engine_sources)));
            }
        }
        if let Some((asset, hash)) = actions.install {
            self.dispatch_engine_install(asset, hash);
        }
        if actions.browse_local {
            self.engine_picker.open = false;
            self.settings_tab = 4;
            self.dispatch(crate::providers::commands::Command::Navigate(crate::Page::Settings));
            self.dispatch(crate::providers::commands::Command::PickLocalExecutable);
        }
        if actions.confirm {
            self.dispatch(crate::providers::commands::Command::ConfirmEngine(next));
        }
        if self.engine_picker.open && (actions.close || response.should_close()) {
            self.dispatch(crate::providers::commands::Command::CloseEnginePicker);
        }
    }

    fn draw_direct_install(&mut self, ui: &mut egui::Ui, actions: &mut PickerActions) {
        let lang = self.config.language;
        gta::section(ui, lang.tr("ENGINE PACKAGE URL", "ССЫЛКА НА ПАКЕТ ДВИЖКА"));
        gta::input(
            ui,
            "direct-engine-url",
            &mut self.engine_picker.direct,
            "https://…/engine-win64.zip",
            ui.available_width(),
        );
        gta::section(ui, lang.tr("PACKAGE CHECKSUM", "КОНТРОЛЬНАЯ СУММА"));
        gta::input(
            ui,
            "direct-engine-sha",
            &mut self.engine_picker.direct_hash,
            "SHA-256",
            ui.available_width(),
        );
        gta::muted(ui, lang.tr("Only HTTPS ZIP packages with a trusted SHA-256 are accepted. Packages are stored separately under runtime/engines.",
            "Принимаются ZIP-пакеты по HTTPS с доверенной SHA-256. Сборки хранятся отдельно в runtime/engines."));
        let asset =
            manager::Asset::direct(&self.engine_picker.direct, &self.engine_picker.direct_hash);
        if let Ok(asset) = asset {
            if let Some(entry) = self.engine_picker.installed_for_asset(&asset) {
                ui.colored_label(
                    crate::theme::SUCCESS,
                    lang.tr(
                        "This exact package is installed.",
                        "Этот пакет уже установлен.",
                    ),
                );
                if gta::button(
                    ui,
                    lang.tr("Select installed build", "Выбрать установленную сборку"),
                    gta::Tone::Primary,
                    true,
                    ui.available_width(),
                )
                .clicked()
                {
                    actions.select_installed = Some(entry.id.clone());
                }
            } else if gta::button(
                ui,
                lang.tr("Install direct ZIP", "Установить ZIP по ссылке"),
                gta::Tone::Primary,
                true,
                ui.available_width(),
            )
            .clicked()
            {
                actions.install = Some((asset, self.engine_picker.direct_hash.clone()));
            }
        } else {
            if !self.engine_picker.direct.is_empty() || !self.engine_picker.direct_hash.is_empty() {
                gta::muted(
                    ui,
                    lang.tr(
                        "Enter an HTTPS ZIP link and its complete 64-character SHA-256.",
                        "Укажите ссылку HTTPS на ZIP и полную SHA-256 из 64 символов.",
                    ),
                );
            }
            gta::button(
                ui,
                lang.tr("Install direct ZIP", "Установить ZIP по ссылке"),
                gta::Tone::Primary,
                false,
                ui.available_width(),
            );
        }
    }

    fn draw_engine_footer(
        &mut self,
        ui: &mut egui::Ui,
        next: &Choice,
        idle: bool,
        actions: &mut PickerActions,
    ) {
        let lang = self.config.language;
        let installed = self.engine_picker.tab == Tab::Installed;
        let trust = !matches!(next, Choice::Managed(_)) || self.engine_picker.acknowledge;
        let ready = self.choice_ready(next);
        let can_confirm = installed && idle && ready && trust;
        ui.horizontal(|ui| {
            let cancel_width = 112.;
            let primary_width =
                (ui.available_width() - cancel_width - ui.spacing().item_spacing.x).max(100.);
            if gta::button(
                ui,
                lang.tr("Cancel", "Отмена"),
                gta::Tone::Secondary,
                !self.engine_picker.installing,
                cancel_width,
            )
            .clicked()
            {
                actions.close = true;
            }
            if installed {
                let name = self.choice_name(next);
                let verb = lang.tr("Select", "Выбрать");
                let label = format!("{verb} · {name}");
                if gta::button(ui, &label, gta::Tone::Primary, can_confirm, primary_width).clicked()
                {
                    actions.confirm = true;
                }
            } else if gta::button(
                ui,
                lang.tr("Back to my engines", "К моим движкам"),
                gta::Tone::Outline,
                !self.engine_picker.installing,
                primary_width,
            )
            .clicked()
            {
                self.engine_picker.tab = Tab::Installed;
            }
        });
    }
}
