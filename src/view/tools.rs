//! Tools use the same fixed navigation rail and independently clipped
//! right-hand content as Settings. Page identities remain unchanged so
//! existing shortcuts, links, workers and deep links keep working.
use super::layout::ShellLayout;
use crate::theme::*;
use crate::{Launcher, Page};
use eframe::egui::{self, pos2, Rect, Ui};
#[cfg(test)]
use eframe::egui::vec2;

#[derive(Clone, Copy)]
struct ToolSection {
    page: Page,
    en: &'static str,
    title_en: &'static str,
    icon: Icon,
}

const TOOLS: [ToolSection; 6] = [
    ToolSection {
        page: Page::Session,
        en: "Session",
        title_en: "Session overview",
        icon: Icon::Monitor,
    },
    ToolSection {
        page: Page::Verify,
        en: "Files",
        title_en: "Game files",
        icon: Icon::Folder,
    },
    ToolSection {
        page: Page::Saves,
        en: "Saves",
        title_en: "Saves & backups",
        icon: Icon::History,
    },
    ToolSection {
        page: Page::Logs,
        en: "Logs",
        title_en: "Logs & crashes",
        icon: Icon::Warning,
    },
    ToolSection {
        page: Page::News,
        en: "Notes",
        title_en: "Progress notes",
        icon: Icon::News,
    },
    ToolSection {
        page: Page::Links,
        en: "Links",
        title_en: "Project links",
        icon: Icon::Info,
    },
];

pub(crate) fn is_tools_page(page: Page) -> bool {
    TOOLS.iter().any(|entry| entry.page == page)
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
                shell.secondary(row),
                ("tools-section", entry.page as u8),
                crate::i18n::catalog::tr(entry.en),
                entry.icon,
                self.page == entry.page,
            ) {
                self.go(entry.page);
            }
        }
    }

    pub(super) fn tools_page(&mut self, ui: &mut Ui, area: Rect, time: f32) {
        // Select the content after navigation; changing categories does not
        // animate, translate or invalidate the rail or its hit targets.
        let Some(entry) = TOOLS.iter().find(|entry| entry.page == self.page) else {
            return;
        };
        let inner = Rect::from_min_max(pos2(area.left(), area.top() + 60.), area.max).shrink(8.);
        let body_rect = content_rect(inner);
        let phase = if self.config.reduced_motion {
            1.
        } else {
            ease(self.page_at.elapsed().as_secs_f32() / 0.14)
        };
        if phase < 1. {
            ui.ctx().request_repaint();
        }
        let mut body = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("tools-body", entry.page as u8))
                .max_rect(body_rect),
        );
        body.set_clip_rect(body_rect.intersect(ui.clip_rect()));
        body.set_opacity(0.65 + 0.35 * phase);
        // Long, manually positioned content has one right-pane scrollbar.
        // List-based tools retain their own existing independent list scrolls.
        match entry.page {
            Page::Session => self.fixed_section_body(
                &mut body,
                body_rect,
                egui::Id::new("tools-session-scroll"),
                |me, ui, rect| me.session_page(ui, rect, time),
            ),
            Page::Links => self.fixed_section_body(
                &mut body,
                body_rect,
                egui::Id::new("tools-links-scroll"),
                Self::links_page,
            ),
            Page::Verify => self.verify_page(&mut body, body_rect),
            Page::Saves => self.saves_page(&mut body, body_rect),
            Page::Logs => self.logs_page(&mut body, body_rect),
            Page::News => self.news_page(&mut body, body_rect),
            _ => {}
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
