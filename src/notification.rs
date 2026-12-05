//! Shared draggable, modal notification chrome for the SunWard launcher.
use crate::theme;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Id, Rect, Sense, Stroke};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Pending,
    Confirm,
    Dismiss,
}

pub fn reset(ctx: &egui::Context, id: Id) {
    ctx.data_mut(|data| {
        data.remove::<egui::Pos2>(id.with("center"));
        data.remove::<bool>(id.with("shown"));
        data.remove::<bool>(id.with("copied"));
        data.remove::<String>(id.with("action_error"));
    });
}

pub fn crash(ctx: &egui::Context, id: Id, message: &str, crash: &crate::crash_log::CrashLog) -> Decision {
    use crate::i18n::catalog::tr;
    let screen = ctx.screen_rect();
    let width = (screen.width() - 64.).clamp(180., 780.);
    let key = id.with("center");
    let center = ctx.data(|data| data.get_temp::<egui::Pos2>(key)).unwrap_or(screen.center());
    let area = egui::Area::new(id)
        .kind(egui::UiKind::Modal)
        .order(egui::Order::Foreground)
        .sense(Sense::hover())
        .pivot(Align2::CENTER_CENTER)
        .current_pos(center)
        .default_size(vec2(width + 36., (screen.height() - 40.).min(600.)))
        .movable(false)
        .constrain_to(screen.shrink(4.));
    let frame = egui::Frame::new()
        .fill(theme::BG_100)
        .stroke(Stroke::new(1_f32, theme::LINE_HOVER))
        .corner_radius(theme::RADIUS_LG)
        .inner_margin(18)
        .shadow(egui::epaint::Shadow {
            offset: [0, 10], blur: 26, spread: 2, color: Color32::from_black_alpha(155),
        });
    let response = egui::Modal::new(id)
        .area(area)
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(150))
        .show(ctx, |ui| {
            ui.set_width(width);
            let mut decision = Decision::Pending;

            // Only the title strip is draggable; close and action buttons own
            // separate hit rectangles and cannot accidentally move the dialog.
            let (header, _) = ui.allocate_exact_size(vec2(width, 58.), Sense::hover());
            let close = Rect::from_min_size(pos2(header.right() - 34., header.top()), vec2(34., 34.));
            let drag_rect = Rect::from_min_max(header.min, pos2(close.left() - 4., header.bottom()));
            let drag = ui.interact(drag_rect, id.with("drag"), Sense::drag());
            if drag.hovered() || drag.dragged() {
                ui.ctx().set_cursor_icon(if drag.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
            }
            let p = ui.painter();
            theme::icon(p, theme::Icon::Warning, header.left_top() + vec2(17., 22.), 24., theme::DANGER);
            p.text(header.left_top() + vec2(42., 3.), Align2::LEFT_TOP, crate::i18n::catalog::tr("SUNWARD / SYSTEM ALERT"), theme::font(11., "bold"), theme::ACCENT);
            p.text(header.left_top() + vec2(42., 19.), Align2::LEFT_TOP, tr("crash.log_title"), theme::font(24., "title"), theme::TEXT);
            let line = Rect::from_min_size(pos2(header.left(), header.bottom() - 3.), vec2(width, 3.));
            for i in 0..32 {
                let a = i as f32 / 32.;
                let b = (i + 1) as f32 / 32.;
                let segment = Rect::from_min_max(pos2(line.left() + width * a, line.top()), pos2(line.left() + width * b, line.bottom()));
                p.rect_filled(segment, 0, theme::mix(theme::ACCENT_FILL, theme::ACCENT_END, a));
            }
            if theme::icon_button(ui, close, id.with("close"), theme::Icon::Close, true, "Dismiss notification") {
                decision = Decision::Dismiss;
            }
            ui.add_space(8.);
            ui.add(egui::Label::new(egui::RichText::new(message).font(theme::font(14., "semibold")).color(theme::TEXT)).truncate()).on_hover_text(message);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tr("crash.exit_code")).color(theme::TEXT_MUTED));
                ui.label(egui::RichText::new(crash.exit_label()).monospace().color(theme::DANGER));
            });
            if let Some(error) = crash.launch_error.as_ref().or(crash.wait_error.as_ref()) {
                ui.add(egui::Label::new(egui::RichText::new(error).color(theme::DANGER)).truncate()).on_hover_text(error);
            }
            if let Some(path) = &crash.path {
                let text = path.display().to_string();
                ui.add(egui::Label::new(egui::RichText::new(&text).monospace().size(11.).color(theme::TEXT_MUTED)).truncate()).on_hover_text(text);
            } else {
                ui.label(egui::RichText::new(tr("crash.no_disk_log")).color(theme::TEXT_MUTED));
            }
            let warning = if !crash.output_complete { Some(tr("crash.incomplete")) }
                else if crash.write_error.is_some() { Some(tr("crash.write_failed")) }
                else if crash.truncated { Some(tr("crash.tail_only")) } else { None };
            if let Some(note) = warning {
                ui.add(egui::Label::new(egui::RichText::new(note).size(12.).color(theme::DANGER)).truncate())
                    .on_hover_text(crash.write_error.as_deref().unwrap_or(note));
            }
            ui.add_space(6.);
            egui::Frame::new().fill(theme::BG_200).corner_radius(theme::RADIUS_SM)
                .inner_margin(10).show(ui, |ui| {
                    // Leave enough space for chrome, status rows, buttons and dragging at 900x620.
                    let available = (screen.height() - 440.).clamp(96., 310.);
                    egui::ScrollArea::vertical().id_salt(id.with("log"))
                        .max_height(available).auto_shrink([false, false])
                        .stick_to_bottom(true).show(ui, |ui| {
                            let text = if crash.text.is_empty() { tr("crash.no_output") } else { &crash.text };
                            ui.add(egui::Label::new(egui::RichText::new(text)
                                .font(egui::FontId::monospace(12.)).color(theme::TEXT)).wrap().selectable(true));
                        });
                });
            ui.add_space(9.);
            let (row, _) = ui.allocate_exact_size(vec2(width, 42.), Sense::hover());
            let w = (width - 24.) / 4.;
            let button = |i: usize| Rect::from_min_size(row.min + vec2(i as f32 * (w + 8.), 0.), vec2(w, row.height()));
            let copied = ui.ctx().data(|d| d.get_temp::<bool>(id.with("copied")).unwrap_or(false));
            if theme::button(ui, button(0), id.with("copy"), if copied { "Copied" } else { "crash.copy_log" }, theme::Kind::Primary, true, None) {
                ui.ctx().copy_text(crash.copy_text(message));
                ui.ctx().data_mut(|d| d.insert_temp(id.with("copied"), true));
            }
            if theme::button(ui, button(1), id.with("open"), "crash.open_log", theme::Kind::Secondary, crash.path.is_some(), None) {
                if let Some(path) = &crash.path {
                    let result = if path.is_file() {
                        std::process::Command::new("notepad.exe").arg(path).spawn().map(|_| ())
                    } else { Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Log file not found")) };
                    if let Err(error) = result {
                        ui.ctx().data_mut(|d| d.insert_temp(id.with("action_error"), error.to_string()));
                    }
                }
            }
            if theme::button(ui, button(2), id.with("send"), "Send crash report", theme::Kind::Secondary, true, None) {
                decision = Decision::Confirm;
            }
            if theme::button(ui, button(3), id.with("dismiss"), "Close", theme::Kind::Secondary, true, None) {
                decision = Decision::Dismiss;
            }
            let action_error = ui.ctx().data(|d| d.get_temp::<String>(id.with("action_error")));
            let footer = action_error.as_deref().unwrap_or(tr("crash.local_notice"));
            ui.add(egui::Label::new(egui::RichText::new(footer).size(11.).color(theme::TEXT_MUTED)).truncate()).on_hover_text(footer);
            (decision, drag.drag_delta())
        });

    let (mut decision, delta) = response.inner;
    if delta != egui::Vec2::ZERO {
        // Use the actual, constrained window center, not an unconstrained
        // accumulated pointer position. This makes reversing at edges immediate.
        ctx.data_mut(|data| data.insert_temp(key, response.response.rect.center() + delta));
        ctx.request_repaint();
    }
    // A backdrop click must not silently discard a crash report.
    if decision == Decision::Pending && response.is_top_modal && !response.any_popup_open
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        decision = Decision::Dismiss;
    }
    if decision != Decision::Pending {
        reset(ctx, id);
    }
    decision
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &egui::Context, id: Id, events: Vec<egui::Event>) -> Decision {
        let mut result = Decision::Pending;
        let _ = ctx.run(egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(1000., 700.))),
            events,
            ..Default::default()
        }, |ctx| {
            let output = crate::play_output::Output::new(None, 10, 1000);
            output.push("Example stderr: access violation".into());
            let log = crate::crash_log::CrashLog::capture(Some(0xC0000005u32 as i32), None, None, None, true, None, Some(&output));
            result = crash(ctx, id, "Example crash", &log);
        });
        result
    }

    fn mouse(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos, button: egui::PointerButton::Primary, pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn title_drag_moves_modal_and_escape_dismisses() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let id = Id::new("test-notification-drag");
        for _ in 0..4 { assert_eq!(frame(&ctx, id, vec![]), Decision::Pending); }
        let before = ctx.memory(|m| m.area_rect(id).unwrap());
        let title = before.min + vec2(95., 38.);
        frame(&ctx, id, vec![egui::Event::PointerMoved(title)]);
        frame(&ctx, id, vec![mouse(title, true)]);
        let end = title + vec2(75., 40.);
        frame(&ctx, id, vec![egui::Event::PointerMoved(end)]);
        frame(&ctx, id, vec![mouse(end, false)]);
        let after = ctx.memory(|m| m.area_rect(id).unwrap());
        assert!(after.center().x > before.center().x + 30., "{before:?} -> {after:?}");
        assert!(after.center().y > before.center().y + 15., "{before:?} -> {after:?}");
        assert_eq!(frame(&ctx, id, vec![egui::Event::Key {
            key: egui::Key::Escape, physical_key: None, pressed: true,
            repeat: false, modifiers: egui::Modifiers::NONE,
        }]), Decision::Dismiss);
        assert!(ctx.data(|d| d.get_temp::<egui::Pos2>(id.with("center"))).is_none());
    }

    #[test]
    fn crash_log_fits_minimum_window_with_long_text() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let id = Id::new("minimum-crash-log");
        let screen = Rect::from_min_size(pos2(0., 0.), vec2(900., 620.));
        let output = crate::play_output::Output::new(None, 2, 20);
        for n in 0..650 { output.push(format!("stderr {n}: {}", "a long line ".repeat(100))); }
        let log = crate::crash_log::CrashLog::capture(None, Some("launch error".repeat(50)), None,
            Some(std::path::PathBuf::from("a long path".repeat(40))), false, Some("disk full".into()), Some(&output));
        for _ in 0..4 {
            let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ctx| {
                assert_eq!(crash(ctx, id, "Example crash", &log), Decision::Pending);
            });
        }
        let bounds = ctx.memory(|m| m.area_rect(id).unwrap());
        assert!(screen.contains_rect(bounds), "{bounds:?} outside {screen:?}");
    }

    #[test]
    fn backdrop_click_never_confirms_or_dismisses_report() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let id = Id::new("test-notification-backdrop");
        for _ in 0..4 { frame(&ctx, id, vec![]); }
        let outside = pos2(10., 10.);
        frame(&ctx, id, vec![egui::Event::PointerMoved(outside)]);
        assert_eq!(frame(&ctx, id, vec![mouse(outside, true)]), Decision::Pending);
        assert_eq!(frame(&ctx, id, vec![mouse(outside, false)]), Decision::Pending);
    }
}
