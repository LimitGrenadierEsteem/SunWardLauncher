//! Settings: game.
use crate::theme::*;
use crate::Launcher;
use crate::{game, saves, GAME_EXE};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Ui};

impl Launcher {
    pub(super) fn settings_game(&mut self, ui: &mut Ui, view: Rect) {
        self.fixed_section_body(
            ui,
            view,
            egui::Id::new(("settings-fixed-scroll", "game", 2)),
            Self::game_settings_body,
        );
    }

    fn game_settings_body(&mut self, ui: &mut Ui, c: Rect) {
        // Put the most frequent action first. Long engine and save settings
        // follow with the common draggable scrollbar.
        let top = self.game_folder_settings(ui, c);
        let engine = c.translate(vec2(0., top - c.top()));
        let shift = self.game_engine_settings(ui, engine);
        self.page_bottom = self.game_save_settings(ui, c, top + shift);
    }

    fn game_engine_settings(&mut self, ui: &mut Ui, c: Rect) -> f32 {
        let p = ui.painter().clone();
        // ---- engine and World settings
        caption(&p, pos2(c.min.x, c.min.y), Align2::LEFT_TOP, "Engine");
        let w = c.width().min(640.);
        let row_at = |i: usize| {
            Rect::from_min_size(pos2(c.min.x, c.min.y + 28. + i as f32 * 62.), vec2(w, 54.))
        };
        let world = self.world_selected();
        let idle = !self.engine_selection_locked();
        let engine_sub = self.build_label();
        let rows = [
            ("Engine", engine_sub.as_str()),
            ("Ray tracing", "Custom preset. The game's own ray-traced light (SCARLETT_BVH_BUILDER): costs about a third of the frame rate."),
            ("Fallback lighting", "Custom preset. Simple light where the game's is missing."),
            ("Debug view", "Custom preset. Shows a debug render target (slower)."),
            ("Auto-advance menus", "Presses through the title screens where supported by the selected engine."),
        ];
        for (i, (title, sub)) in rows.iter().enumerate() {
            let row = row_at(i);
            let keys: &[&str] = match i {
                1 => &["SCARLETT_BVH_BUILDER"],
                2 => &["SCARLETT_FALLBACK_LIGHT"],
                3 => &["SCARLETT_DEBUG_PS", "SCARLETT_SHOW_TARGET"],
                4 if world => &["SCARLETT_AUTO_INPUT"],
                _ => &[],
            };
            let notice = self.capability_notice(keys);
            let detail = notice.map(|(label, _)| label).unwrap_or(sub);
            setting_row(
                ui,
                row,
                ("game", i),
                title,
                detail,
                if i >= 1 { 70. } else { 210. },
                notice.map(|_| *sub),
            );
        }
        let mut changed = false;
        let r = row_at(0);
        let manage = Rect::from_center_size(pos2(r.max.x - 104., r.center().y), vec2(186., 40.));
        if button(
            ui,
            manage,
            "game-engine-manager",
            self.config.language.tr("Manage engines", "Выбрать движок"),
            Kind::Secondary,
            !self.engine_selection_locked(),
            Some(Icon::Server),
        ) {
            self.open_engine_picker();
        }
        let toggles = [
            (1, "rt", &mut self.config.raytracing),
            (2, "fb", &mut self.config.fallback_light),
            (3, "dbg", &mut self.config.debug_view),
        ];
        for (index, id, value) in toggles {
            let r = row_at(index);
            changed |= switch_enabled(
                ui,
                Rect::from_center_size(pos2(r.max.x - 44., r.center().y), vec2(40., 24.)),
                id,
                value,
                idle && world,
            );
        }
        let mut auto = self.config.auto_menu;
        let r = row_at(4);
        if switch_enabled(
            ui,
            Rect::from_center_size(pos2(r.max.x - 44., r.center().y), vec2(40., 24.)),
            "auto-menu-game",
            &mut auto,
            idle,
        ) {
            self.config.auto_menu = auto;
            changed = true;
        }
        if changed {
            self.save();
        }
        p.text(
            pos2(c.min.x, row_at(4).max.y + 10.),
            Align2::LEFT_TOP,
            crate::i18n::catalog::tr("Applied the next time you press Play."),
            font(12.5, "regular"),
            TEXT_MUTED,
        );
        28. + 6. * 62. + 22. + 14.
    }

