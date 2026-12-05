use super::*;

impl Launcher {
    pub(crate) fn preset_selection_locked(&self) -> bool {
        self.engine_selection_locked()
            || self.verify_busy
            || self.folder_busy
            || !self.world_selected()
    }

    pub(crate) fn select_preset(&mut self, preset: &str) -> bool {
        if self.preset_selection_locked()
            || !presets::ALL.contains(&preset)
            || self.config.preset == preset
        {
            return false;
        }
        self.config.preset = preset.to_owned();
        self.invalidate_save_listing();
        self.save();
        true
    }

    /// The home and session pages use the same named values, never a
    /// positional index that can drift when a preset is added.
    pub(crate) fn preset_selector(&mut self, ui: &mut Ui, rect: Rect, id: &str) {
        use crate::theme::engine_controls as gta;
        if !ui.is_rect_visible(rect) {
            return;
        }
        let lang = self.config.language;
        let enabled =
            !self.preset_selection_locked() && !self.engine_picker.open && !self.confirm_precompile;
        let current = self.config.preset.clone();
        let label = if self.world_selected() {
            format!(
                "{} · {}",
                lang.tr("Preset", "Пресет"),
                lang.preset_name(&current)
            )
        } else {
            lang.tr("Preset · World only", "Пресет · Только World")
                .to_owned()
        };
        let mut next = None;
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("preset-selector", id))
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        gta::apply(&mut child);
        child.set_width(rect.width());
        let response = child
            .add_enabled_ui(enabled, |ui| {
                gta::combo(ui, "presets", &label, |ui| {
                    for preset in presets::ALL {
                        if gta::option(ui, current == preset, lang.preset_name(preset))
                            .on_hover_text(lang.preset_help(preset))
                            .clicked()
                        {
                            next = Some(preset);
                        }
                    }
                })
            })
            .inner;
        response.response.on_hover_text(if self.world_selected() {
            lang.preset_help(&current)
        } else {
            lang.tr(
                "World presets do not affect Classic XCL.",
                "Пресеты World не влияют на Classic XCL.",
            )
        });
        if let Some(preset) = next {
            if self.select_preset(preset) {
                ui.ctx().request_repaint();
            }
        }
    }

    pub(crate) fn preset_row(&mut self, ui: &mut Ui, rect: Rect) {
        let p = ui.painter().clone();
        let lang = self.config.language;
        let select_width = (rect.width() * 0.43).clamp(195., 300.);
        let select = Rect::from_center_size(
            pos2(rect.right() - select_width / 2. - 8., rect.center().y),
            vec2(select_width, crate::theme::engine_controls::HEIGHT),
        );
        let hit = Rect::from_min_max(rect.min, pos2(select.left() - 8., rect.bottom()));
        let extra = match self.config.preset.as_str() {
            presets::EXPERIMENTAL => presets::EXPERIMENTAL_ON.as_slice(),
            presets::LOOK => presets::LOOK_ON.as_slice(),
            _ => &[],
        };
        let keys: Vec<_> = extra.iter().map(|(key, _)| *key).collect();
        let notice = self.capability_notice(&keys);
        let detail = notice
            .map(|(label, _)| label.to_string())
            .unwrap_or_else(|| lang.preset_help(&self.config.preset).to_owned());
        p.rect_filled(rect, 9, BG_100);
        p.rect_stroke(rect, 9, Stroke::new(1., LINE), egui::StrokeKind::Inside);
        if section_row(
            ui,
            hit,
            "row-preset",
            Icon::Sliders,
            lang.tr("Preset", "Пресет"),
            &detail,
            Status {
                text: "",
                color: None,
            },
            true,
        ) {
            self.settings_tab = 4;
            self.go(Page::Settings);
        }
        self.preset_selector(ui, select, "session");
    }

    // ------------------------------------------------------------------ settings: runtime

    pub(crate) fn settings_runtime(&mut self, ui: &mut Ui, area: Rect) {
        self.scrolled(ui, area, "rt-scroll", |me, ui, width| {
            let width = width.min(660.);
            let busy = me.engine_selection_locked();
            me.runtime_selection(ui, width, busy);
            if crate::launch_profiles::ui(me, ui, busy) {
                me.save();
            }
            crate::performance_profiler::ui(me, ui);
            me.advanced_launch_panel(ui, width, busy);
        });
    }
}

mod advanced;
mod selection;
