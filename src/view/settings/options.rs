//! Settings: options.
use crate::theme::*;
use crate::view::header::update_staged_label;
use crate::Launcher;
use crate::{game, VERSION};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Stroke, Ui};

impl Launcher {
    pub(super) fn settings_options(&mut self, ui: &mut Ui, c: Rect) {
        self.settings_language(ui, c);
        self.settings_accessibility(ui, c.translate(vec2(0., 102.)));
        let content = c.translate(vec2(0., 204.));
        let cache_top = self.settings_play_options(ui, content);
        let integrations_top = self.settings_cache(ui, content, cache_top);
        self.settings_integrations(ui, content, integrations_top);
    }

    fn settings_language(&mut self, ui: &mut Ui, c: Rect) {
        let p = ui.painter().clone();
        caption(&p, c.min, Align2::LEFT_TOP, "language.title");
        let language_row =
            Rect::from_min_size(pos2(c.min.x, c.min.y + 26.), vec2(c.width().min(640.), 58.));
        setting_row(
            ui,
            language_row,
            "language.title",
            "language.title",
            "language.description",
            348.,
            None,
        );
        let languages = crate::i18n::Language::ALL;
        let labels = languages.map(|language| language.native_name());
        let selected = languages
            .iter()
            .position(|&language| language == self.config.language);
        let style = SegmentStyle {
            width: 80.,
            height: 34.,
            gap: 4.,
            font_size: 14.,
        };
        let picked = segmented(
            ui,
            pos2(language_row.right() - 16., language_row.center().y),
            "ui-language",
            &labels,
            selected,
            &[],
            style,
        );
        let chosen = picked
            .map(|index| languages[index])
            .unwrap_or(self.config.language);
        if chosen != self.config.language {
            self.config.language = chosen;
            crate::i18n::catalog::set_language(chosen);
            self.settings_search.clear();
            self.save();
            ui.ctx().request_repaint();
        }
    }

    fn settings_accessibility(&mut self, ui: &mut Ui, c: Rect) {
        let p = ui.painter().clone();
        caption(&p, c.min, Align2::LEFT_TOP, "Accessibility");
        let motion_row =
            Rect::from_min_size(pos2(c.min.x, c.min.y + 26.), vec2(c.width().min(640.), 58.));
        setting_row(
            ui,
            motion_row,
            "Reduced motion",
            "Reduced motion",
            "Disable decorative slides, fades and control transitions.",
            70.,
            None,
        );
        let mut reduced = self.config.reduced_motion;
        if switch(
            ui,
            Rect::from_center_size(
                pos2(motion_row.max.x - 44., motion_row.center().y),
                vec2(40., 24.),
            ),
            "reduced-motion",
            &mut reduced,
        ) {
            self.config.reduced_motion = reduced;
            crate::motion::set_reduced(ui.ctx(), reduced);
            self.save();
        }
    }

