use super::*;

/// Shared hit target and activation rules for buttons and switches.
fn action_response(ui: &Ui, rect: Rect, id: egui::Id, enabled: bool) -> (egui::Response, bool) {
    let response = ui.interact(rect, id, if enabled { Sense::click() } else { Sense::hover() });
    let clicked = crate::pad_nav::clicked(ui, &response, enabled);
    (response, clicked)
}

// ---------------------------------------------------------------- buttons

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The peach-to-pink primary action on a screen.
    Primary,
    /// Every other action.
    Secondary,
    /// Back, Cancel, tertiary links.
    Ghost,
}
pub fn button(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, text: &str, kind: Kind, enabled: bool, lead: Option<Icon>) -> bool {
    button_font(ui, rect, id, text, kind, enabled, lead, font(14., "semibold"), 0.)
}
#[allow(clippy::too_many_arguments)]
pub fn button_font(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, text: &str, kind: Kind, enabled: bool, lead: Option<Icon>, f: FontId, tracking: f32) -> bool {
    button_font_inner(ui,rect,id,text,kind,enabled,lead,f,tracking,None)
}
pub(crate) fn choice_button(ui:&mut Ui,rect:Rect,id:impl std::hash::Hash,text:&str,selected:bool,enabled:bool,f:FontId)->bool{
    button_font_inner(ui,rect,id,text,if selected{Kind::Primary}else{Kind::Secondary},enabled,None,f,0.,Some(selected))
}
#[allow(clippy::too_many_arguments)]
fn button_font_inner(ui:&mut Ui,rect:Rect,id:impl std::hash::Hash,text:&str,kind:Kind,enabled:bool,lead:Option<Icon>,f:FontId,tracking:f32,selected:Option<bool>)->bool{
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let text = crate::i18n::catalog::tr(text);
    let id = egui::Id::new(id);
    let enabled = enabled && ui.is_enabled();
    let (r, clicked) = action_response(ui, rect, id, enabled);
    r.widget_info(||if let Some(selected)=selected{egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel,enabled,selected,text)}
        else{egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text)});
    let feedback = Feedback::read(ui, &r, enabled, clicked);
    if !ui.is_rect_visible(rect) { return clicked; }
    let p = ui.painter().clone();
    let draw = feedback.rect(rect);
    let radius = tokens.radius as f32;
    let color=if let Some(selected)=selected{feedback.choice(ui,draw,radius,id,selected)}
        else{feedback.action(ui,draw,radius,kind,false)};
    let available = (draw.width() - if lead.is_some() { 30. } else { 8. }).max(8.);
    let full_label = text;
    let text_space = (available - tracking.max(0.) * full_label.chars().count() as f32).max(8.);
    let f = fit_font(ui, full_label, f, text_space, 9.);
    let text = fit(ui, full_label, f.clone(), text_space);
    // Measure and paint the same galley, including actual letter spacing.
    let mut job = egui::text::LayoutJob::default();
    job.append(&text, 0., egui::TextFormat { font_id: f, color, extra_letter_spacing: tracking, ..Default::default() });
    let label = p.layout_job(job);
    let tw = label.size().x;
    let total = tw + if lead.is_some() { 22. } else { 0. };
    let x0 = draw.center().x - total / 2.;
    if let Some(i) = lead {
        adaptive::dynamic_icon(&p,id.with("lead"),i,pos2(x0+8.,draw.center().y),16.,color);
    }
    let at = pos2(x0 + if lead.is_some() { 22. } else { 0. }, draw.center().y);
    let label_rect = Align2::LEFT_CENTER.anchor_size(at, label.size());
    p.with_clip_rect(draw).galley(label_rect.min, label, color);
    if enabled { hand(ui, &r); }
    if text != full_label { r.on_hover_text(full_label); }
    clicked
}
/// A text link in the warm coral accent.
pub fn link(ui: &mut Ui, at: Pos2, align: Align2, id: impl std::hash::Hash, text: &str) -> bool {
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let text = crate::i18n::catalog::tr(text);
    let f = font(12.5, "semibold");
    let size = vec2(text_width(ui, text, f.clone()), 18.);
    let rect = align.anchor_size(at, size);
    let r = ui.interact(rect, egui::Id::new(id), Sense::click());
    let p = ui.painter();
    p.text(rect.left_center(), Align2::LEFT_CENTER, text, f, if r.hovered() { mix(tokens.color(ACCENT), TEXT, 0.3) } else { tokens.color(ACCENT) });
    if r.hovered() {
        p.line_segment([rect.left_bottom() - vec2(0., 2.), rect.right_bottom() - vec2(0., 2.)], Stroke::new(1.0_f32, tokens.color(ACCENT)));
    }
    hand(ui, &r);
    if crate::pad_nav::focused(ui.ctx(), r.id) { focus_ring(p, rect, RADIUS_SM as f32); }
    crate::pad_nav::clicked(ui, &r, true)
}
/// A small square icon button (window controls, row actions).
pub fn icon_button(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, i: Icon, danger: bool, tip: &str) -> bool {
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let tip = crate::i18n::catalog::tr(tip);
    let id = egui::Id::new(id);
    let r = ui.interact(rect, id, Sense::click());
    let clicked = r.clicked() && ui.is_enabled();
    let f = Feedback::read(ui, &r, true, clicked);
    let p = ui.painter();
    let draw = f.rect(rect);
    let accent = if danger { DANGER } else { tokens.color(ACCENT) };
    if f.hover > 0. || f.press > 0. {
        p.rect_filled(draw, 8, fade(accent, f.hover * 0.14 + f.press * 0.13));
    }
    adaptive::dynamic_icon(p,id.with("icon"),i,draw.center(),16.,mix(TEXT_MUTED,if danger{DANGER}else{TEXT},f.hover.max(f.press)));
    f.finish(p, draw, 8., accent);
    hand(ui, &r);
    if !tip.is_empty() {
        r.on_hover_text(crate::i18n::catalog::tr(tip));
    }
    clicked
}

