//! Settings: options.
use crate::theme::*;
use crate::view::header::update_staged_label;
use crate::Launcher;
use crate::providers::ui_schema::{ToggleSetting, ToggleSpec, MOTION_TOGGLE, AUTO_MENU_TOGGLE, INTEGRATION_TOGGLES, SHADER_TIMEOUTS};
use crate::{game, VERSION};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Stroke, Ui};

impl Launcher {
    fn option_toggle(&mut self, ui: &mut Ui, row: Rect, spec: &ToggleSpec) -> bool {
        crate::providers::components::ComponentRegistry::setting_row(ui, row, spec.id, spec.title, spec.detail, 70., None);
        let mut value = self.editor_view_model().toggle(spec.setting);
        if crate::providers::components::ComponentRegistry::toggle(ui, Rect::from_center_size(pos2(row.max.x - 44., row.center().y), vec2(40., 24.)), spec.id, &mut value, true) {
            self.dispatch(crate::providers::commands::Command::SetToggle(spec.setting,value));
            return true;
        }
        false
    }

    pub(in crate::view) fn options_block(&mut self,block:crate::providers::presentation::BlockId,ui:&mut Ui,c:Rect)->f32{
        use crate::providers::presentation::BlockId::*;
        match block{
            OptionLanguage=>{self.settings_language(ui,c);c.top()+102.}
            OptionAccessibility=>{self.settings_accessibility(ui,c);c.top()+102.}
            OptionTheme=>{self.settings_theme(ui,c);c.top()+130.}
            OptionPlay=>self.settings_play_options(ui,c),
            OptionCache=>self.settings_cache(ui,c,c.top()),
            OptionIntegrations=>{self.settings_integrations(ui,c,c.top());self.page_bottom}
            PackageManager=>self.presentation_package_panel(ui,c),
            _=>unreachable!()
        }
    }

    fn settings_theme(&mut self, ui: &mut Ui, c: Rect) {
        use crate::providers::theme_provider::ThemeId;
        let row = Rect::from_min_size(pos2(c.min.x,c.min.y + 26.), vec2(c.width().min(640.),58.));
        let (title, detail) = match self.config.language {
            crate::i18n::Language::Ru => ("Оформление", "Локальная тема лаунчера, без изменения настроек игры."),
            crate::i18n::Language::Fr => ("Apparence", "Thème local, sans modifier les paramètres du jeu."),
            crate::i18n::Language::Es => ("Apariencia", "Tema local, sin cambiar los ajustes del juego."),
            _ => ("Theme", "Local launcher appearance, without changing game settings."),
        };
        setting_row(ui, row, "local-theme", title, detail, 340., None);
        let labels = ThemeId::ALL.map(|theme| theme.label());
        let selected = ThemeId::ALL.iter().position(|t| *t == self.config.theme);
        if let Some(i) = crate::providers::components::ComponentRegistry::segments(ui, pos2(row.right()-16.,row.center().y), "local-theme-select", &labels, selected, &[], SegmentStyle { width: 104., height: 34., gap: 4., font_size: 14. }) {
            self.dispatch(crate::providers::commands::Command::SetTheme(ThemeId::ALL[i]));
        }
        if self.config.theme==ThemeId::Local {
            let error=crate::providers::theme_provider::package_error(ui.ctx());
            let note=error.unwrap_or("Local theme loaded - automatic reload active.");
            let text=if error.is_some(){WARNING}else{TEXT_MUTED};
            ui.painter().text(pos2(row.left(),row.bottom()+12.),Align2::LEFT_CENTER,fit(ui,note,font(12.,"regular"),row.width()-120.),font(12.,"regular"),text);
            if button(ui,Rect::from_min_size(pos2(row.right()-104.,row.bottom()+2.),vec2(104.,24.)),"reload-local-theme","Reload",Kind::Secondary,true,None){
                self.dispatch(crate::providers::commands::Command::ReloadTheme);
            }
        }
    }