    fn game_folder_settings(&mut self, ui: &mut Ui, c: Rect) -> f32 {
        let p = ui.painter().clone();
        caption(&p, pos2(c.min.x, c.min.y), Align2::LEFT_TOP, "Game folder");
        p.text(
            pos2(c.min.x, c.min.y + 20.),
            Align2::LEFT_TOP,
            fit(
                ui,
                &crate::i18n::catalog::message("game.folder_readonly", &[("file", GAME_EXE)]),
                font(12.5, "regular"),
                c.width(),
            ),
            font(12.5, "regular"),
            TEXT_MUTED,
        );
        let c = c.translate(vec2(0., 20.));
        let ssd = "Keep it on an internal NVMe or SSD: a USB or hard drive makes loads much longer and the world stutter.";
        p.text(
            pos2(c.min.x, c.min.y + 20.),
            Align2::LEFT_TOP,
            fit(ui, ssd, font(12.5, "semibold"), c.width()),
            font(12.5, "semibold"),
            WARNING,
        );
        let folder_editable = !self.folder_busy && !self.game_folder_locked();
        let field = Rect::from_min_size(pos2(c.min.x, c.min.y + 46.), vec2(c.width(), 44.));
        text_field(
            ui,
            field,
            "game-edit",
            &mut self.game_edit,
            "Folder",
            Some(Icon::Folder),
            folder_editable,
        );
        let by = field.max.y + 10.;
        if button(
            ui,
            Rect::from_min_size(pos2(c.min.x, by), vec2(112., CONTROL)),
            "browse",
            "Browse…",
            Kind::Secondary,
            folder_editable,
            None,
        ) {
            self.pick_folder();
        }
        if button(
            ui,
            Rect::from_min_size(pos2(c.min.x + 120., by), vec2(104., CONTROL)),
            "use-folder",
            self.config.language.tr("Use folder", "Выбрать папку"),
            Kind::Primary,
            folder_editable,
            Some(Icon::Check),
        ) {
            self.use_folder(std::path::PathBuf::from(self.game_edit.trim()));
        }
        let lang = self.config.language;
        if button(
            ui,
            Rect::from_min_size(pos2(c.min.x + 232., by), vec2(120., CONTROL)),
            "game-folder-current",
            lang.tr("Current path", "Текущий путь"),
            Kind::Secondary,
            folder_editable && self.game_edit != self.config.game_path,
            Some(Icon::Refresh),
        ) {
            self.game_edit = self.config.game_path.clone();
            if self.game_ok {
                self.use_recent_game_folder(std::path::PathBuf::from(&self.config.game_path));
            }
        }
        let (note, ok) = self.folder_note.clone();
        let note_color = if self.folder_busy {
            TEXT_MUTED
        } else if ok {
            SUCCESS
        } else {
            mix(DANGER, TEXT, 0.2)
        };
        let galley = p.layout(note, font(12.5, "regular"), note_color, c.width());
        let note_h = galley.size().y;
        p.galley(pos2(c.min.x, by + CONTROL + 12.), galley, note_color);

        let top = by + CONTROL + 12. + note_h + 16.;
        let history = self.config.recent_game_folders.clone();
        if history.is_empty() {
            return top + 10.;
        }
        let row = Rect::from_min_size(
            pos2(c.min.x, top),
            vec2(c.width(), crate::theme::engine_controls::HEIGHT),
        );
        let clear = Rect::from_min_size(
            pos2(row.right() - 108., row.top()),
            vec2(108., row.height()),
        );
        let select = Rect::from_min_max(row.min, pos2(clear.left() - 8., row.bottom()));
        let mut picked = None;
        if ui.is_rect_visible(select) {
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("recent-game-folders")
                    .max_rect(select)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            crate::theme::engine_controls::apply(&mut child);
            child.set_width(select.width());
            child.add_enabled_ui(folder_editable, |ui| {
                crate::theme::engine_controls::combo(
                    ui,
                    "recent-game",
                    lang.tr("Recent game folders", "Недавние папки игры"),
                    |ui| {
                        for path in &history {
                            if crate::theme::engine_controls::option(
                                ui,
                                path == &self.config.game_path,
                                path,
                            )
                            .clicked()
                            {
                                picked = Some(path.clone());
                            }
                        }
                    },
                );
            });
        }
        if let Some(path) = picked {
            self.use_recent_game_folder(std::path::PathBuf::from(path));
        }
        if button(
            ui,
            clear,
            "clear-game-history",
            lang.tr("Clear history", "Очистить"),
            Kind::Secondary,
            folder_editable,
            Some(Icon::Close),
        ) {
            self.clear_game_folder_history();
        }
        row.bottom() + 26.
    }

    fn game_save_settings(&mut self, ui: &mut Ui, c: Rect, top: f32) -> f32 {
        let p = ui.painter().clone();
        let data = if self.game_ok {
            Some(game::title_data_dir(std::path::Path::new(
                &self.config.game_path,
            )))
        } else {
            None
        };
        caption(&p, pos2(c.min.x, top), Align2::LEFT_TOP, "Saves");
        let shown = match &data {
            Some(d) => fit_end(
                ui,
                &saves::saves_dir(d).display().to_string(),
                font(12.5, "regular"),
                c.width(),
            ),
            None => "Pick the game folder first.".to_string(),
        };
        p.text(
            pos2(c.min.x, top + 20.),
            Align2::LEFT_TOP,
            shown,
            font(12.5, "regular"),
            TEXT_MUTED,
        );
        let sy = top + 46.;
        if button(
            ui,
            Rect::from_min_size(pos2(c.min.x, sy), vec2(132., CONTROL)),
            "saves-open",
            "Open folder",
            Kind::Secondary,
            data.is_some(),
            Some(Icon::Folder),
        ) {
            if let Some(d) = &data {
                saves::open_folder(&saves::saves_dir(d));
            }
        }
        if button(
            ui,
            Rect::from_min_size(pos2(c.min.x + 140., sy), vec2(132., CONTROL)),
            "saves-backup",
            "Back up now",
            Kind::Secondary,
            data.is_some() && self.running.is_none(),
            Some(Icon::Download),
        ) {
            self.save_note = self.backup_saves().unwrap_or_default();
        }
        p.text(
            pos2(c.min.x, sy + CONTROL + 12.),
            Align2::LEFT_TOP,
            fit_end(ui, &self.save_note, font(12.5, "regular"), c.width()),
            font(12.5, "regular"),
            TEXT_MUTED,
        );
        p.text(
            pos2(c.min.x, sy + CONTROL + 32.),
            Align2::LEFT_TOP,
            crate::i18n::catalog::message(
                "saves.retention",
                &[("count", &saves::KEEP.to_string())],
            ),
            font(12., "regular"),
            TEXT_FAINT,
        );

        sy + CONTROL + 52.
    }
}
