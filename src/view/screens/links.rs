//! Project links.
use crate::theme::*;
use crate::{Launcher, REPO_URL};
use eframe::egui::{self, pos2, Align2, Rect, Ui};

impl Launcher {
    pub(in crate::view) fn links_page(&mut self, ui: &mut Ui, area: Rect) {
        let p = ui.painter().clone();
        caption(
            &p,
            pos2(area.min.x, area.top()),
            Align2::LEFT_TOP,
            "Project",
        );
        let mut y = area.top() + 28.;
        let rows = [
            (
                "GitHub repository",
                "Sunward PC: source and issues",
                REPO_URL,
                Icon::News,
                "Open",
            ),
            (
                "Join our Discord server",
                "Sunward community, announcements and support",
                crate::discord::INVITE_URL,
                Icon::Discord,
                "Open",
            ),
        ];
        for (title, meta, url, icon, status) in rows {
            let r = Rect::from_min_max(pos2(area.min.x, y), pos2(area.max.x, y + 58.));
            if section_row(
                ui,
                r,
                ("link", url),
                icon,
                title,
                meta,
                Status {
                    text: status,
                    color: None,
                },
                true,
            ) {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
            y += 68.;
        }
        self.page_bottom = y;
    }
}
