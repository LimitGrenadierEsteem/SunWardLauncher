//! Settings: display.
use crate::theme::*;
use crate::Launcher;
use eframe::egui::{self, pos2, vec2, Align2, Rect, Ui};

impl Launcher {
    pub(super) fn settings_display(&mut self, ui: &mut Ui, c: Rect) {
        let p = ui.painter().clone();
        caption(&p, pos2(c.min.x, c.min.y), Align2::LEFT_TOP, "Display");
        let w = c.width().min(640.);
        let row_at = |i: usize| {
            Rect::from_min_size(pos2(c.min.x, c.min.y + 28. + i as f32 * 66.), vec2(w, 58.))
        };
        let rows = [
            ("Window mode", "Alt+Enter toggles windowed and borderless."),
            (
                "Resolution",
                "Output size. The game renders at its own resolution.",
            ),
            ("Frame rate limit", "Unlimited adds no frame cap."),
            ("VSync", "Waits for the display refresh. Off may tear."),
            ("Monitor", "Which display the game opens on."),
        ];
        for (i, (title, sub)) in rows.iter().enumerate() {
            let row = row_at(i);
            let controls = match i {
                0 => 300.,
                2 => 324.,
                3 => 70.,
                _ => 220.,
            };
            setting_row(
                ui,
                row,
                ("display", i),
                title,
                sub,
                controls,
                crate::settings_search::feature_help(title),
            );
        }
        let mut changed = self.display_mode(ui, row_at(0));
        changed |= self.display_frame_limit(ui, row_at(2));

        // vsync
        let r = row_at(3);
        let mut on = self.config.display.vsync;
        if switch(
            ui,
            Rect::from_center_size(pos2(r.max.x - 44., r.center().y), vec2(40., 24.)),
            "dvsync",
            &mut on,
        ) {
            self.config.display.vsync = on;
            changed = true;
        }

        changed |= self.display_selectors(ui, row_at(1), row_at(4));
        if changed {
            self.save();
        }
        let applied = if self.world_selected() {
            "FPS: live with a compatible runtime. Other settings: next Play."
        } else {
            "Applied the next time you press Play."
        };
        p.text(
            pos2(c.min.x, row_at(4).max.y + 16.),
            Align2::LEFT_TOP,
            fit(
                ui,
                crate::i18n::catalog::tr(applied),
                font(12.5, "regular"),
                w,
            ),
            font(12.5, "regular"),
            TEXT_MUTED,
        );
        self.page_bottom = row_at(4).max.y + 42.;
    }

    fn display_mode(&mut self, ui: &mut Ui, row: Rect) -> bool {
        let selected = crate::display::MODES
            .iter()
            .position(|mode| *mode == self.config.display.mode)
            .unwrap_or(usize::MAX);
        if let Some(index) = Self::segments(
            ui,
            row,
            "dmode",
            &crate::display::MODE_LABELS,
            selected,
            &[true; 3],
        ) {
            self.config.display.mode = crate::display::MODES[index].to_string();
            return true;
        }
        false
    }

