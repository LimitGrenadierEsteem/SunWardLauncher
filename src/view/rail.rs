//! Persistent global navigation and contextual subsections.
use super::layout::ShellLayout;
use super::tools::is_tools_page;
use crate::theme::*;
use crate::{Launcher, Page};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Stroke, Ui};
use crate::theme::tree::TreeRow;

impl Launcher {
    pub(super) fn navigation_rail(&mut self, ui: &mut Ui, layout: ShellLayout) {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        use crate::i18n::catalog::tr;
        let p = ui.painter().clone();
        let r = layout.rail;
        let nav_surface = if self.page == Page::Play {
            egui::Rect::from_min_max(r.min, pos2(r.right(), layout.primary(crate::providers::modules::PRIMARY.len()-1).bottom() + 10.))
        } else { r };
        let palette=crate::providers::theme_provider::palette(ui.ctx());
        vertical_fill(&p, nav_surface, 14., |v| {
            let top=if palette.artwork { mix(paint_tokens.color(BG_100), paint_tokens.color(SUNSET_PLUM), 0.5) } else { palette.panel };
            mix(fade(top,0.98),fade(palette.background,0.95),v)
        });
        let edge=if palette.artwork { mix(paint_tokens.color(LINE),paint_tokens.color(SUNSET_ROSE),0.34) } else { palette.border };
        p.rect_stroke(nav_surface,14,Stroke::new(1.0_f32,edge),egui::StrokeKind::Inside);
        caption(&p, r.min + vec2(12., 9.), Align2::LEFT_TOP, "Navigation");
        let page = self.page;
        for (i, entry) in crate::providers::modules::PRIMARY.iter().enumerate() {
            let (target, label, lead, selected, hint) = (entry.page, entry.label, entry.icon, entry.selected(page), entry.hint);
            if section_nav_item_hint(
                ui,
                layout.primary(i),
                ("primary-rail", i),
                tr(label),
                lead,
                selected,
                Some(hint),
            ) {
                self.dispatch(crate::providers::commands::Command::PrimaryPage(target));
            }
        }
        if self.page == Page::Settings || is_tools_page(self.page) {
            let at = layout.section_title();
            p.line_segment(
                [
                    pos2(r.left() + 10., at.y - 6.),
                    pos2(r.right() - 10., at.y - 6.),
                ],
                Stroke::new(1_f32, paint_tokens.color(LINE)),
            );
            let settings=self.page==Page::Settings;
            let id=egui::Id::new(("navigation-tree",settings));
            let header=Rect::from_min_max(pos2(r.left()+8.,at.y-3.),pos2(r.right()-8.,at.y+19.));
            let title=if settings{self.config.language.tr("Settings sections","Разделы настроек")}else{self.config.language.tr("Tool sections","Разделы инструментов")};
            let disclosure=crate::providers::components::ComponentRegistry::disclosure(ui,header,id,TreeRow{title,detail:"",icon:Icon::Folder,weight:1.,enabled:true,compact:true},crate::theme::tree::preview().unwrap_or(true));
            let count=if settings{crate::providers::navigation::TAB_ORDER.len()}else{crate::providers::navigation::TOOLS.iter().filter(|e|e.page!=Page::Logs).count()};
            if count>0&&disclosure.phase>0.002{
                let first=layout.secondary(0);let last=layout.secondary(count-1);
                let full=last.bottom()-first.top();
                let clip=Rect::from_min_max(pos2(r.left(),first.top()),pos2(r.right(),first.top()+full*disclosure.phase)).intersect(ui.clip_rect());
                let x=r.left()+15.;
                let branch=p.with_clip_rect(clip);
                let stroke=Stroke::new(1.0_f32,fade(paint_tokens.border_hover,0.52*disclosure.phase));
                branch.line_segment([pos2(x,first.top()),pos2(x,last.center().y)],stroke);
                for i in 0..count{let row=layout.secondary(i);branch.line_segment([pos2(x,row.center().y),pos2(row.left()+11.,row.center().y)],stroke);}
                ui.scope(|ui|{
                    ui.set_clip_rect(clip);ui.set_opacity(disclosure.phase);
                    if !disclosure.open||disclosure.phase<0.999{ui.disable();}
                    if settings{self.settings_sections(ui,layout);}else{self.tools_sections(ui,layout);}
                });
            }
        }
        let footer = tr("UNOFFICIAL COMMUNITY PROJECT");
        let bottom = r.bottom() - 6.;
        let g = p.layout(
            footer.to_owned(),
            font(9.5, "semibold"),
            TEXT_FAINT,
            r.width() - 20.,
        );
        if page == Page::Play {
            let footer_surface = egui::Rect::from_min_max(
                pos2(r.left(), (bottom - g.size().y - 10.).max(r.top())),
                pos2(r.right(), r.bottom()),
            );
            p.rect_filled(footer_surface, 8, fade(paint_tokens.color(BG_000), 0.88));
        }
        let clip = eframe::egui::Rect::from_min_max(
            pos2(r.left() + 10., bottom - 26.),
            pos2(r.right() - 10., bottom),
        );
        p.with_clip_rect(clip)
            .galley(pos2(r.left() + 10., bottom - g.size().y), g, TEXT_FAINT);
    }
}
