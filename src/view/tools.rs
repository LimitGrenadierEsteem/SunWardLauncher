//! Tools use the same fixed navigation rail and independently clipped
//! right-hand content as Settings. Page identities remain unchanged so
//! existing shortcuts, links, workers and deep links keep working.
use super::layout::ShellLayout;
use crate::theme::*;
use crate::{Launcher, Page};
use eframe::egui::{self, pos2, vec2, Rect, Ui};

use crate::providers::navigation::TOOLS;

pub(crate) fn is_tools_page(page: Page) -> bool {
    crate::providers::modules::is_tools(page)
}

pub(super) fn step_tools_page(page: Page, delta: i32) -> Page {
    let index = TOOLS
        .iter()
        .position(|entry| entry.page == page)
        .unwrap_or(0);
    TOOLS[(index as i32 + delta).rem_euclid(TOOLS.len() as i32) as usize].page
}

pub(super) fn tool_title(page: Page) -> Option<&'static str> {
    TOOLS.iter().find(|entry| entry.page == page).map(|entry| entry.title_en)
}

fn content_rect(inner: Rect) -> Rect {
    inner
}

impl Launcher {
    pub(super) fn tools_sections(&mut self, ui: &mut Ui, shell: ShellLayout) {
        for (row, entry) in TOOLS.iter().filter(|e| e.page != Page::Logs).enumerate() {
            if section_nav_item(
                ui,
                Rect::from_min_max(shell.secondary(row).min+vec2(12.,0.),shell.secondary(row).max),
                ("tools-section", entry.page as u8),
                crate::i18n::catalog::tr(entry.en),
                entry.icon,
                self.page == entry.page,
            ) {
                self.dispatch(crate::providers::commands::Command::Navigate(entry.page));
            }
        }
    }

    pub(super) fn tools_page(&mut self, ui: &mut Ui, area: Rect, time: f32,page:Page) {
        // Select the content after navigation; changing categories does not
        // animate, translate or invalidate the rail or its hit targets.
        let Some(entry) = TOOLS.iter().find(|entry| entry.page == page) else {
            return;
        };
        let inner = Rect::from_min_max(pos2(area.left(), area.top() + 60.), area.max).shrink(8.);
        let body_rect = content_rect(inner);
        let mut body = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("tools-body", entry.page as u8))
                .max_rect(body_rect),
        );
        body.set_clip_rect(body_rect.intersect(ui.clip_rect()));
        // Long, manually positioned content has one right-pane scrollbar.
        // List-based tools retain their own existing independent list scrolls.
        use crate::providers::presentation::Target;
        let target=Target::from_page(entry.page);
        match target{
            Target::Session|Target::Links=>self.fixed_section_body(
                &mut body,body_rect,egui::Id::new(("presentation-tools",entry.page as u8)),
                |me,ui,rect|me.presentation_page(ui,rect,target,time),
            ),
            _=>self.presentation_page(&mut body,body_rect,target,time),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_content_has_room_without_a_second_rail() {
        for (width, height) in [(658., 518.), (960., 676.), (1000., 676.)] {
            let area = Rect::from_min_size(pos2(206., 0.), vec2(width, height));
            let inner =
                Rect::from_min_max(pos2(area.left(), area.top() + 60.), area.max).shrink(8.);
            let body = content_rect(inner);
            assert!(area.contains_rect(body));
            assert!(body.width() >= 630. && body.height() >= 430.);
        }
    }

    #[test]
    fn controller_cycles_all_six_tool_sections_in_order() {
        for (i, entry) in TOOLS.iter().enumerate() {
            assert!(is_tools_page(entry.page));
            assert!(step_tools_page(entry.page, 1) == TOOLS[(i + 1) % TOOLS.len()].page);
            assert!(
                step_tools_page(entry.page, -1) == TOOLS[(i + TOOLS.len() - 1) % TOOLS.len()].page
            );
        }
        assert!(!is_tools_page(Page::Play) && !is_tools_page(Page::Settings));
    }

    #[test]
    fn every_tool_uses_a_bundled_font_awesome_glyph() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            ctx.fonts(|fonts| {
                for entry in TOOLS {
                    assert!(fonts.has_glyph(&font(17., "icons"), font_awesome_glyph(entry.icon)));
                }
            });
        });
    }
}
