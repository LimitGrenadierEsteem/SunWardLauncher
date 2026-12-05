use super::*;

impl Launcher {
    pub(super) fn welcome_prepare(&mut self, ui: &mut Ui, p: &egui::Painter, layout: &WelcomeLayout) {
        let x = layout.x;
        let mut y = layout.y;
        let body = layout.body;
        let next = layout.next;
        let time = layout.time;
        let tw = layout.tw;
                let building = self.running == Some(RunKind::Precompile);
                let ready = !building && self.shader_preparation_ready();
                layout.heading(p, "Prepare the shaders", "Translates the game's shaders on all cores, once. Updates that keep the shader translator skip this.", &mut y);
                if ready {
                    p.text(pos2(x, y), Align2::LEFT_TOP, crate::i18n::catalog::tr("Shaders up to date"), font(15., "semibold"), SUCCESS);
                    layout.line(ui, p, y + 26., "Nothing to prepare for this engine, driver and preset.", TEXT_MUTED);
                } else if let Some(b) = self.build.clone().filter(|_| building) {
                    let paused = self.paused();
                    let count = if b.total > 0 { format!(" {} / {}", b.done, b.total) } else { String::new() };
                    p.text(pos2(x, y), Align2::LEFT_TOP, format!("{}{count}", if paused { "Paused" } else { b.name }), font(15., "semibold"), TEXT);
                    let eta = crate::flow::eta_secs(b.started.elapsed().as_secs(), b.overall).map(|s| format!("about {} left", crate::flow::duration(s))).unwrap_or_else(|| "estimating the time left…".into());
                    layout.line(ui, p, y + 24., &format!("Step {} of {}  ·  {eta}  ·  {} jobs  ·  {}", b.phase, b.phases, b.jobs, b.current), TEXT_MUTED);
                    progress(p, Rect::from_min_size(pos2(x, y + 50.), vec2(tw, 3.)), Some(b.overall), time);
                    if button(ui, Rect::from_min_size(pos2(x, y + 66.), vec2(150., 38.)), "wz-pause", if paused { "Resume" } else { "Pause" }, Kind::Secondary, true, Some(if paused { Icon::Play } else { Icon::Stop })) {
                        self.dispatch(crate::providers::commands::Command::TogglePause);
                    }
                } else {
                    let t = if self.status.is_empty() { "Not prepared yet.".to_string() } else { self.status.clone() };
                    layout.line(ui, p, y, &t, TEXT_MUTED);
                    if button(ui, Rect::from_min_size(pos2(x, y + 30.), vec2(190., 38.)), "wz-build", "Prepare now", Kind::Primary, self.engine_ready() && self.running.is_none(), Some(Icon::Download)) {
                        self.dispatch(crate::providers::commands::Command::PrepareShaders);
                    }
                }
                if ready {
                    if button(ui, next, "wz-next3", "Next", Kind::Primary, true, Some(Icon::Chevron)) {
                        self.dispatch(crate::providers::commands::Command::WizardStep(4));
                    }
                } else {
                    layout.line(ui, p, body.max.y - 92., "Playing without preparing works, but the game stutters while shaders compile live the first time.", TEXT_FAINT);
                    if button(ui, Rect::from_min_size(pos2(x, body.max.y - 64.), vec2(250., 40.)), "wz-playnow", "Play now without preparing", Kind::Secondary, self.game_ok && self.engine_ready(), Some(Icon::Play)) {
                        self.pause.store(false, std::sync::atomic::Ordering::Relaxed);
                        self.dispatch(crate::providers::commands::Command::FinishWizard);
                        self.dispatch(crate::providers::commands::Command::Navigate(Page::Play));
                        if building {
                            self.play_after_build = true;
                            self.dispatch(crate::providers::commands::Command::SkipPreparation);
                        } else {
                            self.dispatch(crate::providers::commands::Command::Play { skip_preparation: true });
                        }
                    }
                }
    }
}
