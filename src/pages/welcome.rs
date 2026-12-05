use super::*;

impl Launcher {
// ------------------------------------------------------------------ first-run wizard

    pub(crate) fn welcome_header(&mut self,ui:&mut Ui,area:Rect)->f32{
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let p=ui.painter().clone();
        // the splash-art header, shorter
        let hdr=Rect::from_min_size(area.min,vec2(area.width(),140.));
        let art = self.header.clone().unwrap_or_else(|| self.art.clone());
        let [iw, ih] = art.size();
        let (ia, ra) = (iw as f32 / ih as f32, hdr.width() / hdr.height());
        let (uw, uh) = if ra > ia { (1., ia / ra) } else { (ra / ia, 1.) };
        let uv = Rect::from_min_max(pos2(0.5 - uw / 2., 0.5 - uh / 2.), pos2(0.5 + uw / 2., 0.5 + uh / 2.));
        egui::Image::new((art.id(), hdr.size())).uv(uv).corner_radius(paint_tokens.large_radius()).paint_at(ui, hdr);
        vertical_fill(&p, hdr, paint_tokens.large_radius() as f32, |v| Color32::from_black_alpha((90. + v * 150.) as u8));
        p.rect_stroke(hdr, paint_tokens.large_radius(), Stroke::new(1.0_f32, paint_tokens.color(LINE)), egui::StrokeKind::Inside);
        spaced(&p, pos2(hdr.min.x + 26., hdr.max.y - 62.), Align2::LEFT_BOTTOM, crate::i18n::catalog::tr("FIRST RUN"), font(11., "bold"), fade(Color32::WHITE, 0.75), 1.2);
        p.text(pos2(hdr.min.x + 26., hdr.max.y - 22.), Align2::LEFT_BOTTOM, crate::i18n::catalog::tr("Set up SunWard"), font(28., "black"), Color32::WHITE);
        if link(ui, pos2(hdr.max.x - 18., hdr.min.y + 16.), Align2::RIGHT_TOP, "wz-skip", if self.config.wizard_done { "close" } else { "skip setup (it stays under Setup)" }) {
            self.dispatch(crate::providers::commands::Command::CancelSearch);
            self.dispatch(crate::providers::commands::Command::FinishWizard);
            self.dispatch(crate::providers::commands::Command::Navigate(Page::Play));
        }

        hdr.bottom()
    }
    pub(crate) fn welcome_stepper(&mut self,ui:&mut Ui,area:Rect)->f32{
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let p=ui.painter().clone();
        // stepper
        let model = self.ui_snapshot().welcome.clone();
        let steps = ["Welcome", "Game folder", "Setup", "Prepare", "Play"];
        let sy=area.top()+30.;
        let sw = area.width() / steps.len() as f32;
        for (i, s) in steps.iter().enumerate() {
            let cx = area.min.x + sw * (i as f32 + 0.5);
            if i + 1 < steps.len() {
                p.line_segment([pos2(cx + 14., sy), pos2(cx + sw - 14., sy)], Stroke::new(2.0_f32, if i < model.step { paint_tokens.color(ACCENT) } else { paint_tokens.color(LINE) }));
            }
            let (fill, txt) = if i < self.wizard.step { (paint_tokens.color(ACCENT_FILL), Color32::WHITE) } else if i == self.wizard.step { (paint_tokens.color(BG_300), TEXT) } else { (paint_tokens.color(BG_100), TEXT_FAINT) };
            p.circle_filled(pos2(cx, sy), 12., fill);
            p.circle_stroke(pos2(cx, sy), 12., Stroke::new(1.0_f32, if i == self.wizard.step { paint_tokens.color(ACCENT) } else { paint_tokens.color(LINE) }));
            if i < self.wizard.step {
                icon(&p, Icon::Check, pos2(cx, sy), 13., txt);
            } else {
                p.text(pos2(cx, sy), Align2::CENTER_CENTER, (i + 1).to_string(), font(12., "bold"), txt);
            }
            let hit = ui.interact(Rect::from_center_size(pos2(cx, sy + 12.), vec2(sw - 20., 50.)), ui.id().with(("wz-step", i)), Sense::click());
            hand(ui, &hit);
            // back to any earlier step; forward only once a game folder is set
            if hit.clicked() && self.running.is_none() && (i <= self.wizard.step || self.game_ok) {
                self.dispatch(crate::providers::commands::Command::WizardStep(i));
            }
            p.text(pos2(cx, sy + 26.), Align2::CENTER_CENTER, crate::i18n::catalog::tr(s), font(12.5, if i == self.wizard.step { "semibold" } else { "regular" }), txt);
        }
        area.top()+82.
    }
    pub(crate) fn welcome_body(&mut self,ui:&mut Ui,area:Rect,time:f32)->f32{
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let p=ui.painter().clone();
        let body=area;
        crate::providers::components::ComponentRegistry::card(&p, body, paint_tokens.color(LINE));
        let progress_track = Rect::from_min_size(body.min + vec2(1., 1.), vec2((body.width() - 2.).max(0.), 2.));
        p.rect_filled(progress_track, 1., paint_tokens.color(BG_300));
        p.rect_filled(
            Rect::from_min_size(progress_track.min, vec2(progress_track.width() * (self.wizard.step.min(4) + 1) as f32 / 5., 2.)),
            1.,
            paint_tokens.color(ACCENT),
        );
        p.text(
            pos2(body.max.x - 22., body.min.y + 13.),
            Align2::RIGHT_CENTER,
            format!("STEP {:02} / 05", self.wizard.step.min(4) + 1),
            font(10.5, "bold"),
            TEXT_FAINT,
        );
        let layout = WelcomeLayout { body, x: body.min.x + 24., y: body.min.y + 22., tw: body.width() - 60., next: Rect::from_min_size(pos2(body.max.x - 194., body.max.y - 64.), vec2(170., 40.)), back: Rect::from_min_size(pos2(body.max.x - 314., body.max.y - 64.), vec2(110., 40.)), time };
        if (1..=3).contains(&self.wizard.step) && self.running.is_none() && button(ui, layout.back, "wz-back", "Back", Kind::Secondary, true, None) { self.dispatch(crate::providers::commands::Command::WizardStep(self.wizard.step-1)); }
        match self.wizard.step { 0 => self.welcome_intro(ui,&p,&layout), 1 => self.welcome_game_folder(ui,&p,&layout), 2 => self.welcome_setup(ui,&p,&layout), 3 => self.welcome_prepare(ui,&p,&layout), _ => self.welcome_ready(ui,&p,&layout) }
        if self.page==Page::Welcome&&!self.config.wizard_done&&self.config.wizard_step!=Some(self.wizard.step){
            self.dispatch(crate::providers::commands::Command::RememberWizardStep);
        }
        area.bottom()

    }
}
struct WelcomeLayout { body: Rect, x: f32, y: f32, tw: f32, next: Rect, back: Rect, time: f32 }
impl WelcomeLayout {
 fn heading(&self,p:&egui::Painter,title:&str,subtitle:&str,y:&mut f32){p.text(pos2(self.x,*y),Align2::LEFT_TOP,crate::i18n::catalog::tr(title),font(17.,"bold"),TEXT);p.text(pos2(self.x,*y+26.),Align2::LEFT_TOP,crate::i18n::catalog::display(subtitle),font(12.5,"regular"),TEXT_MUTED);*y+=58.;}
 fn line(&self,ui:&Ui,p:&egui::Painter,y:f32,text:&str,color:Color32){p.text(pos2(self.x,y),Align2::LEFT_TOP,fit(ui,crate::i18n::catalog::tr(text),font(13.,"regular"),self.tw),font(13.,"regular"),color);}
}
mod intro; mod game_folder; mod setup; mod prepare; mod ready;
