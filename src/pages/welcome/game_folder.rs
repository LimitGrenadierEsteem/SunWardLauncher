use super::*;

impl Launcher {
    pub(super) fn welcome_game_folder(&mut self, ui: &mut Ui, p: &egui::Painter, layout: &WelcomeLayout) {
        let x = layout.x;
        let mut y = layout.y;
        let body = layout.body;
        let next = layout.next;
        let time = layout.time;
                layout.heading(p, "Find your game folder", &crate::i18n::catalog::message("setup.search_folder", &[("file", GAME_EXE)]), &mut y);
                let searching = self.wizard.search.is_some();
                let found = self.wizard.found_games.len();
                let state = if searching {
                    format!("Searching your drives… {} s  ·  {found} found", self.wizard.search_started.map_or(0, |s| s.elapsed().as_secs()))
                } else {
                    match self.wizard.search_end {
                        Some(true) => crate::i18n::catalog::message("setup.search_done", &[("count", &found.to_string())]),
                        Some(false) => crate::i18n::catalog::message("setup.search_stopped", &[("count", &found.to_string())]),
                        None => "Not searched yet.".into(),
                    }
                };
                layout.line(ui, p, y, &state, TEXT_MUTED);
                if searching {
                    progress(p, Rect::from_min_size(pos2(x, y + 22.), vec2(300., 3.)), None, time);
                    if link(ui, pos2(x + 320., y), Align2::LEFT_TOP, "wz-cancel", "cancel") {
                        self.dispatch(crate::providers::commands::Command::CancelSearch);
                    }
                } else if link(ui, pos2(x + text_width(ui, &state, font(13., "regular")) + 16., y), Align2::LEFT_TOP, "wz-again", "search again") {
                    self.dispatch(crate::providers::commands::Command::StartSearch);
                }
                y += 34.;
                let w = body.width() - 48.;
                let mut pick = None;
                for (i, g) in self.wizard.found_games.iter().take(3).enumerate() {
                    let r = Rect::from_min_size(pos2(x, y + i as f32 * 54.), vec2(w, 48.));
                    let sel = self.game_ok && std::path::Path::new(&self.config.game_path) == g.as_path();
                    let name = g.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if choice(ui, r, ("wz-found", i), &name, &fit(ui, &g.display().to_string(), font(12., "regular"), w - 60.), sel) {
                        pick = Some(g.clone());
                    }
                }
                if let Some(g) = pick {
                    self.dispatch(crate::providers::commands::Command::UseFolder(g));
                    self.dispatch(crate::providers::commands::Command::VerifyFiles);
                }
                y += self.wizard.found_games.len().min(3) as f32 * 54. + 6.;
                if button(ui, Rect::from_min_size(pos2(x, y), vec2(150., 36.)), "wz-pick", "Browse…", Kind::Secondary, !self.folder_busy, Some(Icon::Folder)) {
                    self.dispatch(crate::providers::commands::Command::PickGameFolder);
                }
                y += 48.;
                if self.game_ok {
                    let (t, c) = match &self.verify {
                        None => ("Checking the game files…".to_string(), TEXT_MUTED),
                        Some(r) if r.pack_problem => ("pack\\ is missing or split: the game crashes at boot until it is whole.".to_string(), DANGER),
                        Some(r) => match r.worst() {
                            Level::Ok => (format!("All game files found  ·  {}", crate::game::summary(&self.game_checks)), SUCCESS),
                            _ => {
                                let missing: Vec<&str> = r.findings.iter().filter(|f| f.level != Level::Ok).map(|f| f.title.as_str()).take(3).collect();
                                (format!("{} problem(s): {}  (the game may not start; show details)", r.problems(), missing.join(", ")), WARNING)
                            }
                        },
                    };
                    layout.line(ui, p, y, &t, c);
                    if self.verify.as_ref().is_some_and(|r| r.problems() > 0) && link(ui, pos2(x, y + 20.), Align2::LEFT_TOP, "wz-details", "show details") {
                        self.dispatch(crate::providers::commands::Command::Navigate(Page::Verify));
                    }
                } else if !self.folder_note.0.is_empty() {
                    layout.line(ui, p, y, &self.folder_note.0.clone(), WARNING);
                }
                if button(ui, next, "wz-next1", "Next", Kind::Primary, self.game_ok, Some(Icon::Chevron)) {
                    self.dispatch(crate::providers::commands::Command::CancelSearch);
                    self.dispatch(crate::providers::commands::Command::RunSetup);
                    self.dispatch(crate::providers::commands::Command::WizardStep(2));
                }
    }
}