    fn display_frame_limit(&mut self, ui: &mut Ui, row: Rect) -> bool {
        let mut changed = false;
        let ctl_y = |r: Rect| r.center().y - CONTROL / 2.;
        let previous_cap = self.config.display.fps_cap;
        let r = row;
        let caps: &[(u32, &str, f32)] = if self.world_selected() {
            &[
                (30, "30", 36.),
                (60, "60", 36.),
                (120, "120", 40.),
                (144, "144", 40.),
                (0, "Unlimited", 80.),
            ]
        } else {
            &[(30, "30", 60.), (60, "60", 60.), (0, "Unlimited", 104.)]
        };
        let total: f32 = caps.iter().map(|c| c.2).sum::<f32>() + 6. * (caps.len() - 1) as f32;
        let custom = self.world_selected();
        let mut x = r.max.x - 18. - total - if custom { 68. } else { 0. };
        for &(cap, label, bw) in caps {
            let sel = self.config.display.fps_cap == cap;
            let kind = if sel { Kind::Primary } else { Kind::Secondary };
            if button(
                ui,
                Rect::from_min_size(pos2(x, ctl_y(r)), vec2(bw, CONTROL)),
                ("dfps", cap),
                label,
                kind,
                true,
                None,
            ) && !sel
            {
                self.config.display.fps_cap = cap;
                changed = true;
            }
            x += bw + 6.;
        }

        if custom {
            let field = Rect::from_min_size(pos2(r.max.x - 80., ctl_y(r)), vec2(62., CONTROL));
            let edit = ui.put(
                field,
                egui::DragValue::new(&mut self.config.display.fps_cap)
                    .range(0..=1000)
                    .speed(1)
                    .suffix(" fps"),
            );
            if edit
                .on_hover_text(crate::i18n::catalog::tr(
                    "Click to enter 0–1000 FPS; zero = Unlimited",
                ))
                .changed()
            {
                changed = true;
            }
        }
        if self.config.display.fps_cap != previous_cap {
            self.publish_fps_cap();
        }

        changed
    }

    fn display_selectors(&mut self, ui: &mut Ui, resolution_row: Rect, monitor_row: Rect) -> bool {
        let mut changed = false;
        let ctl_y = |r: Rect| r.center().y - CONTROL / 2.;
        // resolution and monitor: dropdowns, drawn last so an open list is on top
        let mon = (self.config.display.monitor as usize).min(self.monitors.len().saturating_sub(1));
        let mut res_items = vec!["Automatic".to_string()];
        let mut res_vals = vec![String::new()];
        for &(rw, rh) in self
            .monitors
            .get(mon)
            .map(|m| m.modes.as_slice())
            .unwrap_or(&[])
        {
            res_items.push(format!("{rw} x {rh}"));
            res_vals.push(format!("{rw}x{rh}"));
        }
        let configured_resolution = self.config.display.resolution.replace(' ', "");
        let res_sel = res_vals
            .iter()
            .position(|v| *v == configured_resolution)
            .unwrap_or(0);
        let mon_items: Vec<String> = if self.monitors.is_empty() {
            vec!["Primary".to_string()]
        } else {
            self.monitors
                .iter()
                .enumerate()
                .map(|(i, m)| m.label(i))
                .collect()
        };
        let fields = [(0u8, resolution_row), (1u8, monitor_row)];
        let mut popup = None;
        for (which, r) in fields {
            let field =
                Rect::from_min_size(pos2(r.max.x - 18. - 220., ctl_y(r)), vec2(220., CONTROL));
            let (items, sel) = if which == 0 {
                (&res_items, res_sel)
            } else {
                (&mon_items, mon.min(mon_items.len() - 1))
            };
            if self.dropdown_field(ui, field, which, &items[sel]) {
                self.dd = if self.dd == Some(which) {
                    None
                } else {
                    Some(which)
                };
                self.dd_scroll = sel.saturating_sub(3);
            }
            let open = self.dd == Some(which);
            let phase = crate::motion::boolean(
                ui.ctx(),
                egui::Id::new(("dropdown", which)).with("open"),
                open,
                0.18,
            );
            if open || (self.dd.is_none() && phase > 0.001) {
                popup = Some((which, field, sel, phase, open));
            }
        }
        if let Some((which, field, sel, phase, open)) = popup {
            let items = if which == 0 { &res_items } else { &mon_items };
            if let Some(i) = self.dropdown_list(ui, field, items, sel, phase, open) {
                if which == 0 {
                    self.config.display.resolution = res_vals[i].clone();
                } else {
                    self.config.display.monitor = i as u32;
                    self.config.display.resolution.clear();
                }
                self.dd = None;
                changed = true;
            }
        }
        changed
    }
}