    fn settings_play_options(&mut self, ui: &mut Ui, c: Rect) -> f32 {
        let p = ui.painter().clone();
        caption(&p, pos2(c.min.x, c.min.y), Align2::LEFT_TOP, "Play options");
        let row = Rect::from_min_size(pos2(c.min.x, c.min.y + 28.), vec2(c.width().min(640.), 58.));
        setting_row(
            ui,
            row,
            "Auto-advance menus",
            "Auto-advance menus",
            "Presses A every 6 s from 22 s to 70 s to pass the title and account screens.",
            70.,
            None,
        );
        let sw = Rect::from_center_size(pos2(row.max.x - 44., row.center().y), vec2(40., 24.));
        let mut on = self.config.auto_menu;
        if switch(ui, sw, "auto-menu", &mut on) {
            self.config.auto_menu = on;
            self.save();
        }

        let row = Rect::from_min_size(
            pos2(c.min.x, row.max.y + 10.),
            vec2(c.width().min(640.), 58.),
        );
        let sub = crate::i18n::catalog::message(
            "shader.timeout",
            &[("seconds", &self.config.slow_secs.to_string())],
        );
        setting_row(ui, row, "skip-slow", "Skip slow shaders", &sub, 232., None);
        let mut on = self.config.skip_slow;
        if switch(
            ui,
            Rect::from_center_size(pos2(row.max.x - 44., row.center().y), vec2(40., 24.)),
            "skip-slow",
            &mut on,
        ) {
            self.config.skip_slow = on;
            self.save();
        }
        for (k, secs) in [30u64, 60, 180].iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(row.max.x - 88. - (3 - k) as f32 * 46., row.center().y - 14.),
                vec2(42., 28.),
            );
            let kind = if self.config.slow_secs == *secs {
                Kind::Primary
            } else {
                Kind::Secondary
            };
            if button(
                ui,
                r,
                ("slow", k),
                &format!("{secs}s"),
                kind,
                self.config.skip_slow && self.running.is_none(),
                None,
            ) {
                self.config.slow_secs = *secs;
                self.save();
            }
        }

        row.max.y + 28.
    }

    fn settings_cache(&mut self, ui: &mut Ui, c: Rect, top: f32) -> f32 {
        let p = ui.painter().clone();
        caption(&p, pos2(c.min.x, top), Align2::LEFT_TOP, "Cache location");
        p.text(pos2(c.min.x, top + 20.), Align2::LEFT_TOP, crate::i18n::catalog::tr("Translated shaders go to <folder>\\scarlett (World) or <folder>\\dxil (Classic, about 40 GB)."), font(12.5, "regular"), TEXT_MUTED);
        let field = Rect::from_min_size(pos2(c.min.x, top + 46.), vec2(c.width().min(640.), 44.));
        let busy = self.running.is_some();
        if text_field(
            ui,
            field,
            "cache-edit",
            &mut self.config.cache_dir,
            "Folder",
            Some(Icon::Folder),
            !busy,
        )
        .changed()
        {
            self.cache_free = None;
            self.save();
        }
        let by = field.max.y + 10.;
        if button(
            ui,
            Rect::from_min_size(pos2(c.min.x, by), vec2(150., CONTROL)),
            "cache-default",
            "Use default",
            Kind::Secondary,
            !busy,
            Some(Icon::Refresh),
        ) {
            self.config.cache_dir = game::default_cache();
            self.cache_free = None;
            self.save();
        }
        let dir = self.config.cache_dir.trim().to_string();
        let drive = if dir.as_bytes().get(1) == Some(&b':') {
            format!("{}:", dir[..1].to_uppercase())
        } else {
            "That drive".to_string()
        };
        let (text, color) = match self.cache_free.and_then(|(_, f)| f) {
            Some(f) if f < game::LOW_SPACE => (
                crate::i18n::catalog::message(
                    "cache.low_space",
                    &[("drive", &drive), ("free", &game::human(f))],
                ),
                WARNING,
            ),
            Some(f) => (
                crate::i18n::catalog::message(
                    "cache.free_space",
                    &[("drive", &drive), ("free", &game::human(f))],
                ),
                SUCCESS,
            ),
            None => (
                "Free space unknown: the folder or its drive was not found.".to_string(),
                WARNING,
            ),
        };
        p.text(
            pos2(c.min.x, by + CONTROL + 12.),
            Align2::LEFT_TOP,
            text,
            font(12.5, "regular"),
            color,
        );

        by + CONTROL + 44.
    }

    fn settings_integrations(&mut self, ui: &mut Ui, c: Rect, top: f32) {
        let p = ui.painter().clone();
        // ---- updates, Discord, hardware report: one compact row each
        let w = c.width().min(640.);
        let mut y = top;
        let mut row = |h: f32| {
            let r = Rect::from_min_size(pos2(c.min.x, y), vec2(w, h));
            y += h + 8.;
            p.rect_filled(r, RADIUS_MD, BG_100);
            p.rect_stroke(
                r,
                RADIUS_MD,
                Stroke::new(1.0_f32, LINE),
                egui::StrokeKind::Inside,
            );
            r
        };
        let r = row(58.);
        p.text(
            pos2(r.min.x + 18., r.center().y - 9.),
            Align2::LEFT_CENTER,
            crate::i18n::catalog::tr("Updates"),
            font(15., "semibold"),
            TEXT,
        );
        let note = match &self.updates.update {
            Some(u) if self.updates.update_note.is_empty() || self.updates.update_note.starts_with("Checking") => {
                crate::i18n::catalog::message("update.available", &[("version", &u.version)])
            }
            _ if !self.updates.update_note.is_empty() => self.updates.update_note.clone(),
            _ => crate::i18n::catalog::message("update.start_check", &[("version", VERSION)]),
        };
        p.text(
            pos2(r.min.x + 18., r.center().y + 10.),
            Align2::LEFT_CENTER,
            fit(
                ui,
                crate::i18n::catalog::tr(&note),
                font(12., "regular"),
                w - 330.,
            ),
            font(12., "regular"),
            if self.updates.update.is_some() {
                ACCENT
            } else {
                TEXT_MUTED
            },
        );
        let mut on = self.config.auto_update;
        if switch(
            ui,
            Rect::from_center_size(pos2(r.max.x - 44., r.center().y), vec2(40., 24.)),
            "auto-update",
            &mut on,
        ) {
            self.config.auto_update = on;
            self.save();
        }
        let br = Rect::from_min_size(
            pos2(r.max.x - 84. - 120., r.center().y - 14.),
            vec2(116., 28.),
        );
        if let Some(u) = self.updates.update.clone() {
            if update_staged_label(&self.updates.update_note) {
                if button(
                    ui,
                    br,
                    "upd-restart",
                    "Restart now",
                    Kind::Primary,
                    self.running.is_none(),
                    Some(Icon::Refresh),
                ) {
                    self.restart_into_update(ui.ctx());
                }
            } else if button(
                ui,
                br,
                "upd-get",
                "Update now",
                Kind::Primary,
                !self.updates.update_busy,
                Some(Icon::Download),
            ) {
                let _ = &u;
                self.update_now(ui.ctx());
            }
        } else if button(
            ui,
            br,
            "upd-check",
            "Check now",
            Kind::Secondary,
            !self.updates.update_busy,
            Some(Icon::Refresh),
        ) {
            self.check_update();
        }
        if crate::update::has_previous()
            && link(
                ui,
                pos2(r.max.x - 84. - 120., r.max.y + 4.),
                Align2::LEFT_TOP,
                "upd-rollback",
                "roll back to the previous version",
            )
        {
            self.updates.update_note = match crate::update::request_rollback() {
                Ok(()) => {
                    "The previous version is restored the next time you start the launcher.".into()
                }
                Err(e) => e,
            };
        }
        y += 10.;

        let r = Rect::from_min_size(pos2(c.min.x, y), vec2(w, 58.));
        y += 66.;
        let sub = "Shows Sunward PC, what you are doing and for how long (needs Discord running).";
        setting_row(ui, r, "discord", "Discord status", sub, 70., None);
        let mut on = self.config.discord;
        if switch(
            ui,
            Rect::from_center_size(pos2(r.max.x - 44., r.center().y), vec2(40., 24.)),
            "discord",
            &mut on,
        ) {
            self.config.discord = on;
            self.save();
        }

        let r = Rect::from_min_size(pos2(c.min.x, y), vec2(w, 58.));
        y += 66.;
        let sub = "Automatically hide in the tray during play and restore the window when the game ends.";
        setting_row(
            ui,
            r,
            "min-play",
            "Hide in tray while playing",
            sub,
            70.,
            None,
        );
        let mut on = self.config.minimize_on_play;
        if switch(
            ui,
            Rect::from_center_size(pos2(r.max.x - 44., r.center().y), vec2(40., 24.)),
            "min-play",
            &mut on,
        ) {
            self.config.minimize_on_play = on;
            self.save();
        }

        let r = Rect::from_min_size(pos2(c.min.x, y), vec2(w, 58.));
        let sub = if self.diagnostics.report_note.is_empty() {
            "Opens a prefilled GitHub issue: GPU, driver, CPU, RAM, Windows, fps and the last 200 log lines (your name and folders removed)."
        } else {
            self.diagnostics.report_note.as_str()
        };
        setting_row(ui, r, "hw-report", "Hardware report", sub, 148., None);
        if button(
            ui,
            Rect::from_min_size(
                pos2(r.max.x - 18. - 130., r.center().y - 14.),
                vec2(130., 28.),
            ),
            "hw-report",
            "Send report",
            Kind::Secondary,
            true,
            Some(Icon::Info),
        ) {
            let ctx = ui.ctx().clone();
            self.hardware_report(&ctx);
        }
        self.page_bottom = r.max.y + 12.;
    }
}
