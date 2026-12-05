//! Installed engine cards and local-library actions.
use super::*;

impl Launcher {
    pub(super) fn draw_installed_engines(
        &mut self,
        ui: &mut egui::Ui,
        next: &mut Choice,
        actions: &mut PickerActions,
    ) {
        let lang = self.config.language;
        let choices = self.installed_choices();
        gta::section(
            ui,
            &format!(
                "{} · {}",
                lang.tr("INSTALLED ENGINES", "УСТАНОВЛЕННЫЕ ДВИЖКИ"),
                choices.len()
            ),
        );
        if choices.is_empty() {
            gta::muted(ui, lang.tr("No usable engine was found. Install a release or add a local executable.",
                "Не найдено ни одной готовой сборки. Установите релиз или добавьте локальный EXE."));
        }
        let current = self.current_choice();
        for choice in choices {
            let name = self.choice_name(&choice);
            let detail = match &choice {
                Choice::Bundled | Choice::Classic => self.quick_choice_label(&choice),
                Choice::Local => self.config.local_exe.clone(),
                Choice::Managed(id) => self
                    .engine_picker
                    .installed
                    .iter()
                    .find(|e| &e.id == id)
                    .map(|e| {
                        format!(
                            "{} · {} · {} · {}",
                            e.tag,
                            if e.classic() { "Classic" } else { "World" },
                            e.source,
                            e.id.get(..8).unwrap_or(&e.id)
                        )
                    })
                    .unwrap_or_default(),
            };
            let id = match &choice {
                Choice::Bundled => "bundled",
                Choice::Classic => "classic",
                Choice::Local => "local",
                Choice::Managed(id) => id.as_str(),
            };
            let update = match &choice {
                Choice::Managed(id) => self
                    .engine_picker
                    .installed
                    .iter()
                    .find(|e| &e.id == id)
                    .and_then(|e| self.engine_picker.update_for(e))
                    .is_some(),
                _ => false,
            };
            let (status, color) = if choice == current {
                (lang.tr("Current", "Текущий"), crate::theme::SUCCESS)
            } else if update {
                (
                    crate::i18n::catalog::tr("Update available"),
                    crate::theme::WARNING,
                )
            } else {
                (lang.tr("Ready", "Готов"), crate::theme::SUCCESS)
            };
            if engine_card(ui, id, &name, &detail, status, color, true, *next == choice) {
                *next = choice;
            }
        }
        if *next != self.engine_picker.choice {
            self.engine_picker.acknowledge = false;
        }
        if matches!(next, Choice::Managed(_)) && self.choice_ready(next) {
            ui.checkbox(
                &mut self.engine_picker.acknowledge,
                lang.tr(
                    "I trust this third-party package; compatibility is not guaranteed.",
                    "Я доверяю этой сборке; совместимость не гарантируется.",
                ),
            );
        }
        let update = match next {
            Choice::Managed(id) => self
                .engine_picker
                .installed
                .iter()
                .find(|e| &e.id == id)
                .and_then(|e| self.engine_picker.update_for(e)),
            _ => None,
        };
        if let Some((repo, index)) = update {
            let version = self.engine_picker.metadata[&repo].assets[index].tag.clone();
            let title = format!(
                "{} · {version}",
                crate::i18n::catalog::tr("Update available")
            );
            if gta::button(ui, &title, gta::Tone::Outline, true, ui.available_width()).clicked() {
                self.engine_picker.query.clear();
                self.engine_picker.zip_only = false;
                self.engine_picker.set_repo(repo);
                self.engine_picker.asset = index;
                self.engine_picker.checksum.clear();
                self.engine_picker.tab = Tab::Discover;
            }
        }
        if let Some(path) = self.choice_path(next) {
            ui.horizontal(|ui| {
                let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
                if gta::button(
                    ui,
                    lang.tr("Open engine folder", "Открыть папку движка"),
                    gta::Tone::Secondary,
                    true,
                    w,
                )
                .clicked()
                {
                    if let Some(dir) = path.parent() {
                        crate::saves::open_folder(dir);
                    }
                }
                if gta::button(
                    ui,
                    lang.tr("Copy EXE path", "Копировать путь EXE"),
                    gta::Tone::Secondary,
                    true,
                    w,
                )
                .clicked()
                {
                    ui.ctx().copy_text(path.display().to_string());
                    self.engine_picker.note = lang
                        .tr("Executable path copied.", "Путь к EXE скопирован.")
                        .into();
                }
            });
        }
        ui.horizontal(|ui| {
            let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
            if gta::button(
                ui,
                lang.tr("Refresh installed", "Обновить список"),
                gta::Tone::Secondary,
                true,
                w,
            )
            .clicked()
            {
                self.engine_picker.refresh_installed();
                self.engine_picker.note = lang
                    .tr(
                        "Installed packages rescanned.",
                        "Установленные пакеты проверены повторно.",
                    )
                    .into();
                ui.ctx().request_repaint();
            }
            if gta::button(
                ui,
                lang.tr("Add local EXE", "Добавить локальный EXE"),
                gta::Tone::Outline,
                true,
                w,
            )
            .clicked()
            {
                actions.browse_local = true;
            }
        });
        if !self.choice_ready(next) {
            gta::muted(
                ui,
                lang.tr(
                    "Select a ready engine, or find a new build in Discover.",
                    "Выберите готовый движок или найдите новую сборку в каталоге.",
                ),
            );
        }
        ui.horizontal(|ui| {
            let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
            if gta::button(
                ui,
                lang.tr("Browse engine catalog", "Открыть каталог движков"),
                gta::Tone::Outline,
                true,
                w,
            )
            .clicked()
            {
                self.engine_picker.tab = Tab::Discover;
            }
            if gta::button(
                ui,
                crate::i18n::catalog::tr("Check engine updates"),
                gta::Tone::Secondary,
                self.engine_picker.pending == 0,
                w,
            )
            .clicked()
            {
                self.engine_picker.tab = Tab::Discover;
                actions.load_all = true;
            }
        });
    }
}

