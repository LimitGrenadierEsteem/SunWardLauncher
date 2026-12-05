use super::*;

impl Launcher {
    // ------------------------------------------------------------------ verify

    pub(crate) fn files_toolbar(&mut self,ui:&mut Ui,area:Rect)->f32 {
        let model = self.ui_snapshot().files.clone();
        let p = ui.painter().clone();
        let top = area.top();
        caption(
            &p,
            pos2(area.min.x, top + 2.),
            Align2::LEFT_TOP,
            "Game folder",
        );
        let folder = if model.game_found {
            self.config.game_path.clone()
        } else {
            crate::i18n::catalog::message("game.no_folder", &[("file", GAME_EXE)])
        };
        let actions_width = if model.wizard_done { 300. } else { 470. };
        p.text(
            pos2(area.min.x, top + 22.),
            Align2::LEFT_TOP,
            fit_end(
                ui,
                &folder,
                font(13., "regular"),
                (area.width() - actions_width - 12.).max(40.),
            ),
            font(13., "regular"),
            TEXT_MUTED,
        );
        let label = if model.verifying {
            "Checking…"
        } else if model.has_report {
            "Verify again"
        } else {
            "Verify"
        };
        if crate::providers::components::ComponentRegistry::action(
            ui,
            Rect::from_min_size(pos2(area.max.x - 150., top), vec2(150., CONTROL)),
            "vf-run",
            label,
            Kind::Primary,
            model.can_verify,
            Some(Icon::Refresh),
        ) {
            self.dispatch(crate::providers::commands::Command::VerifyFiles);
        }
        if button(
            ui,
            Rect::from_min_size(pos2(area.max.x - 300., top), vec2(140., CONTROL)),
            "vf-pick",
            "Change folder",
            Kind::Secondary,
            model.can_pick,
            Some(Icon::Folder),
        ) {
            self.dispatch(crate::providers::commands::Command::PickGameFolder);
        }
        if !model.wizard_done
            && button(
                ui,
                Rect::from_min_size(pos2(area.max.x - 470., top), vec2(160., CONTROL)),
                "vf-wizard",
                "Back to setup",
                Kind::Primary,
                true,
                Some(Icon::Chevron),
            )
        {
            self.dispatch(crate::providers::commands::Command::Navigate(Page::Welcome));
        }
        top+52.
    }
    pub(crate) fn files_report(&mut self,ui:&mut Ui,area:Rect)->f32{
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let p=ui.painter().clone();
        let body=area;
        let Some(rep) = self.verify.clone() else {
            let msg = if self.verify_busy {
                "Reading the folder (sizes and links only)…"
            } else {
                "Checks every top-level archive, pack\\ against the dump's manifest, links and empty files. Read-only."
            };
            p.galley(
                pos2(area.min.x, body.min.y + 10.),
                p.layout(msg.into(), font(13., "regular"), TEXT_FAINT, area.width()),
                TEXT_FAINT,
            );
            return area.bottom();
        };
        self.scrolled(ui, body, "vf-scroll", |_me, ui, w| {
            let p = ui.painter().clone();
            if rep.pack_problem {
                let r = Self::take(ui, w, 64.);
                card(&p, r, DANGER);
                icon(
                    &p,
                    Icon::Warning,
                    pos2(r.min.x + 24., r.center().y),
                    20.,
                    DANGER,
                );
                p.text(
                    pos2(r.min.x + 48., r.center().y - 10.),
                    Align2::LEFT_CENTER,
                    fit(
                        ui,
                        "pack\\ is missing or split: the game will crash at boot",
                        font(15., "semibold"),
                        w - 60.,
                    ),
                    font(15., "semibold"),
                    TEXT,
                );
                p.text(
                    pos2(r.min.x + 48., r.center().y + 11.),
                    Align2::LEFT_CENTER,
                    fit(
                        ui,
                        "Put the whole pack\\ folder in the game folder (details below).",
                        font(12.5, "regular"),
                        w - 60.,
                    ),
                    font(12.5, "regular"),
                    TEXT_MUTED,
                );
            }
            let (word, color) = match rep.worst() {
                Level::Ok => ("All checks passed", SUCCESS),
                Level::Warn => ("Passed with warnings", WARNING),
                Level::Bad => ("Problems found", DANGER),
            };
            let r = Self::take(ui, w, 22.);
            dot(&p, pos2(r.min.x + 5., r.center().y), color);
            p.text(
                pos2(r.min.x + 16., r.center().y),
                Align2::LEFT_CENTER,
                fit(
                    ui,
                    &format!(
                        "{word}  ·  {} files, {}  ·  nothing was changed",
                        rep.files,
                        crate::game::human(rep.bytes)
                    ),
                    font(13., "semibold"),
                    w - 24.,
                ),
                font(13., "semibold"),
                TEXT,
            );
            for (i, f) in rep.findings.iter().enumerate() {
                let r = Self::take(ui, w, 58.);
                card(
                    &p,
                    r,
                    if f.level == Level::Bad {
                        fade(DANGER, 0.7)
                    } else {
                        paint_tokens.color(LINE)
                    },
                );
                icon_tile(
                    &p,
                    r.min.x,
                    r.center().y,
                    if f.level == Level::Ok {
                        Icon::Check
                    } else {
                        Icon::Warning
                    },
                    level_color(f.level),
                );
                p.text(
                    pos2(r.min.x + 68., r.center().y - 9.),
                    Align2::LEFT_CENTER,
                    fit(ui, &f.title, font(15., "semibold"), w - 214.),
                    font(15., "semibold"),
                    TEXT,
                );
                p.text(
                    pos2(r.min.x + 68., r.center().y + 10.),
                    Align2::LEFT_CENTER,
                    fit(ui, &f.detail, font(12., "regular"), w - 214.),
                    font(12., "regular"),
                    TEXT_MUTED,
                );
                if let Some(path) = &f.path {
                    if button(
                        ui,
                        Rect::from_min_size(
                            pos2(r.max.x - 124., r.center().y - 14.),
                            vec2(110., 28.),
                        ),
                        ("vf-show", i),
                        "Show me",
                        Kind::Secondary,
                        true,
                        Some(Icon::Folder),
                    ) {
                        if path.is_dir() {
                            crate::saves::open_folder(path)
                        } else {
                            crate::saves::reveal(path)
                        }
                    }
                }
                if f.detail.len() > 90 {
                    ui.interact(r, ui.id().with(("vf-tip", i)), Sense::hover())
                        .on_hover_text(&f.detail);
                }
            }
            if let Some(n) = &rep.manifest_note {
                let open = manifest_open(ui);
                let r = Self::take(ui, w, 30.);
                icon(
                    &p,
                    Icon::Info,
                    pos2(r.min.x + 22., r.center().y),
                    14.,
                    TEXT_FAINT,
                );
                p.text(
                    pos2(r.min.x + 44., r.center().y),
                    Align2::LEFT_CENTER,
                    fit(ui, &n.summary, font(12.5, "regular"), w - 150.),
                    font(12.5, "regular"),
                    TEXT_MUTED,
                );
                if link(
                    ui,
                    pos2(r.max.x - 14., r.center().y - 8.),
                    Align2::RIGHT_TOP,
                    "vf-mani",
                    if open { "hide details" } else { "details" },
                ) {
                    ui.data_mut(|d| d.insert_temp(egui::Id::new("vf-mani-open"), !open));
                }
                if open {
                    for d in &n.details {
                        let g = p.layout(d.clone(), font(12., "regular"), TEXT_FAINT, w - 60.);
                        let r = Self::take(ui, w, g.size().y + 6.);
                        p.galley(pos2(r.min.x + 44., r.min.y), g, TEXT_FAINT);
                    }
                }
            }
        });
        area.bottom()
    }
}

/// Whether the Verify page's manifest details are expanded (kept for the session).
fn manifest_open(ui: &Ui) -> bool {
    ui.data(|d| d.get_temp(egui::Id::new("vf-mani-open")).unwrap_or(false))
}
