use super::*;

impl Launcher {
// ------------------------------------------------------------------ settings: features

    /// One feature row: title, explanation, the "restart needed" badge; returns the row rect.
    fn feature_row(&self, ui: &mut Ui, w: f32, title: &str, sub: &str, restart: bool, changed: bool, control_w: f32, switches: &[&str]) -> Rect {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let lang=self.config.language;
        let (label_title,label_sub)=lang.feature(title,sub);
        let r = Self::take(ui, w, 58.);
        let p = ui.painter().clone();
        card(&p, r, paint_tokens.color(LINE));
        let notice = self.capability_notice(switches);
        let status = notice.map(|(label, unsupported)| (label, if unsupported { WARNING } else { TEXT_FAINT }))
            .or_else(|| restart.then(|| if changed { (lang.tr("restart the game to apply","перезапустите игру"), paint_tokens.color(ACCENT)) } else { (lang.tr("restart needed","нужен перезапуск"), TEXT_FAINT) }));
        let label_width = (w - control_w - 40.).max(20.);
        let title_width = text_width(ui, label_title, font(14.5, "semibold"));
        p.text(pos2(r.min.x + 18., r.center().y - 9.), Align2::LEFT_CENTER, fit(ui, label_title, font(14.5, "semibold"), label_width), font(14.5, "semibold"), TEXT);
        if let Some((text, color)) = status {
            let x = r.min.x + 18. + title_width + 10.;
            let remaining = (r.max.x - control_w - x - 12.).max(0.);
            if remaining > 48. {
                let shown = fit(ui, text, font(10.5, "semibold"), remaining - 14.);
                pill(ui, pos2(x, r.center().y - 9.), &shown, color);
            }
        }
        p.text(pos2(r.min.x + 18., r.center().y + 10.), Align2::LEFT_CENTER, fit(ui, label_sub, font(12., "regular"), w - control_w - 40.), font(12., "regular"), TEXT_MUTED);
        let help = lang.feature(title,crate::settings_search::feature_help(title).unwrap_or(sub)).1;
        let label = Rect::from_min_max(r.min, pos2((r.max.x - control_w).max(r.min.x + 36.), r.max.y));
        ui.interact(label, ui.id().with(("feature-help", title)), Sense::hover()).on_hover_ui(|ui| {
            ui.label(crate::i18n::catalog::tr(help));
            if let Some((notice, unsupported)) = notice {
                ui.colored_label(if unsupported { WARNING } else { TEXT_MUTED }, notice);
            }
        });
        r
    }

    pub(crate) fn settings_features(&mut self,ui:&mut Ui,c:Rect,sections:&[crate::providers::presentation::FeatureSection]){
        let fsr = crate::providers::capabilities::CapabilityRegistry::fsr_available(self);
        self.scrolled(ui, c, "ft-scroll", |me, ui, w| {
            let w = w.min(720.);
            let p = ui.painter().clone();
            let r = Self::take(ui, w, 34.);
            caption(&p, r.min, Align2::LEFT_TOP, "Feature library");
            let toml = crate::runtime::data_dir().join("scarlett.toml");
            p.text(pos2(r.min.x, r.min.y + 18.), Align2::LEFT_TOP, crate::i18n::catalog::tr("Set as SCARLETT_* variables and written to the runtime's scarlett.toml at each start."), font(12., "regular"), TEXT_FAINT);
            if link(ui, pos2(r.max.x, r.min.y + 18.), Align2::RIGHT_TOP, "ft-toml", "open scarlett.toml") {
                crate::saves::reveal(&toml);
            }
            use crate::providers::ui_schema::{FeatureControl, FeatureGroup, ChoiceSpec, FEATURES};
            let at_start = me.tuning_at_start.clone();
            let t0 = me.editor_view_model().tuning.clone();
            let mut t = t0.clone();
            let mut edits=Vec::new();
            let draw_choice = |ui: &mut Ui, r: Rect, choice: ChoiceSpec, t: &mut tuning::Tuning, enabled: bool, right: f32, edits: &mut Vec<crate::providers::bindings::Edit>| {
                let allowed: Vec<bool> = (0..choice.labels.len()).map(|i| enabled && choice.enabled(i, fsr)).collect();
                if let Some(i) = segs(ui, r.max.x - right, r.center().y, choice.id, choice.labels, (choice.selected)(t), &allowed, choice.width) {
                    if allowed.get(i).copied().unwrap_or(false) { (choice.select)(t, i); edits.push(crate::providers::bindings::Edit::FeatureChoice(choice.id,i)); }
                }
            };
            for group in sections.iter().map(|s|s.group()) {
                let count=FEATURES.iter().filter(|f|f.group==group).count();
                vice_section(ui,("feature-group",group as u8),crate::i18n::catalog::tr(group.title()),&format!("{count:02}"),true,false,true,|ui|{
                if group == FeatureGroup::Upscaling && !fsr {
                    let r = Self::take(ui, w, 40.);
                    card(&p, r, fade(WARNING, 0.6));
                    icon(&p, Icon::Warning, pos2(r.min.x + 20., r.center().y), 16., WARNING);
                    let note = "FSR is unavailable: install PcFidelityFX.dll, amd_fidelityfx_loader_dx12.dll and amd_fidelityfx_upscaler_dx12.dll in the game libraries folder.";
                    p.text(pos2(r.min.x + 38., r.center().y), Align2::LEFT_CENTER, fit(ui, crate::i18n::catalog::tr(note), font(12., "regular"), w - 60.), font(12., "regular"), TEXT_MUTED);
                }
                for spec in FEATURES.iter().filter(|f| f.group == group) {
                    let enabled = !spec.requires_fsr || (fsr && t.upscaler == "fsr");
                    let changed = at_start.as_ref().is_some_and(|s| (spec.changed)(s, &t0));
                    ui.scope(|ui| {
                        if !enabled { ui.disable(); ui.set_opacity(0.45); }
                        let r = me.feature_row(ui, w, spec.title, spec.detail, spec.restart, changed, spec.width, spec.switches);
                        let rect = Rect::from_center_size(pos2(r.max.x - 40., r.center().y), vec2(40., 24.));
                        match spec.control {
                            FeatureControl::Toggle { get, set } => {
                                let mut value = get(&t);
                                if switch_enabled(ui, rect, spec.id, &mut value, enabled) { set(&mut t, value); edits.push(crate::providers::bindings::Edit::FeatureToggle(spec.id,value)); }
                            }
                            FeatureControl::Choice(choice) => draw_choice(ui,r,choice,&mut t,enabled,14.,&mut edits),
                            FeatureControl::Combined { get, set, choice } => {
                                let mut value = get(&t);
                                if switch_enabled(ui, rect, spec.id, &mut value, enabled) { set(&mut t,value); edits.push(crate::providers::bindings::Edit::FeatureToggle(spec.id,value)); }
                                draw_choice(ui,r,choice,&mut t,enabled && value,76.,&mut edits);
                            }
                            FeatureControl::Discord => {
                                let mut value = me.editor_view_model().toggle(crate::providers::ui_schema::ToggleSetting::Discord);
                                if switch_enabled(ui, rect, spec.id, &mut value, enabled) {
                                    me.dispatch(crate::providers::commands::Command::SetToggle(crate::providers::ui_schema::ToggleSetting::Discord,value));
                                }
                            }
                        }
                    });
                }
                });
            }

            for edit in edits {me.edit(edit);}
        });
    }
}