// ---------------------------------------------------------------- inputs

/// Vice City inset field; preserves the floating label and TextEdit response.
pub fn text_field(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, value: &mut String, label: &str, lead: Option<Icon>, enabled: bool) -> egui::Response {
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let label = crate::i18n::catalog::tr(label);
    let id = egui::Id::new(id);
    let edit_id = id.with("edit");
    let focused = ui.memory(|m| m.has_focus(edit_id));
    let f = anim(ui, id.with("f"), focused).max(if focused { 0.65 } else { 0. });
    let h = anim(ui, id.with("h"), ui.rect_contains_pointer(rect) && enabled);
    let up = crate::motion::phase(ui.ctx(),id.with("up"),focused||!value.is_empty(),crate::providers::design::MotionRole::FieldLabel);
    let p = ui.painter().clone();
    p.rect_filled(rect, tokens.radius, if enabled { mix(tokens.color(BG_100), tokens.color(BG_200), h * 0.5 + f * 0.25) } else { tokens.color(BG_100) });
    if f > 0. {
        p.rect_stroke(rect.expand(2.), tokens.radius + 2, Stroke::new(3.0_f32, fade(tokens.color(SUNSET_PEACH), 0.18 * f)), egui::StrokeKind::Middle);
    }
    let border = mix(mix(tokens.color(LINE), tokens.color(LINE_HOVER), h), tokens.color(FIELD_FOCUS), f);
    p.rect_stroke(rect, tokens.radius, Stroke::new(1.0 + f * 0.5, border), egui::StrokeKind::Inside);
    let mut left = rect.min.x + 14.;
    if let Some(i) = lead {
        icon(&p, i, pos2(left + 8., rect.center().y), 16., if focused { TEXT } else { TEXT_MUTED });
        left += 26.;
    }
    // Label: centred at rest, small and on top when focused or filled.
    let label_y = egui::lerp(rect.center().y..=rect.min.y + 12., up);
    let label_size = egui::lerp(14.0..=10.5, up);
    p.text(pos2(left, label_y), Align2::LEFT_CENTER, label, font(label_size, if up > 0.5 { "semibold" } else { "regular" }), if focused { mix(TEXT_MUTED, TEXT, 0.4) } else { TEXT_MUTED });
    let inner = Rect::from_min_max(pos2(left, rect.center().y - 3.), pos2(rect.max.x - 12., rect.bottom() - 3.));
    let r = ui.put(
        inner,
        egui::TextEdit::singleline(value)
            .id(edit_id)
            .frame(false)
            .interactive(enabled)
            .margin(egui::Margin::ZERO)
            .desired_width(inner.width())
            .font(font(14., "regular"))
            .text_color(if enabled { TEXT } else { TEXT_MUTED }),
    );
    if enabled && ui.rect_contains_pointer(rect) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }
    // Clicking anywhere on the well focuses the field, not just on the text line.
    if enabled && !focused && ui.interact(rect, id.with("well"), Sense::click()).clicked() {
        ui.memory_mut(|m| m.request_focus(edit_id));
    }
    r
}
/// Shared animated switch. Geometry stays constant during animation, so
/// pointer, keyboard and controller activation all use the same hit target.
pub fn switch(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, on: &mut bool) -> bool {
    switch_enabled(ui, rect, id, on, true)
}

