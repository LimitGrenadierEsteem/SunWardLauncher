//! Logs and crash reports inside the fixed Tools content pane.
use super::*;

struct LogsLayout {
    filter: Rect,
    actions: [Rect; 3],
    log: Rect,
    crashes: Rect,
}

impl LogsLayout {
    fn new(area: Rect) -> Self {
        let y = area.top() + 26.;
        let gap = 8.;
        let widths = [84., 118., 78.];
        let field_width = (area.width() - widths.iter().sum::<f32>() - 3. * gap).max(100.);
        let filter = Rect::from_min_size(pos2(area.left(), y), vec2(field_width, CONTROL));
        let mut x = filter.right() + gap;
        let actions = widths.map(|w| {
            let r = Rect::from_min_size(pos2(x, y), vec2(w, CONTROL));
            x += w + gap;
            r
        });
        let top = filter.bottom() + 12.;
        let side = (area.width() * 0.37).clamp(222., 330.);
        let log = Rect::from_min_max(
            pos2(area.left(), top),
            pos2(area.right() - side - 12., area.bottom()),
        );
        let crashes = Rect::from_min_max(pos2(log.right() + 12., top), area.max);
        Self {
            filter,
            actions,
            log,
            crashes,
        }
    }
}

/// Keep native selection/wheel behavior, with an explicit clipping boundary
/// so long log/crash lines never paint across the Tools rail or other panes.
fn scroll_text(
    ui: &mut Ui,
    rect: Rect,
    id: impl std::hash::Hash,
    stick: bool,
    draw: impl FnOnce(&mut Ui),
) {
    if !rect.is_positive() {
        return;
    }
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(&id)
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.style_mut().visuals = crate::providers::theme_provider::visuals_for(child.ctx());
    egui::ScrollArea::vertical()
        .id_salt(id)
        .stick_to_bottom(stick)
        .max_height(rect.height())
        .max_width(rect.width())
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.set_width((rect.width() - SCROLL_GUTTER).max(1.));
            draw(ui);
        });
}

mod filter;
use filter::LogSelection;

impl Launcher {
    fn log_line(&self,live:bool,index:usize)->(&str,LogKind) {
        if live {
            let (line,kind)=&self.logs[index];
            (line.as_str(),*kind)
        } else {
            (self.last_log[index].as_str(),LogKind::Out)
        }
    }

