use super::*;

impl Launcher {
    pub(super) fn welcome_ready(&mut self, ui: &mut Ui, p: &egui::Painter, layout: &WelcomeLayout) {
        let x = layout.x;
        let mut y = layout.y;
        let body = layout.body;
        let next = layout.next;
        let back = layout.back;
                layout.heading(p, "Ready", "Menus are not skipped: press A (or Enter) on the account screen. Loading takes 1 to 2 minutes.", &mut y);
                let name = if self.config.player_name.is_empty() { "default".to_string() } else { self.config.player_name.clone() };
                let rows = [
                    ("Player", name),
                    ("Game", if self.game_ok { self.config.game_path.clone() } else { "not set".into() }),
                    ("Shaders", if self.shader_preparation_ready() { "up to date".into() } else { "compile in game".into() }),
                    ("Preset", format!("{}  ·  change it on the Play page", presets::label(&self.config.preset))),
                ];
                for (i, (k, v)) in rows.iter().enumerate() {
                    p.text(pos2(x, y + i as f32 * 24.), Align2::LEFT_TOP, *k, font(13., "semibold"), TEXT_FAINT);
                    p.text(pos2(x + 90., y + i as f32 * 24.), Align2::LEFT_TOP, fit(ui, v, font(13., "regular"), body.width() - 380.), font(13., "regular"), TEXT);
                }
                if button(ui, back, "wz-back4", "Back", Kind::Secondary, true, None) {
                    self.dispatch(crate::providers::commands::Command::WizardStep(3));
                }
                if button_font(ui, next, "wz-play", "PLAY", Kind::Primary, self.game_ok && self.engine_ready(), Some(Icon::Play), font(15., "black"), 2.) {
                    self.dispatch(crate::providers::commands::Command::FinishWizard);
                    self.dispatch(crate::providers::commands::Command::Navigate(Page::Play));
                    self.dispatch(crate::providers::commands::Command::Play { skip_preparation: false });
                }
                if link(ui, pos2(next.center().x, next.max.y + 4.), Align2::CENTER_TOP, "wz-finish", "finish without playing") {
                    self.dispatch(crate::providers::commands::Command::FinishWizard);
                    self.dispatch(crate::providers::commands::Command::Navigate(Page::Play));
                }
    }
}