pub fn switch_enabled(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, on: &mut bool, enabled: bool) -> bool {
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let enabled = enabled && ui.is_enabled();
    let id = egui::Id::new(id);
    let (r, clicked) = action_response(ui, rect, id, enabled);
    if clicked { *on = !*on; }
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, enabled, *on, crate::i18n::catalog::tr(if *on { "On" } else { "Off" })));
    if !ui.is_rect_visible(rect) { return clicked; }
    let phase = crate::motion::phase(ui.ctx(),id.with("state"),*on,crate::providers::design::MotionRole::Switch);
    let feedback = Feedback::read(ui, &r, enabled, clicked);
    let hover = feedback.hover;
    let t=phase;
    let p = ui.painter();
    let radius = rect.height() / 2.;
    let dim = |color| if enabled { color } else { mix(color, tokens.color(BG_100), 0.58) };
    let top = dim(mix(mix(tokens.color(SECONDARY_TOP), tokens.color(BG_300), hover * 0.5), mix(tokens.color(SUNSET_PEACH), tokens.color(SUNSET_CREAM), hover), t));
    let bottom = dim(mix(tokens.color(SECONDARY_END), mix(tokens.color(SUNSET_ROSE), tokens.color(ACCENT_END_HOVER), hover), t));
    diagonal_fill(p, rect, radius, |v| mix(top, bottom, v));
    p.rect_stroke(rect, radius, Stroke::new(1.0_f32, dim(mix(tokens.color(LINE), tokens.color(SUNSET_PEACH), t.max(hover * 0.7)))), egui::StrokeKind::Inside);
    let knob = egui::lerp(rect.min.x + radius..=rect.max.x - radius, t);
    let knob_radius = (radius - 4. - feedback.press * 1.2).max(1.);
    let center = pos2(knob, rect.center().y);
    p.circle_filled(center + vec2(0., 1.), knob_radius, Color32::from_black_alpha(65));
    p.circle_filled(center, knob_radius, dim(mix(TEXT_MUTED, PRIMARY_INK, t)));
    if t > 0.72 && knob_radius > 4. {
        let s = Stroke::new(1.4_f32, fade(tokens.color(SUNSET_CREAM), (t - 0.72) / 0.28));
        p.line_segment([center + vec2(-3.,0.),center + vec2(-0.7,2.4)],s);
        p.line_segment([center + vec2(-0.7,2.4),center + vec2(3.5,-2.8)],s);
    }
    feedback.finish(p, rect, radius, tokens.color(SUNSET_ROSE));
    if enabled { hand(ui, &r); }
    r.on_hover_text(crate::i18n::catalog::tr(if *on { "On" } else { "Off" }));
    clicked
}
#[cfg(test)]
mod switch_tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    #[test]
    fn switch_clicks_once_and_respects_disabled_state() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(pos2(20., 20.), vec2(40., 24.));
        let at = rect.center();
        let mut on = false;
        let mut frame = |time: f64, press: Option<bool>, enabled: bool| {
            let mut input = RawInput { time: Some(time), screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(320., 200.))), ..Default::default() };
            if let Some(pressed) = press {
                input.events.push(Event::PointerMoved(at));
                input.events.push(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            }
            let mut changed = false;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    changed = switch_enabled(ui, rect, "switch-test", &mut on, enabled);
                });
            });
            (on, changed)
        };
        assert_eq!(frame(0., None, true), (false, false));
        assert_eq!(frame(0.02, Some(true), true), (false, false));
        assert_eq!(frame(0.04, Some(false), true), (true, true));
        assert_eq!(frame(0.20, None, true), (true, false));
        frame(0.22, Some(true), false);
        assert_eq!(frame(0.24, Some(false), false), (true, false));
        // Egui hit testing uses the previous frame's widget sense.
        assert_eq!(frame(0.25, None, true), (true, false));
        frame(0.26, Some(true), true);
        assert_eq!(frame(0.28, Some(false), true), (false, true));
    }
}

