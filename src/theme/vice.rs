use super::*;

/// Non-overlay scrollbar: the rail is outside the clipped content, and
/// pointer coordinates are converted from the window into the page layer.
pub fn vice_visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG_000;
    v.window_fill = BG_100;
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    v.window_corner_radius = 12.into();
    v.menu_corner_radius = RADIUS_MD.into();
    v.window_shadow = egui::epaint::Shadow { offset: [0, 6], blur: 16, spread: 0, color: Color32::from_black_alpha(90) };
    v.popup_shadow = v.window_shadow;
    v.extreme_bg_color = BG_200;
    v.selection.bg_fill = ACTIVE_TOP;
    v.selection.stroke = Stroke::new(1.0_f32, TEXT);
    v.text_cursor.stroke = Stroke::new(1.5_f32, ACCENT);
    v.hyperlink_color = ACCENT;
    v.override_text_color = Some(TEXT);
    v.widgets.noninteractive.bg_fill = BG_100;
    v.widgets.noninteractive.weak_bg_fill = BG_100;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_MUTED);
    v.widgets.inactive.bg_fill = BG_200;
    v.widgets.inactive.weak_bg_fill = BG_200;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, LINE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.hovered.bg_fill = BG_300;
    v.widgets.hovered.weak_bg_fill = BG_300;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, SUNSET_PEACH);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.active.bg_fill = ACTIVE_TOP;
    v.widgets.active.weak_bg_fill = v.widgets.active.bg_fill;
    v.widgets.active.bg_stroke = Stroke::new(1.5_f32, SUNSET_ROSE);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    // Native input fields and menu backgrounds must stay midnight blue even if the
    // OS requests light appearance. Match the custom launcher controls.
    v.extreme_bg_color = FIELD;
    v.faint_bg_color = BG_100;
    v.widgets.open = v.widgets.active;
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = RADIUS_MD.into();
        w.expansion = 0.;
    }
    v.selection.bg_fill = ACTIVE_TOP;
    v.selection.stroke = Stroke::new(1.5_f32, ACCENT);
    v
}

/// Flow-layout wrapper around the same gradient action as the main pages.
pub fn vice_action(ui: &mut Ui, salt: impl std::hash::Hash, label: &str, kind: Kind, width: f32, lead: Option<Icon>) -> bool {
    let id=ui.id().with(salt);
    let enabled=ui.is_enabled();
    let rect=ui.allocate_exact_size(vec2(width.min(ui.available_width()).max(1.),CONTROL),Sense::hover()).0;
    button_font(ui,rect,id,label,kind,enabled,lead,font(13.,"semibold"),0.)
}

/// Full-width section header; all of the row toggles it, not only the arrow.
pub fn vice_section<R>(ui:&mut Ui,salt:impl std::hash::Hash,title:&str,detail:&str,default_open:bool,force_open:bool,major:bool,body:impl FnOnce(&mut Ui)->R)->Option<R>{
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let id=ui.id().with(salt);
    let mut state=egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(),id,default_open);
    if force_open{state.set_open(true);}
    let (rect,response)=ui.allocate_exact_size(vec2(ui.available_width().max(1.),if major{48.}else{CONTROL}),Sense::click());
    let clicked=crate::pad_nav::clicked(ui,&response,ui.is_enabled())&&!force_open;
    if clicked{state.toggle(ui);}
    let open=state.is_open();
    let phase=super::tree::phase(ui.ctx(),id,open);
    let feedback=Feedback::read(ui,&response,!force_open,clicked);
    let h=feedback.hover;
    let rect=feedback.rect(rect);
    let p=ui.painter();
    let top=mix(if open{mix(tokens.color(BG_300),tokens.color(ACCENT),0.12)}else{tokens.color(BG_200)},tokens.color(BG_300),h*0.65);
    let bottom=mix(tokens.color(BG_100),tokens.color(BG_200),h*0.65);
    vertical_fill(p,rect,tokens.radius as f32,|v|mix(top,bottom,v));
    p.rect_stroke(rect,tokens.radius,Stroke::new(1.0_f32,mix(tokens.color(LINE),tokens.color(ACCENT_END),if open{0.65}else{h*0.7})),egui::StrokeKind::Inside);
    if open{p.rect_filled(Rect::from_min_size(rect.min+vec2(1.,8.),vec2(3.,rect.height()-16.)),1,tokens.color(ACCENT));}
    let detail_font=font(11.,"semibold");
    let dw=text_width(ui,detail,detail_font.clone());
    p.text(pos2(rect.right()-34.,rect.center().y),Align2::RIGHT_CENTER,detail,detail_font,TEXT_MUTED);
    let f=font(if major{16.}else{14.},"semibold");
    super::tree::folder(p,pos2(rect.left()+22.,rect.center().y),phase,mix(TEXT_MUTED,tokens.accent,phase));
    let name=fit(ui,title,f.clone(),(rect.width()-dw-86.).max(20.));
    p.text(pos2(rect.left()+40.,rect.center().y),Align2::LEFT_CENTER,name,f,if major{tokens.color(ACCENT)}else{TEXT});
    super::tree::chevron(p,pos2(rect.right()-16.,rect.center().y),phase,tokens.color(ACCENT));
    feedback.finish(p,rect,tokens.radius as f32,tokens.color(ACCENT));
    hand(ui,&response);
    response.widget_info(||egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel,ui.is_enabled()&&!force_open,open,title));
    response.on_hover_text(title);
    state.show_body_unindented(ui,|ui|ui.add_enabled_ui(open,body).inner).map(|r|r.inner)
}

