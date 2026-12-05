use super::*;

impl Launcher {
    // ------------------------------------------------------------------ saves

    pub(crate) fn saves_page(&mut self, ui: &mut Ui, area: Rect) {
        let p = ui.painter().clone();
        let origin = area.top();
        caption(
            &p,
            pos2(area.min.x, origin + 2.),
            Align2::LEFT_TOP,
            "Profiles, slots and containers",
        );
        let profiles = cli::profiles();
        let who = if profiles.is_empty() {
            "No local profiles yet (the first run makes one).".to_string()
        } else {
            crate::i18n::catalog::message(
                "saves.profiles",
                &[(
                    "profiles",
                    &profiles
                        .iter()
                        .map(|(_, n)| n.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                )],
            )
        };
        p.text(
            pos2(area.min.x, origin + 22.),
            Align2::LEFT_TOP,
            fit(ui, &who, font(13., "regular"), area.width() - 312.),
            font(13., "regular"),
            TEXT_MUTED,
        );
        if button(
            ui,
            Rect::from_min_size(pos2(area.max.x - 130., origin), vec2(130., CONTROL)),
            "sv-refresh",
            "Refresh",
            Kind::Secondary,
            !self.saves_busy,
            Some(Icon::Refresh),
        ) {
            self.refresh_saves();
        }
        if button(
            ui,
            Rect::from_min_size(pos2(area.max.x - 300., origin), vec2(160., CONTROL)),
            "sv-open",
            "Open saves folder",
            Kind::Secondary,
            true,
            Some(Icon::Folder),
        ) {
            crate::saves::open_folder(&cli::saves_dir());
        }
        let running = self.running == Some(RunKind::Play);
        let mut top = origin + 52.;
        if !self.saves_msg.is_empty() || running {
            let msg = if running {
                "The game is running: restore is off until it closes."
            } else {
                self.saves_msg.as_str()
            };
            p.text(
                pos2(area.min.x, top),
                Align2::LEFT_TOP,
                fit(ui, msg, font(12.5, "regular"), area.width()),
                font(12.5, "regular"),
                if self.saves_msg.starts_with("Failed") || running {
                    WARNING
                } else {
                    SUCCESS
                },
            );
            top += 24.;
        }
        let body = Rect::from_min_max(pos2(area.min.x, top), area.max);
        let (slots, err) = match &self.saves {
            None => {
                let t = if self.saves_busy {
                    "Reading the saves (scarlett saves list)…"
                } else {
                    "Press Refresh to list the saves."
                };
                p.text(
                    pos2(area.min.x, top + 6.),
                    Align2::LEFT_TOP,
                    t,
                    font(13., "regular"),
                    TEXT_FAINT,
                );
                return;
            }
            Some(Ok(s)) => (s.clone(), None),
            Some(Err(e)) => (Vec::new(), Some(e.clone())),
        };
        let backups = self.backups.clone();
        self.scrolled(ui, body, "sv-scroll", |me, ui, w| {
            let p = ui.painter().clone();
            if let Some(e) = err {
                let r = Self::take(ui, w, 58.);
                card(&p, r, fade(WARNING, 0.6));
                p.text(pos2(r.min.x + 18., r.center().y - 9.), Align2::LEFT_CENTER, crate::i18n::catalog::tr("Could not list the saves"), font(14., "semibold"), TEXT);
                p.text(pos2(r.min.x + 18., r.center().y + 10.), Align2::LEFT_CENTER, fit(ui, &e, font(12., "regular"), w - 40.), font(12., "regular"), TEXT_MUTED);
                return;
            }
            if slots.is_empty() {
                let r = Self::take(ui, w, 22.);
                p.text(r.left_center(), Align2::LEFT_CENTER, crate::i18n::catalog::tr("No saves yet. They appear after the game saves once."), font(13., "regular"), TEXT_FAINT);
            }
            for (si, s) in slots.iter().enumerate() {
                let containers: usize = s.users.iter().map(|u| u.containers.len()).sum();
                let r = Self::take(ui, w, 58.);
                card(&p, r, LINE);
                icon_tile(&p, r.min.x, r.center().y, Icon::History, ACCENT);
                p.text(pos2(r.min.x + 68., r.center().y - 9.), Align2::LEFT_CENTER, fit(ui, &crate::i18n::catalog::message("saves.slot", &[("slot", &s.name)]), font(15., "semibold"), w - 360.), font(15., "semibold"), TEXT);
                let users: Vec<String> = s.users.iter().map(|u| if u.who.is_empty() { u.id.clone() } else { u.who.clone() }).collect();
                p.text(pos2(r.min.x + 68., r.center().y + 10.), Align2::LEFT_CENTER, fit(ui, &format!("title {}  ·  {} user(s): {}  ·  {containers} container(s)", s.title, s.users.len(), users.join(", ")), font(12., "regular"), w - 340.), font(12., "regular"), TEXT_MUTED);
                if button(ui, Rect::from_min_size(pos2(r.max.x - 284., r.center().y - 14.), vec2(130., 28.)), ("sv-backup", si), "Back up now", Kind::Primary, !me.saves_busy, Some(Icon::Download)) {
                    me.saves_command(vec!["copy".into(), s.name.clone(), format!("{}-backup-{}", s.name, crate::saves::now_stamp())]);
                }
                if button(ui, Rect::from_min_size(pos2(r.max.x - 144., r.center().y - 14.), vec2(130., 28.)), ("sv-list", si), "Backups…", Kind::Secondary, true, Some(Icon::Refresh)) {
                    me.list_backups(&s.name);
                }
                for u in &s.users {
                    for c in &u.containers {
                        let r = Self::take(ui, w, 26.);
                        p.text(pos2(r.min.x + 44., r.center().y), Align2::LEFT_CENTER, fit(ui, &c.name, font(12.5, "semibold"), 200.), font(12.5, "semibold"), TEXT);
                        p.text(pos2(r.min.x + 260., r.center().y), Align2::LEFT_CENTER, fit(ui, &format!("{}  ·  {} backup(s)  ·  user {}", c.state, c.backups, if u.who.is_empty() { &u.id } else { &u.who }), font(12., "regular"), w - 270.), font(12., "regular"), TEXT_MUTED);
                    }
                }
                if let Some((slot, list)) = &backups {
                    if *slot == s.name {
                        match list {
                            Err(e) => {
                                let r = Self::take(ui, w, 22.);
                                p.text(pos2(r.min.x + 44., r.center().y), Align2::LEFT_CENTER, fit(ui, e, font(12., "regular"), w - 60.), font(12., "regular"), WARNING);
                            }
                            Ok(list) if list.is_empty() => {
                                let r = Self::take(ui, w, 22.);
                                p.text(pos2(r.min.x + 44., r.center().y), Align2::LEFT_CENTER, crate::i18n::catalog::tr("No backups of this slot yet (the runtime keeps the last ten per container)."), font(12., "regular"), TEXT_FAINT);
                            }
                            Ok(list) => {
                                for (bi, b) in list.iter().enumerate() {
                                    let r = Self::take(ui, w, 32.);
                                    p.rect_filled(r.shrink2(vec2(30., 0.)), RADIUS_SM, BG_200);
                                    p.text(pos2(r.min.x + 44., r.center().y), Align2::LEFT_CENTER, fit(ui, &format!("{}  {}  {} bytes  {}", b.container, b.version, b.bytes, b.age), font(12., "regular"), w - 184.), font(12., "regular"), TEXT);
                                    let enabled = !running && !me.saves_busy;
                                    if button_font(ui, Rect::from_min_size(pos2(r.max.x - 130., r.center().y - 12.), vec2(96., 24.)), ("sv-restore", si, bi), "Restore", Kind::Secondary, enabled, None, font(12., "semibold"), 0.) {
                                        me.saves_command(vec!["restore".into(), s.name.clone(), b.container.clone(), "--backup".into(), b.id.clone(), "--user".into(), b.user.clone()]);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });
    }
}
