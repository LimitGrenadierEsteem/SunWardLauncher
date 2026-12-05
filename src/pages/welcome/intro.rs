use super::*;

impl Launcher {
    pub(super) fn welcome_intro(&mut self, ui: &mut Ui, p: &egui::Painter, layout: &WelcomeLayout) {
        let x = layout.x;
        let mut y = layout.y;
        let next = layout.next;
                layout.heading(p, "Welcome", "ScarlettPort runs your own console dump on this PC. Four short steps: your name, the game folder, setup, and a one-time preparation.", &mut y);
                layout.line(ui, p, y, "The name other players and the game see for you (up to 15 characters; empty keeps the default).", TEXT_MUTED);
                let r = text_field(ui, Rect::from_min_size(pos2(x, y + 26.), vec2(320., 48.)), "wz-name", &mut self.name_edit, "Player name", None, true);
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if button(ui, next, "wz-next0", "Next", Kind::Primary, true, Some(Icon::Chevron)) || enter {
                    self.dispatch(crate::providers::commands::Command::SetPlayerName);
                    self.dispatch(crate::providers::commands::Command::WizardStep(1));
                    if !self.game_ok && self.wizard.search_end.is_none() {
                        self.dispatch(crate::providers::commands::Command::StartSearch);
                    }
                }
    }
}