/// True three-state choice: equal height, gradient active segment, and
/// the original launcher focus/hover/press states.
pub fn vice_segments(ui:&mut Ui,salt:impl std::hash::Hash,labels:&[String],selected:usize)->Option<usize>{
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let id=ui.id().with(salt);
    let width=ui.available_width().max(1.);
    let (rect,_)=ui.allocate_exact_size(vec2(width,CONTROL),Sense::hover());
    ui.painter().rect_filled(rect,RADIUS_LG,tokens.color(FIELD));
    ui.painter().rect_stroke(rect,RADIUS_LG,Stroke::new(1.0_f32,tokens.color(LINE)),egui::StrokeKind::Inside);
    let inner=rect.shrink(3.);
    let gap=4.;
    let cell=((inner.width()-gap*(labels.len().saturating_sub(1)) as f32)/labels.len().max(1) as f32).max(1.);
    let mut picked=None;
    for (i,label) in labels.iter().enumerate(){
        let r=Rect::from_min_size(pos2(inner.left()+i as f32*(cell+gap),inner.top()),vec2(cell,inner.height()));
        if choice_button(ui,r,id.with(i),label,i==selected,ui.is_enabled(),font(12.5,"semibold"))&&i!=selected{picked=Some(i);}
    }
    picked
}

/// Dropdown uses a native egui popup for clipping, outside-click and Escape,
/// while the trigger and all choices share Sunward's gradient renderer.
pub fn vice_select(ui:&mut Ui,salt:impl std::hash::Hash,labels:&[String],selected:usize)->Option<usize>{
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let id=ui.id().with(salt);
    let popup=id.with("popup");
    let (rect,response)=ui.allocate_exact_size(vec2(ui.available_width().min(360.).max(1.),38.),Sense::click());
    let enabled=ui.is_enabled();
    let clicked=crate::pad_nav::clicked(ui,&response,enabled);
    if clicked{ui.memory_mut(|m|m.toggle_popup(popup));}
    let open=ui.memory(|m|m.is_popup_open(popup));
    if open&&(!enabled||!ui.clip_rect().intersects(rect)){ui.memory_mut(|m|m.close_popup());return None;}
    let feedback=Feedback::read(ui,&response,enabled,clicked);
    let p=ui.painter();
    let visual=feedback.rect(rect);
    feedback.field(p,visual,9.,open);
    let label=labels.get(selected).map(String::as_str).unwrap_or("—");
    let f=fit_font(ui,label,font(13.,"semibold"),(visual.width()-42.).max(1.),10.);
    p.text(pos2(visual.left()+13.,visual.center().y),Align2::LEFT_CENTER,fit(ui,label,f.clone(),(visual.width()-42.).max(1.)),f,TEXT);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button,enabled,label));
    let phase=adaptive::dropdown_phase(ui.ctx(),id.with("chevron"),open);
    adaptive::dropdown_arrow(p,pos2(visual.right()-18.,visual.center().y),phase,tokens.primary_mid);
    hand(ui,&response);
    let global=ui.ctx().layer_transform_to_global(ui.layer_id()).map_or(rect,|t|t*rect);
    let below=ui.ctx().screen_rect().bottom()-global.bottom();
    let direction=if below<((labels.len().min(8) as f32)*38.+12.){egui::AboveOrBelow::Above}else{egui::AboveOrBelow::Below};
    let mut picked=None;
    egui::popup::popup_above_or_below_widget(ui,popup,&response,direction,egui::popup::PopupCloseBehavior::CloseOnClickOutside,|ui|{
        ui.style_mut().visuals=crate::providers::theme_provider::visuals_for(ui.ctx());
        ui.set_opacity(crate::motion::opacity(phase));
        egui::ScrollArea::vertical().max_height(310.).auto_shrink([false,true]).show(ui,|ui|{
            ui.spacing_mut().item_spacing.y=4.;
            for (i,label) in labels.iter().enumerate(){
                let (r,response)=ui.allocate_exact_size(vec2(ui.available_width().max(1.),38.),Sense::click());
                let on=i==selected;
                let clicked=crate::pad_nav::clicked(ui,&response,ui.is_enabled());
                response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel,ui.is_enabled(),on,label));
                let feedback=Feedback::read(ui,&response,ui.is_enabled(),clicked);
                paint_menu_choice(ui,ui.painter(),feedback.rect(r),feedback,response.id,label,on);
                if ui.is_enabled(){hand(ui,&response);}
                response.on_hover_text(label);
                if clicked {picked=Some(i);ui.memory_mut(|m|m.close_popup());}
            }
        });
    });
    picked
}