/// Wide radio card: one choice among a few paths.
pub fn choice(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, title: &str, meta: &str, selected: bool) -> bool {
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let id = egui::Id::new(id);
    let r = ui.interact(rect, id, Sense::click());
    let clicked = crate::pad_nav::clicked(ui, &r, true);
    let f = Feedback::read(ui, &r, true, clicked);
    let h = f.hover;
    let s = anim(ui, id.with("s"), selected);
    let p = ui.painter().clone();
    let rect = f.rect(rect);
    vertical_fill(&p, rect, 9., |v| mix(mix(tokens.color(BG_200), tokens.color(SUNSET_PLUM), s.max(h * 0.22)), mix(tokens.color(BG_100), ACTIVE_END, s), v));
    p.rect_stroke(rect, 9, Stroke::new(1.0_f32, mix(mix(tokens.color(LINE), tokens.color(LINE_HOVER), h), tokens.color(SUNSET_PEACH), s.max(h * 0.6))), egui::StrokeKind::Inside);
    f.finish(&p, rect, 9., tokens.color(SUNSET_ROSE));
    let c = pos2(rect.min.x + 26., rect.min.y + 25.);
    p.circle_stroke(c, 8., Stroke::new(2.0_f32, mix(TEXT_MUTED, tokens.color(SUNSET_PEACH), s)));
    if s > 0. {
        p.circle_filled(c, 4. * s, tokens.color(SUNSET_PEACH));
    }
    p.text(pos2(rect.min.x + 46., rect.min.y + 25.), Align2::LEFT_CENTER, fit(ui, title, font(14., "semibold"), rect.width() - 60.), font(14., "semibold"), TEXT);
    p.text(pos2(rect.min.x + 46., rect.min.y + 45.), Align2::LEFT_CENTER, fit(ui, meta, font(12., "regular"), rect.width() - 60.), font(12., "regular"), TEXT_MUTED);
    hand(ui, &r);
    clicked
}

// ---------------------------------------------------------------- rows, nav, progress

pub struct Status<'a> {
    pub text: &'a str,
    /// A state colour (success/warning/danger) or None for plain muted text.
    pub color: Option<Color32>,
}
/// Plum section card: icon, heading, meta line, status and hover chevron.
/// The rounded icon tile every row uses (36 px, icon 17 px), centred 38 px in from `left`.
pub fn icon_tile(p: &egui::Painter, left: f32, cy: f32, i: Icon, color: Color32) {
    let tile = Rect::from_center_size(pos2(left + 38., cy), vec2(36., 36.));
    p.rect_filled(tile, RADIUS_MD, BG_200);
    icon(p, i, tile.center(), 17., color);
}