    fn settings_language(&mut self, ui: &mut Ui, c: Rect) {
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
            self.dispatch(crate::providers::commands::Command::SetLanguage(chosen));
        }
    }

    fn settings_accessibility(&mut self, ui: &mut Ui, c: Rect) {
        let motion_row =
            Rect::from_min_size(pos2(c.min.x, c.min.y + 26.), vec2(c.width().min(640.), 58.));
        if self.option_toggle(ui, motion_row, &MOTION_TOGGLE) {
            crate::motion::set_reduced(ui.ctx(), self.config.reduced_motion);
        }

    }

    fn settings_play_options(&mut self, ui: &mut Ui, c: Rect) -> f32 {
        let row = Rect::from_min_size(pos2(c.min.x, c.min.y + 28.), vec2(c.width().min(640.), 58.));
        self.option_toggle(ui, row, &AUTO_MENU_TOGGLE);

        let row = Rect::from_min_size(
            pos2(c.min.x, row.max.y + 10.),
            vec2(c.width().min(640.), 58.),
        );
        let sub = crate::i18n::catalog::message(
            "shader.timeout",
            &[("seconds", &self.editor_view_model().shader_timeout.to_string())],
        );
        setting_row(ui, row, "skip-slow", "Skip slow shaders", &sub, 232., None);
        let setting = ToggleSetting::SkipSlow;
        let mut on = self.editor_view_model().toggle(setting);
        if switch(
            ui,
            Rect::from_center_size(pos2(row.max.x - 44., row.center().y), vec2(40., 24.)),
            "skip-slow",
            &mut on,
        ) {
            self.dispatch(crate::providers::commands::Command::SetToggle(setting,on));
        }
        for (k, secs) in SHADER_TIMEOUTS.iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(row.max.x - 88. - (3 - k) as f32 * 46., row.center().y - 14.),
                vec2(42., 28.),
            );
            let kind = if self.editor_view_model().shader_timeout == *secs {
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
                self.editor_view_model().toggle(ToggleSetting::SkipSlow) && self.running.is_none(),
                None,
            ) {
                self.edit(crate::providers::bindings::TIMEOUT.change(*secs));
            }
        }

        row.max.y + 28.
    }

    fn settings_cache(&mut self, ui: &mut Ui, c: Rect, top: f32) -> f32 {
        let p = ui.painter().clone();
        p.text(pos2(c.min.x, top + 20.), Align2::LEFT_TOP, crate::i18n::catalog::tr("Translated shaders go to <folder>\\scarlett (World) or <folder>\\dxil (Classic, about 40 GB)."), font(12.5, "regular"), TEXT_MUTED);
        let field = Rect::from_min_size(pos2(c.min.x, top + 46.), vec2(c.width().min(640.), 44.));
        let busy = self.running.is_some();
        let mut draft=crate::providers::bindings::CACHE.get(&self.editor_view_model());
        if text_field(
            ui,
            field,
            "cache-edit",
            &mut draft,
            "Folder",
            Some(Icon::Folder),
            !busy,
        )
        .changed()
        {
            self.edit(crate::providers::bindings::CACHE.change(draft));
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
            self.edit(crate::providers::bindings::CACHE.change(game::default_cache()));
        }
        let dir = self.editor_view_model().cache.trim().to_string();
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
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let p = ui.painter().clone();
        // ---- updates, Discord, hardware report: one compact row each
        let w = c.width().min(640.);
        let mut y = top;
        let mut row = |h: f32| {
            let r = Rect::from_min_size(pos2(c.min.x, y), vec2(w, h));
            y += h + 8.;
            p.rect_filled(r, paint_tokens.radius, paint_tokens.color(BG_100));
            p.rect_stroke(
                r,
                paint_tokens.radius,
                Stroke::new(1.0_f32, paint_tokens.color(LINE)),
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
                paint_tokens.color(ACCENT)
            } else {
                TEXT_MUTED
            },
        );
        let setting = ToggleSetting::AutoUpdate;
        let mut on = self.editor_view_model().toggle(setting);
        if switch(
            ui,
            Rect::from_center_size(pos2(r.max.x - 44., r.center().y), vec2(40., 24.)),
            "auto-update",
            &mut on,
        ) {
            self.dispatch(crate::providers::commands::Command::SetToggle(setting,on));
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
                    self.dispatch(crate::providers::commands::Command::RestartIntoUpdate);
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
                self.dispatch(crate::providers::commands::Command::UpdateNow);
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
            self.dispatch(crate::providers::commands::Command::CheckUpdate);
        }
        if self.providers.updates.has_previous()
            && link(
                ui,
                pos2(r.max.x - 84. - 120., r.max.y + 4.),
                Align2::LEFT_TOP,
                "upd-rollback",
                "roll back to the previous version",
            )
        {
            self.dispatch(crate::providers::commands::Command::RollbackUpdate);
        }
        y += 10.;

        for spec in INTEGRATION_TOGGLES {
            let r = Rect::from_min_size(pos2(c.min.x, y), vec2(w, 58.));
            y += 66.;
            self.option_toggle(ui, r, spec);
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
            self.dispatch(crate::providers::commands::Command::HardwareReport);
        }
        self.page_bottom = r.max.y + 12.;
    }
}