    fn filtered_log_lines(&self,ctx:&egui::Context,live:bool)->LogSelection {
        let count=if live {self.logs.len()} else {self.last_log.len()};
        filter::selection(ctx,live,self.ui_state.native_revision(),count,&self.log_filter,
            |i|self.log_line(live,i).0)
    }
    pub(crate) fn logs_toolbar(&mut self,ui:&mut Ui,area:Rect)->f32 {
        let layout = LogsLayout::new(area);
        let p = ui.painter().clone();
        let lang = self.config.language;
        let live = !self.logs.is_empty();
        let line_count = if live {self.logs.len()} else {self.last_log.len()};
        let title = crate::i18n::catalog::message(
            if live { "logs.live" } else { "logs.last" },
            &[("count", &line_count.to_string())],
        );
        caption(&p, area.min + vec2(0., 4.), Align2::LEFT_TOP, &title);
        text_field(
            ui,
            layout.filter,
            "log-filter",
            &mut self.log_filter,
            lang.tr("Filter logs", "Фильтр журнала"),
            Some(Icon::Search),
            true,
        );

        let shown=self.filtered_log_lines(ui.ctx(),live);
        let count = format!("{} / {}", shown.len(), line_count);
        p.text(
            pos2(area.right(), area.top() + 4.),
            Align2::RIGHT_TOP,
            count,
            font(12., "semibold"),
            TEXT_FAINT,
        );
        if button(
            ui,
            layout.actions[0],
            "log-copy",
            lang.tr("Copy", "Копия"),
            Kind::Secondary,
            !shown.is_empty(),
            None,
        ) {
            let mut text=String::new();
            for i in 0..shown.len() {
                if i!=0 { text.push('\n'); }
                text.push_str(self.log_line(live,shown.index(i)).0);
            }
            ui.ctx().copy_text(text);
        }
        let folder=button(
            ui,
            layout.actions[1],
            "log-folder",
            lang.tr("Logs folder", "Папка логов"),
            Kind::Secondary,
            true,
            Some(Icon::Folder),
        );
        let clear = button(
            ui,
            layout.actions[2],
            "log-clear",
            lang.tr("Clear", "Очистить"),
            Kind::Secondary,
            live,
            None,
        );
        if folder{self.dispatch(crate::providers::commands::Command::OpenLogsFolder);}
        if clear{self.dispatch(crate::providers::commands::Command::ClearLogs);}
        area.top()+80.
    }
    pub(crate) fn logs_text(&mut self,ui:&mut Ui,area:Rect)->f32{
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let p=ui.painter().clone();
        let live=!self.logs.is_empty();
        let line_count=if live {self.logs.len()} else {self.last_log.len()};
        let shown=self.filtered_log_lines(ui.ctx(),live);
        card(&p, area, paint_tokens.color(LINE));
        let rect=area.shrink2(vec2(10.,8.));
        if !rect.is_positive() { return area.bottom(); }
        let mut child=ui.new_child(egui::UiBuilder::new()
            .id_salt(("log-scroll",live))
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        child.style_mut().visuals=crate::providers::theme_provider::visuals_for(child.ctx());
        child.set_width((rect.width()-SCROLL_GUTTER).max(1.));
        if shown.is_empty() {
            let t=if line_count==0 { "Nothing yet. Press Play or build the shaders." }
                else { "No line matches the filter." };
            child.label(egui::RichText::new(crate::i18n::catalog::tr(t))
                .font(font(13.,"regular")).color(TEXT_FAINT));
        } else {
            // Fixed-height rows let egui skip all off-screen text layout.
            // Full original lines remain available through hover and Copy.
            let start=shown.len().saturating_sub(1500);
            let log_font=egui::FontId::monospace(11.5);
            let row_height=child.fonts(|f| f.row_height(&log_font));
            egui::ScrollArea::vertical()
                .id_salt(("log-virtual",live)).stick_to_bottom(true)
                .max_height(rect.height()).max_width(rect.width()).auto_shrink([false,false])
                .show_rows(&mut child,row_height,shown.len()-start,|ui,range|{
                    ui.set_width((rect.width()-SCROLL_GUTTER).max(1.));
                    for i in range {
                        let (t,k)=self.log_line(live,shown.index(start+i));
                        let color=match k {
                            LogKind::Info=>paint_tokens.color(ACCENT),
                            LogKind::Warning=>WARNING,
                            LogKind::Out if t.contains(" ERROR")||t.contains("panicked")=>mix(DANGER,TEXT,0.2),
                            LogKind::Out if t.contains(" WARN")=>mix(WARNING,TEXT_MUTED,0.5),
                            LogKind::Out=>TEXT_MUTED,
                            LogKind::Error=>mix(DANGER,TEXT,0.2),
                        };
                        // Logs may contain embedded newlines; display one row.
                        let first=t.lines().next().unwrap_or("");
                        ui.add_sized(vec2(ui.available_width(),row_height),
                            egui::Label::new(egui::RichText::new(first).font(log_font.clone()).color(color)).truncate())
                            .on_hover_text(t);
                    }
                });
        }
        area.bottom()
    }

    pub(crate) fn draw_crash_tools(&mut self, ui: &mut Ui, right: Rect) {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let p = ui.painter().clone();
        let lang = self.config.language;
        let title_y = right.top() + 3.;
        caption(
            &p,
            pos2(right.left(), title_y + 5.),
            Align2::LEFT_TOP,
            lang.tr("Crashes", "Сбои"),
        );
        if button(
            ui,
            Rect::from_min_size(pos2(right.right() - 92., title_y), vec2(92., 28.)),
            "cr-refresh",
            if self.crashes_busy {
                lang.tr("Listing…", "Загрузка…")
            } else {
                lang.tr("Refresh", "Обновить")
            },
            Kind::Secondary,
            !self.crashes_busy,
            Some(Icon::Refresh),
        ) {
            self.dispatch(crate::providers::commands::Command::RefreshCrashes);
        }
        let mut y = right.top() + 38.;
        if self.diagnostics.crash_log.is_some() || self.diagnostics.crash_report.is_some() {
            let r = Rect::from_min_size(pos2(right.left(), y), vec2(right.width(), 42.));
            card(&p, r, DANGER);
            let label = crate::i18n::catalog::tr("The last run crashed");
            p.text(
                pos2(r.left() + 10., r.center().y),
                Align2::LEFT_CENTER,
                fit(ui, label, font(12.5, "semibold"), r.width() - 84.),
                font(12.5, "semibold"),
                TEXT,
            );
            if button(
                ui,
                Rect::from_min_size(pos2(r.right() - 70., r.center().y - 14.), vec2(62., 28.)),
                "cr-open",
                if self.diagnostics.crash_log.is_some() { "crash.log_short" } else { "Open" },
                Kind::Secondary,
                true,
                None,
            ) {
                if self.diagnostics.crash_log.is_some() {
                    self.diagnostics.crash_prompt = true;
                } else if let Some(report) = &self.diagnostics.crash_report {
                    crate::saves::reveal(report);
                }
            }
            y += 50.;
        }
        let list = Rect::from_min_max(
            pos2(right.left(), y),
            pos2(right.right(), (right.bottom() - 134.).max(y + 26.)),
        );
        card(&p, list, paint_tokens.color(LINE));
        let items: Vec<String> = match &self.crashes {
            None if self.crashes_busy => {
                vec![lang.tr("Listing crashes…", "Чтение списка сбоев…").into()]
            }
            None => vec![lang
                .tr(
                    "Press Refresh to list crashes.",
                    "Нажмите «Обновить» для проверки сбоев.",
                )
                .into()],
            Some(Err(e)) => vec![e.clone()],
            Some(Ok(v)) if v.is_empty() => vec![lang
                .tr("No crashes recorded.", "Сбоев не зарегистрировано.")
                .into()],
            Some(Ok(v)) => v.clone(),
        };
        scroll_text(ui, list.shrink2(vec2(8., 6.)), "cr-scroll", false, |ui| {
            for l in items.iter().rev() {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(l)
                            .font(egui::FontId::monospace(11.))
                            .color(TEXT_MUTED),
                    )
                    .wrap(),
                );
            }
        });
        let by = list.bottom() + 8.;
        let half = (right.width() - 8.) / 2.;
        let copied = self
            .diagnostics
            .report_copied
            .is_some_and(|t| t.elapsed().as_millis() < 1500);
        if button(
            ui,
            Rect::from_min_size(pos2(right.left(), by), vec2(half, CONTROL)),
            "cr-copy",
            if copied { "Copied" } else { "Copy report" },
            Kind::Primary,
            true,
            None,
        ) {
            let text = self.crash_report_text();
            ui.ctx().copy_text(text);
            self.diagnostics.report_copied = Some(Instant::now());
        }
        if button(
            ui,
            Rect::from_min_size(pos2(right.left() + half + 8., by), vec2(half, CONTROL)),
            "cr-folder",
            "Crash folder",
            Kind::Secondary,
            true,
            Some(Icon::Folder),
        ) {
            let d = cli::crash_dir();
            let d = if d.is_dir() {
                d
            } else {
                crate::saves::reports_dir()
            };
            crate::saves::open_folder(&d);
        }
        let r = Rect::from_min_max(pos2(right.left(), by + CONTROL + 8.), right.max);
        if !r.is_positive() {
            return;
        }
        card(&p, r, paint_tokens.color(LINE));
        p.text(
            r.min + vec2(10., 10.),
            Align2::LEFT_TOP,
            crate::i18n::catalog::tr("Last run"),
            font(13., "semibold"),
            TEXT,
        );
        let text = match self.diagnostics.perf.as_ref().and_then(|x| x.line()) {
            Some(l) => l,
            None if self.diagnostics.perf.is_some() => {
                "No frame times in the log. Turn on the performance readout (Settings, Features)."
                    .into()
            }
            None => "Play once for a readout: fps, worst frame and time to world.".into(),
        };
        let summary = Rect::from_min_max(r.min + vec2(10., 28.), r.max - vec2(8., 6.));
        scroll_text(ui, summary, "last-run-scroll", false, |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(crate::i18n::catalog::tr(&text))
                        .font(font(12., "regular"))
                        .color(TEXT_MUTED),
                )
                .wrap(),
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logs_toolbar_and_crash_pane_fit_compact_tools_width() {
        for w in [630., 649., 770., 900.] {
            let area = Rect::from_min_size(pos2(210., 106.), vec2(w, 380.));
            let l = LogsLayout::new(area);
            assert!(area.contains_rect(l.filter));
            let mut last = l.filter;
            for r in l.actions {
                assert!(area.contains_rect(r));
                assert!(last.right() < r.left());
                last = r;
            }
            assert!(l.log.top() > l.filter.bottom());
            assert!(l.log.right() < l.crashes.left());
            assert!(area.contains_rect(l.log) && area.contains_rect(l.crashes));
            assert!(l.log.width() >= 360. && l.crashes.width() >= 222.);
            // With a last-crash banner, there is still a usable crash list,
            // action row, and scrollable last-run panel at 900 x 620.
            assert!(l.crashes.height() - 38. - 50. - 134. >= 60.);
        }
    }
}