pub fn section_row(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, i: Icon, title: &str, meta: &str, status: Status, clickable: bool) -> bool {
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let title = crate::i18n::catalog::tr(title);
    let meta = crate::i18n::catalog::tr(meta);
    let status = Status { text: crate::i18n::catalog::tr(status.text), color: status.color };
    let id = egui::Id::new(id);
    let r = ui.interact(rect, id, if clickable { Sense::click() } else { Sense::hover() });
    let clicked = crate::pad_nav::clicked(ui, &r, clickable);
    let feedback = Feedback::read(ui, &r, clickable, clicked);
    let h = feedback.hover;
    let p = ui.painter().clone();
    let rect = feedback.rect(rect);
    vertical_fill(&p, rect, 10., |v| mix(mix(tokens.color(BG_200), tokens.color(BG_300), h * 0.6), tokens.color(BG_100), v));
    p.rect_stroke(rect, 10, Stroke::new(1.0_f32, mix(tokens.color(LINE), tokens.color(ACCENT), h * 0.7)), egui::StrokeKind::Inside);
    feedback.finish(&p, rect, 10., tokens.color(ACCENT));
    let tile = Rect::from_center_size(pos2(rect.min.x + 38., rect.center().y), vec2(36., 36.));
    p.rect_filled(tile, tokens.radius, mix(tokens.color(BG_200), tokens.color(BG_100), h));
    icon(&p, i, tile.center(), 17., mix(TEXT_MUTED, TEXT, h));
    // Status first, so the text column knows how much room it has.
    let sf = font(13., "semibold");
    let sw = text_width(ui, status.text, sf.clone());
    let right = rect.max.x - 20. - 14. * h - 4.;
    let color = status.color.unwrap_or(TEXT_MUTED);
    p.text(pos2(right, rect.center().y), Align2::RIGHT_CENTER, status.text, sf, color);
    if let Some(c) = status.color {
        p.circle_filled(pos2(right - sw - 10., rect.center().y), 3.5, c);
    }
    let text_w = (right - sw - 30.) - (rect.min.x + 68.);
    p.text(pos2(rect.min.x + 68., rect.center().y - 9.), Align2::LEFT_CENTER, fit(ui, title, font(15., "semibold"), text_w), font(15., "semibold"), TEXT);
    p.text(pos2(rect.min.x + 68., rect.center().y + 10.), Align2::LEFT_CENTER, fit_end(ui, meta, font(12., "regular"), text_w), font(12., "regular"), TEXT_MUTED);
    if h > 0. {
        icon(&p, Icon::Chevron, pos2(rect.max.x - 22. + 4. * (1. - h), rect.center().y), 15., fade(TEXT_MUTED, h));
    }
    if clickable { hand(ui, &r); }
    clicked
}
/// Compact legacy navigation tile; selected controls use the plum and coral palette.
pub fn nav_item(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, i: Icon, tip: &str, selected: bool, warn: bool) -> bool {
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let id = egui::Id::new(id);
    let r = ui.interact(rect, id, Sense::click());
    let h = anim(ui, id.with("h"), r.hovered());
    let s = anim(ui, id.with("s"), selected);
    let p = ui.painter().clone();
    if warn {
        p.rect_filled(rect, tokens.radius, mix(WARNING_TINT, fade(WARNING, 0.2), h));
        p.rect_stroke(rect, tokens.radius, Stroke::new(1.0_f32, fade(WARNING, 0.3)), egui::StrokeKind::Inside);
    } else {
        p.rect_filled(rect, tokens.radius, mix(fade(tokens.color(BG_300), h), ACTIVE_END, s));
    }
    if s > 0. {
        let bar = Rect::from_min_size(pos2(rect.min.x - 8., rect.center().y - 10. * s), vec2(3., 20. * s));
        p.rect_filled(bar, 2, tokens.color(ACCENT));
    }
    let color = if warn { WARNING } else { mix(fade(TEXT_MUTED, 0.75), TEXT, h.max(s)) };
    icon(&p, i, rect.center(), 18., color);
    hand(ui, &r);
    let clicked = r.clicked();
    r.on_hover_text(crate::i18n::catalog::tr(tip));
    clicked
}
/// Sunward's text navigation, suitable for the header without a side rail.
pub fn nav_label(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, text: &str, selected: bool) -> bool {
    nav_label_icon(ui, rect, id, text, selected, None)
}

/// One shared navigation widget for text and icon-labelled destinations.
pub fn nav_label_icon(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, text: &str, selected: bool, lead: Option<Icon>) -> bool {
    nav_label_icon_hint(ui, rect, id, text, selected, lead, None)
}

