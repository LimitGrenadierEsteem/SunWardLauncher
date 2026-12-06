use super::*;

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