/// A reusable warning callout, distinct from ordinary parameter descriptions.
pub fn vice_warning(ui:&mut Ui,title:&str,body:&str,status:&str,active:bool) {
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let ink=if active{DANGER}else{WARNING};
    let fill=mix(tokens.color(BG_100),ink,if active{0.14}else{0.07});
    let width=(ui.available_width()-24.).max(20.);
    let frame=egui::Frame::new().fill(fill).stroke(Stroke::new(if active{1.5_f32}else{1.0_f32},fade(ink,0.9)))
        .corner_radius(tokens.radius).inner_margin(11);
    let out=frame.show(ui,|ui|{
        ui.set_min_width(width);
        ui.horizontal(|ui|{
            let (r,_)=ui.allocate_exact_size(vec2(23.,23.),Sense::hover());
            icon(ui.painter(),Icon::Warning,r.center(),20.,ink);
            ui.add(egui::Label::new(egui::RichText::new(title).font(font(14.,"bold")).color(ink)).wrap());
        });
        ui.add(egui::Label::new(egui::RichText::new(status).font(font(12.,"semibold")).color(ink)).wrap());
        ui.add(egui::Label::new(egui::RichText::new(body).font(font(12.,"regular")).color(TEXT)).wrap());
    });
    let rect=out.response.rect;
    let p=ui.painter();
    p.rect_stroke(rect.expand(2.),tokens.radius+2,Stroke::new(1.0_f32,fade(ink,0.25)),egui::StrokeKind::Outside);
    vertical_fill(p,Rect::from_min_max(rect.min+vec2(2.,7.),pos2(rect.left()+5.,rect.bottom()-7.)),2.,|t|mix(WARNING,ink,t));
}

pub const SCROLL_GUTTER: f32 = 20.;
fn scroll_thumb(track: Rect, viewport: f32, content: f32, offset: f32) -> Rect {
    let max = (content - viewport).max(0.);
    let length = (track.height() * viewport / content.max(1.))
        .clamp(track.height().min(34.), track.height());
    let travel = (track.height() - length).max(0.);
    let y = track.top() + if max > 0. { travel * offset.clamp(0., max) / max } else { 0. };
    Rect::from_min_size(pos2(track.left(), y), vec2(track.width(), length))
}

/// Shared Vice City rail. Wheel and controller scroll the content, track
/// clicks seek, and dragging the thumb retains the grab point.
pub fn vice_scroll(ui: &Ui, view: Rect, id: egui::Id, content: f32, mut offset: f32) -> f32 {
    let tokens=crate::providers::theme_provider::palette(ui.ctx());
    let max = (content - view.height()).max(0.);
    if !view.is_positive() || max <= 0. {
        ui.ctx().data_mut(|d| d.remove::<f32>(id.with("grab")));
        return 0.;
    }
    let track = Rect::from_min_max(pos2(view.right()-12., view.top()+3.), pos2(view.right()-2.,view.bottom()-3.));
    if !track.is_positive() { return offset.clamp(0.,max); }
    let ctx = ui.ctx().clone();
    let (pointer,wheel) = ui.input(|i| (i.pointer.hover_pos(),i.raw_scroll_delta.y));
    let pointer = pointer.map(|p|ctx.layer_transform_from_global(ui.layer_id()).map_or(p,|t|t*p));
    // Geometry is in the transformed page layer; raw wheel input avoids
    // losing the event when a floating child consumes the smooth delta.
    if ui.is_enabled() && !ctx.memory(|m|m.any_popup_open()) {
        if pointer.is_some_and(|p|view.intersect(ui.clip_rect()).contains(p)) {
            offset -= wheel;
        }
        offset += crate::pad_nav::scroll(&ctx);
    }
    offset=offset.clamp(0.,max);
    let before=scroll_thumb(track,view.height(),content,offset);
    let response=ui.interact(track.expand2(vec2(3.,0.)).intersect(view),id,Sense::click_and_drag());
    let pressed=response.is_pointer_button_down_on() || response.dragged() || response.clicked();
    if ui.is_enabled() && pressed {
        if let Some(p)=pointer.or_else(||response.interact_pointer_pos()) {
            let grab=ctx.data_mut(|d|{
                let g=d.get_temp::<f32>(id.with("grab")).unwrap_or_else(||{
                    if before.contains(p){p.y-before.top()}else{before.height()/2.}
                });
                d.insert_temp(id.with("grab"),g);g
            });
            let travel=track.height()-before.height();
            if travel>0. { offset=((p.y-track.top()-grab)/travel).clamp(0.,1.)*max; }
        }
    } else {ctx.data_mut(|d|d.remove::<f32>(id.with("grab")));}
    if response.hovered()||response.dragged(){ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);}
    let thumb=scroll_thumb(track,view.height(),content,offset);
    let painter=ui.painter().with_clip_rect(ui.clip_rect().intersect(view));
    painter.rect_filled(track,5,tokens.color(FIELD));
    painter.rect_stroke(track,5,Stroke::new(1.0_f32,tokens.color(LINE)),egui::StrokeKind::Inside);
    let (a,b)=if pressed||response.hovered(){(ACCENT_FILL_HOVER,tokens.color(ACCENT_END_HOVER))}else{(tokens.color(ACCENT_FILL),tokens.color(ACCENT_END))};
    vertical_fill(&painter,thumb,5.,|t|mix(a,b,t));
    painter.rect_stroke(thumb,5,Stroke::new(1.0_f32,fade(tokens.color(ACCENT),0.75)),egui::StrokeKind::Inside);
    offset
}