pub fn nav_label_icon_hint(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, text: &str, selected: bool, lead: Option<Icon>, hint: Option<&str>) -> bool {
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let text = crate::i18n::catalog::tr(text);
    let id = egui::Id::new(id);
    let response = ui.interact(rect, id, Sense::click());
    let clicked = crate::pad_nav::clicked(ui, &response, true);
    let feedback = Feedback::read(ui, &response, true, clicked);
    let hover = feedback.hover;
    let selected = crate::motion::phase(ui.ctx(),id.with("selected"),selected,crate::providers::design::MotionRole::Selection);
    let p = ui.painter();
    let rect = feedback.rect(rect);
    let color = mix(TEXT, tokens.color(ACCENT), selected.max(hover * 0.3));
    p.rect_filled(rect, 10, fade(tokens.color(ACCENT), hover * 0.12 + selected * 0.12 + feedback.press * 0.08));
    if selected > 0. {
        let line = Rect::from_center_size(pos2(rect.center().x, rect.max.y - 3.), vec2(rect.width() * 0.68, 2.));
        sunset_rule(p, line, selected);
    }
    feedback.finish(p, rect, 10., tokens.color(ACCENT));
    let mut f = font(15., "bold");
    let available = (rect.width() - if lead.is_some() { 34. } else { 12. }).max(12.);
    let measured = text_width(ui, text, f.clone());
    if measured > available { f.size = (f.size * available / measured).max(9.); }
    if let Some(i) = lead {
        let width = if measured > available { text_width(ui, text, f.clone()) } else { measured };
        let width = width + 30.;
        let x = rect.center().x - width / 2.;
        if i == Icon::Gear {
            gear(p, pos2(x + 11., rect.center().y), 22., color, (hover * 0.20 + selected * 0.40) * std::f32::consts::PI);
        } else {
            icon(p, i, pos2(x + 11., rect.center().y), 20., color);
        }
        p.text(pos2(x + 30., rect.center().y), Align2::LEFT_CENTER, text, f, color);
    } else {
        p.text(rect.center(), Align2::CENTER_CENTER, text, f, color);
    }
    hand(ui, &response);
    if let Some(hint) = hint { response.on_hover_text(hint); }
    clicked
}

/// A fixed-width, left-aligned category row for a section side rail.
/// The entire row is a keyboard/controller/pointer target.
pub fn section_nav_item(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, text: &str, lead: Icon, selected: bool) -> bool {
    section_nav_item_hint(ui, rect, id, text, lead, selected, None)
}

pub fn section_nav_item_hint(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, text: &str, lead: Icon, selected: bool, hint: Option<&str>) -> bool {
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let id = egui::Id::new(id);
    let response = ui.interact(rect, id, Sense::click());
    let clicked = crate::pad_nav::clicked(ui, &response, ui.is_enabled());
    let feedback = Feedback::read(ui, &response, ui.is_enabled(), clicked);
    let h = feedback.hover;
    let on = crate::motion::phase(ui.ctx(),id.with("selected"),selected,crate::providers::design::MotionRole::Selection);
    let p = ui.painter();
    let rect = feedback.rect(rect);
    let ink = feedback.menu(p, rect, tokens.radius as f32, selected, on);
    let icon_ink = if selected && feedback.enabled { ink } else { mix(TEXT_MUTED, tokens.color(SUNSET_PEACH), h * 0.65) };
    let icon_x = rect.min.x + 20. + if selected { 0. } else { h * 2. };
    icon(p, lead, pos2(icon_x, rect.center().y), 17., icon_ink);
    let left = rect.min.x + 38.;
    let available = (rect.max.x - 9. - left).max(0.);
    let f = fit_font(ui, text, font(if rect.height() < 36. { 12.5 } else { 14. },
        if selected { "bold" } else { "semibold" }), available, 11.);
    p.with_clip_rect(rect).text(pos2(left, rect.center().y), Align2::LEFT_CENTER,
        fit(ui, text, f.clone(), available), f, ink);
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, ui.is_enabled(), selected, text));
    hand(ui, &response);
    if let Some(hint) = hint { response.on_hover_text(format!("{text} · {hint}")); } else { response.on_hover_text(text); }
    clicked
}

/// A left-aligned menu option shared across native and custom popup implementations.
pub(crate) fn paint_menu_choice(ui: &Ui, p: &egui::Painter, rect: Rect,
    feedback: Feedback, id:egui::Id,label: &str, selected: bool) {
    let palette=crate::providers::theme_provider::palette(ui.ctx());
    let phase=crate::motion::phase(ui.ctx(),id.with("selected"),selected,crate::providers::design::MotionRole::Selection);
    let ink = feedback.menu(p,rect,palette.small_radius() as f32,selected,phase);
    let available = (rect.width() - 37.).max(1.);
    let f = fit_font(ui, label, font(13., if selected { "bold" } else { "semibold" }), available, 10.);
    let p = p.with_clip_rect(rect.intersect(p.clip_rect()));
    p.text(pos2(rect.left() + 12., rect.center().y), Align2::LEFT_CENTER,
        fit(ui, label, f.clone(), available), f, ink);
    if phase>0.001 { icon(&p,Icon::Check,pos2(rect.right()-14.,rect.center().y),12.+phase,fade(ink,phase)); }
}