/// Full-width card: stable input ID, palette-matched selection and a
/// single-line, width-aware title and subtitle (including long local paths).
pub(super) fn engine_card(
    ui: &mut egui::Ui,
    id: &str,
    name: &str,
    detail: &str,
    status: &str,
    status_color: egui::Color32,
    ready: bool,
    selected: bool,
) -> bool {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
    let enabled = ready && ui.is_enabled();
    let (_, rect) = ui.allocate_space(egui::vec2(ui.available_width(), 68.));
    let response = ui
        .interact(
            rect,
            ui.make_persistent_id(("engine-card", id)),
            if enabled {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        )
        .on_hover_text(detail);
    let clicked = enabled && response.clicked();
    let feedback = crate::theme::Feedback::read(ui, &response, enabled, clicked);
    let p = ui.painter();
    let rect = feedback.rect(rect);
    let fill = crate::theme::mix(
        if selected {
            paint_tokens.color(gta::SELECTED)
        } else {
            paint_tokens.color(gta::PANEL_2)
        },
        gta::HOVER,
        feedback.hover * 0.65,
    );
    p.rect_filled(rect, paint_tokens.radius, fill);
    p.rect_stroke(
        rect,
        paint_tokens.radius,
        egui::Stroke::new(
            1.0_f32,
            crate::theme::mix(
                paint_tokens.color(gta::LINE),
                paint_tokens.color(gta::CYAN),
                if selected { 1. } else { feedback.hover },
            ),
        ),
        egui::StrokeKind::Inside,
    );
    feedback.finish(p, rect, paint_tokens.radius as f32, paint_tokens.color(gta::CYAN));
    if selected {
        p.rect_filled(
            egui::Rect::from_min_size(rect.min + egui::vec2(0., 12.), egui::vec2(3., 44.)),
            2.,
            paint_tokens.color(gta::CYAN),
        );
    }
    let center = rect.min + egui::vec2(25., 34.);
    p.circle_stroke(
        center,
        8.,
        egui::Stroke::new(1.5f32, if selected { paint_tokens.color(gta::CYAN) } else { gta::MUTED }),
    );
    if selected {
        p.circle_filled(center, 4., paint_tokens.color(gta::CYAN));
    }
    let status_font = font(11., "semibold");
    let status = crate::theme::fit(ui, status, status_font.clone(), rect.width() * 0.43);
    let status_width = crate::theme::text_width(ui, &status, status_font.clone());
    let left = rect.min + egui::vec2(45., 12.);
    let title_font = font(16., "bold");
    let subtitle_font = font(11.5, "regular");
    let name = crate::theme::fit(ui, name, title_font.clone(), (rect.width() - 60.).max(1.));
    let detail = crate::theme::fit(
        ui,
        detail,
        subtitle_font.clone(),
        (rect.width() - 67. - status_width).max(1.),
    );
    p.text(
        left,
        egui::Align2::LEFT_TOP,
        name,
        title_font,
        if ready { gta::TEXT } else { gta::MUTED },
    );
    p.text(
        left + egui::vec2(0., 26.),
        egui::Align2::LEFT_TOP,
        detail,
        subtitle_font,
        gta::MUTED,
    );
    p.text(
        egui::pos2(rect.right() - 12., left.y + 26.),
        egui::Align2::RIGHT_TOP,
        status,
        status_font,
        status_color,
    );
    if enabled {
        crate::theme::hand(ui, &response);
    }
    clicked
}
