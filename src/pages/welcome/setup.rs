use super::*;

impl Launcher {
    pub(super) fn welcome_setup(&mut self, ui: &mut Ui, p: &egui::Painter, layout: &WelcomeLayout) {
        let x = layout.x;
        let mut y = layout.y;
        let next = layout.next;
        let tw = layout.tw;
                layout.heading(p, "Setup", "What the runtime needs is put in place. Nothing else on your PC is changed.", &mut y);
                if self.wizard.setup_notes.is_empty() && self.game_complete() && self.engine_ready() && !self.engine_selection_locked() && !self.verify_busy && !self.folder_busy {
                    self.dispatch(crate::providers::commands::Command::RunSetup);
                }
                for (i, (ok, n)) in self.wizard.setup_notes.iter().enumerate() {
                    let yy = y + i as f32 * 24.;
                    dot(p, pos2(x + 4., yy + 8.), if *ok { SUCCESS } else { DANGER });
                    p.text(pos2(x + 16., yy), Align2::LEFT_TOP, fit(ui, n, font(13., "regular"), tw - 16.), font(13., "regular"), if *ok { TEXT } else { DANGER });
                }
                let ok = !self.wizard.setup_notes.is_empty() && self.wizard.setup_notes.iter().all(|(o, _)| *o) && self.game_complete() && self.engine_ready() && !self.engine_selection_locked();
                if !self.engine_ready() {
                    layout.line(ui, p, y + self.wizard.setup_notes.len() as f32 * 24. + 8., &self.runtime.runtime_note.clone(), DANGER);
                }
                if button(ui, next, "wz-next2", "Prepare", Kind::Primary, ok, Some(Icon::Chevron)) {
                    self.dispatch(crate::providers::commands::Command::WizardStep(3));
                    if !self.shader_preparation_ready() && self.running.is_none() {
                        self.dispatch(crate::providers::commands::Command::PrepareShaders);
                    }
            }
    }
}