#[cfg(test)]
mod scroll_tests {
    use super::*;
    #[test]
    fn thumb_reaches_both_ends_and_respects_minimum() {
        let rail=Rect::from_min_size(pos2(100.,20.),vec2(10.,300.));
        for content in [301.,900.,9000.] {
            let a=scroll_thumb(rail,300.,content,0.);
            let b=scroll_thumb(rail,300.,content,content-300.);
            assert_eq!(a.top(),rail.top());assert!((b.bottom()-rail.bottom()).abs()<0.01);
            assert!(a.height()>=34. && a.height()<=rail.height());
            assert!(rail.contains_rect(a)&&rail.contains_rect(b));
        }
    }
    #[test]
    fn wheel_and_thumb_drag_in_translated_page() {
        use egui::{Event,Modifiers,PointerButton,RawInput,MouseWheelUnit};
        let ctx=egui::Context::default();
        let screen=Rect::from_min_size(pos2(0.,0.),vec2(800.,600.));
        let view=Rect::from_min_size(pos2(100.,30.),vec2(400.,300.));
        let layer=egui::LayerId::new(egui::Order::Middle,egui::Id::new("scroll-test-layer"));
        let shift=vec2(25.,90.);
        let mut offset=0.;
        let mut frame=|events:Vec<Event>,height:f32|{
            let _=ctx.run(RawInput{screen_rect:Some(screen),events,..Default::default()},|ctx|{
                ctx.set_transform_layer(layer,egui::emath::TSTransform::from_translation(shift));
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx,|ui|{
                    let mut page=ui.new_child(egui::UiBuilder::new().layer_id(layer).max_rect(view));
                    page.set_clip_rect(view);
                    offset=vice_scroll(&page,view,egui::Id::new("test-rail"),height,offset);
                });
            });
            offset
        };
        frame(vec![],1200.);
        let point=view.center()+shift;
        assert!(frame(vec![Event::PointerMoved(point),Event::MouseWheel{unit:MouseWheelUnit::Point,delta:vec2(0.,-120.),modifiers:Modifiers::NONE}],1200.)>100.);
        let a=frame(vec![Event::PointerMoved(pos2(1.,1.)),Event::MouseWheel{unit:MouseWheelUnit::Point,delta:vec2(0.,-100.),modifiers:Modifiers::NONE}],1200.);
        assert!((a-120.).abs()<1.);
        let track=Rect::from_min_max(pos2(view.right()-12.,view.top()+3.),pos2(view.right()-2.,view.bottom()-3.));
        let at=scroll_thumb(track,300.,1200.,a).center()+shift;
        let end=pos2(at.x,track.bottom()+shift.y+20.);
        frame(vec![Event::PointerMoved(at)],1200.);
        frame(vec![Event::PointerButton{pos:at,button:PointerButton::Primary,pressed:true,modifiers:Modifiers::NONE}],1200.);
        let b=frame(vec![Event::PointerMoved(end)],1200.);
        assert!((b-900.).abs()<1.,"drag result: {b}");
        frame(vec![Event::PointerButton{pos:end,button:PointerButton::Primary,pressed:false,modifiers:Modifiers::NONE}],1200.);
        assert_eq!(frame(vec![],100.),0.);
    }
    #[test]
    fn collapsed_content_has_full_thumb() {
        let rail=Rect::from_min_size(pos2(0.,0.),vec2(10.,100.));
        assert_eq!(scroll_thumb(rail,100.,20.,900.),rail);
    }
}
