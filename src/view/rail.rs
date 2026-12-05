//! Persistent global navigation and contextual subsections.
use super::layout::ShellLayout;
use super::tools::is_tools_page;
use crate::theme::*;
use crate::{Launcher, Page};
use eframe::egui::{self, pos2, vec2, Align2, Stroke, Ui};

impl Launcher {
    pub(super) fn navigation_rail(&mut self, ui: &mut Ui, layout: ShellLayout) {
        use crate::i18n::catalog::tr;
        let p = ui.painter().clone();
        let r = layout.rail;
        let nav_surface = if self.page == Page::Play {
            egui::Rect::from_min_max(r.min, pos2(r.right(), layout.primary(4).bottom() + 10.))
        } else { r };
        vertical_fill(&p, nav_surface, 14., |v| {
            mix(fade(mix(BG_100, SUNSET_PLUM, 0.5), 0.98), fade(BG_000, 0.95), v)
        });
        p.rect_stroke(nav_surface, 14, Stroke::new(1.0_f32, mix(LINE, SUNSET_ROSE, 0.34)), egui::StrokeKind::Inside);
        caption(&p, r.min + vec2(12., 9.), Align2::LEFT_TOP, "Navigation");
        let page = self.page;
        let entries = [
            (Page::Play, "Home", Icon::Play, page == Page::Play, "Ctrl+1"),
            (
                Page::Setup,
                "Setup",
                Icon::Download,
                matches!(page, Page::Setup | Page::Welcome),
                "Ctrl+2",
            ),
            (
                Page::Session,
                "Tools",
                Icon::Server,
                is_tools_page(page) && page != Page::Logs,
                "Ctrl+3",
            ),
            (
                Page::Settings,
                "Settings",
                Icon::Gear,
                page == Page::Settings,
                "Ctrl+4",
            ),
            (Page::Logs, "Logs", Icon::News, page == Page::Logs, "Ctrl+L"),
        ];
        for (i, (target, label, lead, selected, hint)) in entries.into_iter().enumerate() {
            if section_nav_item_hint(
                ui,
                layout.primary(i),
                ("primary-rail", i),
                tr(label),
                lead,
                selected,
                Some(hint),
            ) {
                self.open_primary_page(target);
            }
        }
        if self.page == Page::Settings || is_tools_page(self.page) {
            let at = layout.section_title();
            p.line_segment(
                [
                    pos2(r.left() + 10., at.y - 6.),
                    pos2(r.right() - 10., at.y - 6.),
                ],
                Stroke::new(1_f32, LINE),
            );
            caption(&p, at, Align2::LEFT_TOP, "Sections");
            if self.page == Page::Settings {
                self.settings_sections(ui, layout);
            } else {
                self.tools_sections(ui, layout);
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
            p.rect_filled(footer_surface, 8, fade(BG_000, 0.88));
        }
        let clip = eframe::egui::Rect::from_min_max(
            pos2(r.left() + 10., bottom - 26.),
            pos2(r.right() - 10., bottom),
        );
        p.with_clip_rect(clip)
            .galley(pos2(r.left() + 10., bottom - g.size().y), g, TEXT_FAINT);
    }
}
