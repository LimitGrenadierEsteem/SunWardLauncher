//! Settings: about.
use crate::theme::*;
use crate::Launcher;
use crate::{REPO_URL, VERSION};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Stroke, Ui};
use std::time::Instant;

impl Launcher {
    pub(super) fn settings_about(&mut self, ui: &mut Ui, c: Rect) {
        let p = ui.painter().clone();
        p.image(
            self.mark.id(),
            Rect::from_min_size(c.min + vec2(-4., -4.), vec2(52., 52.)),
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::WHITE,
        );
        p.text(
            pos2(c.min.x + 60., c.min.y + 4.),
            Align2::LEFT_TOP,
            "Sunward PC",
            font(20., "bold"),
            TEXT,
        );
        p.text(
            pos2(c.min.x + 60., c.min.y + 30.),
            Align2::LEFT_TOP,
            crate::i18n::catalog::message("language.version", &[("version", VERSION)]),
            font(13., "regular"),
            TEXT_MUTED,
        );
        let y = c.min.y + 72.;
        if button(
            ui,
            Rect::from_min_size(pos2(c.min.x, y), vec2(190., CONTROL)),
            "relocate",
            "Look for engines",
            Kind::Secondary,
            self.running.is_none(),
            Some(Icon::Refresh),
        ) {
            self.runtime.runtime_dir = None;
            self.runtime.world_dir = None;
            self.runtime.runtime_note = "Looking for the engines…".into();
            self.unpack_runtime();
        }
        if button(
            ui,
            Rect::from_min_size(pos2(c.min.x + 200., y), vec2(140., CONTROL)),
            "copy-version",
            "Copy version",
            Kind::Secondary,
            true,
            None,
        ) {
            ui.ctx()
                .copy_text(format!("Sunward PC launcher v{VERSION}"));
            self.copied_at = Some(Instant::now());
        }
        p.text(
            pos2(c.min.x, y + CONTROL + 14.),
            Align2::LEFT_TOP,
            fit_end(
                ui,
                &crate::i18n::catalog::message(
                    "runtime.folder",
                    &[("folder", &self.runtime.runtime_note)],
                ),
                font(12.5, "regular"),
                c.width(),
            ),
            font(12.5, "regular"),
            TEXT_MUTED,
        );
        let y = y + 100.;
        p.line_segment(
            [pos2(c.min.x, y), pos2(c.max.x, y)],
            Stroke::new(1.0_f32, LINE),
        );
        let text = "The launcher connects only to GitHub, to check for a newer release (at start, unless turned off in Options) and to download one when you click Update. Discord presence talks to the Discord app on this PC when it is on. Reports open in your browser for you to check and submit. Settings live in %LOCALAPPDATA%\\ScarlettPort\\launcher.json.";
        let g = p.layout(
            crate::i18n::catalog::tr(text).into(),
            font(13., "regular"),
            TEXT_MUTED,
            c.width().min(560.),
        );
        let link_y = y + 20. + g.size().y + 22.;
        p.galley(pos2(c.min.x, y + 20.), g, TEXT_MUTED);
        if link(
            ui,
            pos2(c.min.x, link_y),
            Align2::LEFT_CENTER,
            "site",
            REPO_URL.trim_start_matches("https://"),
        ) {
            ui.ctx().open_url(egui::OpenUrl::new_tab(REPO_URL));
        }
        let y = link_y + 26.;
        caption(&p, pos2(c.min.x, y), Align2::LEFT_TOP, "Licensing");
        let built = "Sunward PC is maintained by Kayla's Systems. Component licenses, copyright notices and upstream attribution are documented in LICENSE.md, CREDITS.md and runtime/UPSTREAM.md. No game files are included.";
        let g = p.layout(
            built.into(),
            font(12.5, "regular"),
            TEXT_MUTED,
            c.width().min(620.),
        );
        let license_y = y + 20. + g.size().y + 20.;
        p.galley(pos2(c.min.x, y + 20.), g, TEXT_MUTED);
        if link(ui, pos2(c.min.x, license_y), Align2::LEFT_CENTER, "fa-license", "Copy Font Awesome license") {
            ui.ctx().copy_text(include_str!("../../../assets/FontAwesome-Brands-LICENSE.txt").to_owned());
            self.copied_at = Some(Instant::now());
        }
        self.page_bottom = license_y + 20.;
    }
}
