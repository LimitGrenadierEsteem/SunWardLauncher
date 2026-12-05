//! Settings navigation, search and body scrolling.
use super::layout::ShellLayout;
use crate::theme::*;
use crate::Launcher;
use eframe::egui::{self, pos2, vec2, Rect, Ui};

mod about;
mod display;
mod dropdown;
mod game;
mod options;

const TABS: [&str; 6] = ["Game", "Display", "Options", "About", "Runtime", "Features"];
/// The order the tabs are listed in (indices into TABS, which other code uses).
pub(super) const TAB_ORDER: [usize; 6] = [0, 4, 5, 1, 2, 3];

const TAB_ICONS: [Icon; 6] = [
    Icon::Gamepad,
    Icon::Monitor,
    Icon::Sliders,
    Icon::Info,
    Icon::Server,
    Icon::Mods,
];

/// Stable left navigation plus a separately clipped right-hand pane.
/// The shell widens Settings at the minimum window size, preserving enough
/// room for the original graphics controls.
#[derive(Clone, Copy)]
struct SettingsLayout {
    pane: Rect,
    search: Rect,
    clear: Rect,
    body: Rect,
}

impl SettingsLayout {
    fn new(area: Rect) -> Self {
        let pane = Rect::from_min_max(pos2(area.left(), area.top() + 60.), area.max);
        let inner = pane.shrink(8.);
        let clear = Rect::from_min_size(pos2(inner.right() - 96., inner.top()), vec2(96., 42.));
        let search = Rect::from_min_max(inner.min, pos2(clear.left() - 8., clear.bottom()));
        let body = Rect::from_min_max(pos2(inner.left(), search.bottom() + 12.), inner.max);
        Self {
            pane,
            search,
            clear,
            body,
        }
    }
}

impl Launcher {
    pub(super) fn settings_page(&mut self, ui: &mut Ui, area: Rect) {
        let content = self.settings_navigation(ui, area);
        let phase = self.motion.tab(ui.ctx(), self.settings_tab);
        if self.settings_search.trim().is_empty() {
            self.settings_body(ui, content, phase);
        } else {
            self.settings_results(ui, content);
        }
    }

    pub(super) fn select_settings_tab(&mut self, tab: usize) {
        if tab >= TABS.len() {
            return;
        }
        self.settings_tab = tab;
        self.settings_search.clear();
        self.dd = None;
    }

    pub(super) fn settings_sections(&mut self, ui: &mut Ui, shell: ShellLayout) {
        let lang = self.config.language;
        for (row, &tab) in TAB_ORDER.iter().enumerate() {
            if section_nav_item(
                ui,
                shell.secondary(row),
                ("settings-section", tab),
                lang.tab(tab, TABS[tab]),
                TAB_ICONS[tab],
                self.settings_search.trim().is_empty() && self.settings_tab == tab,
            ) {
                self.select_settings_tab(tab);
            }
        }
    }

    fn settings_navigation(&mut self, ui: &mut Ui, area: Rect) -> Rect {
        let layout = SettingsLayout::new(area);
        let lang = self.config.language;
        let response = text_field(
            ui,
            layout.search,
            "settings-search",
            &mut self.settings_search,
            lang.tr("Search settings", "Поиск настроек"),
            Some(Icon::Search),
            true,
        );
        if ui.is_enabled() && ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::F)) {
            response.request_focus();
        }
        if response.changed() {
            self.dd = None;
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new("settings-search-offset"), 0_f32));
        }
        if button(
            ui,
            layout.clear,
            "search-clear",
            lang.tr("Clear", "Очистить"),
            Kind::Secondary,
            !self.settings_search.is_empty(),
            Some(Icon::Close),
        ) {
            self.settings_search.clear();
        }
        layout.body
    }

    fn settings_results(&mut self, ui: &mut Ui, c: Rect) {
        let p = ui.painter().clone();
        let results = ui.ctx().data_mut(|data| {
            data.get_temp_mut_or_default::<crate::settings_search::SearchCache>(
                ui.id().with("settings-search-cache"),
            )
            .results(&self.settings_search, self.config.language)
        });
        let count = results.len();
        let mut result_ui = ui.new_child(egui::UiBuilder::new().max_rect(c));
        result_ui.set_clip_rect(c.intersect(ui.clip_rect()));
        let off = Self::settings_scroll(
            &result_ui,
            c,
            egui::Id::new("settings-search-offset"),
            count as f32 * 61.,
        );
        let mut y = c.min.y - off;
        let mut target = None;
        for &n in results.iter() {
            let entry = &crate::settings_search::ENTRIES[n];
            let r = Rect::from_min_size(pos2(c.min.x, y), vec2(c.width() - SCROLL_GUTTER, 55.));
            if section_row(
                &mut result_ui,
                r,
                ("settings-result", n),
                TAB_ICONS[entry.tab],
                entry.title,
                entry.detail,
                Status {
                    text: self.config.language.tab(entry.tab, TABS[entry.tab]),
                    color: Some(ACCENT),
                },
                true,
            ) {
                target = Some(entry.tab);
            }
            y += 61.;
        }
        if results.is_empty() {
            let text = self.config.language.tr(
                "No matching settings. Try FPS, HDR, cache or motion.",
                "Ничего не найдено. Попробуйте FPS, HDR, cache или motion.",
            );
            let p = p.with_clip_rect(c.intersect(ui.clip_rect()));
            let galley = p.layout(text.into(), font(14., "regular"), TEXT_MUTED, c.width());
            p.galley(c.min, galley, TEXT_MUTED);
        }
        if let Some(tab) = target {
            self.select_settings_tab(tab);
            ui.ctx().data_mut(|d| {
                d.insert_temp(
                    egui::Id::new(("settings-fixed-scroll", "game", 2)),
                    (0_f32, 0_f32),
                )
            });
        }
        self.page_bottom = y;
    }

    fn settings_body(&mut self, ui: &mut Ui, c: Rect, phase: f32) {
        // Fade only the content. The sidebar, search field and clip rectangle
        // stay stationary while changing sections, including during scrolling.
        let mut body = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("settings-body", self.settings_tab))
                .max_rect(c),
        );
        body.set_clip_rect(c.intersect(ui.clip_rect()));
        body.set_opacity(0.80 + phase * 0.20);
        match self.settings_tab {
            0 => self.settings_game(&mut body, c),
            1 => self.settings_fixed_body(&mut body, c, "display", Self::settings_display),
            2 => self.settings_fixed_body(&mut body, c, "options", Self::settings_options),
            4 => self.settings_runtime(&mut body, c),
            5 => self.settings_features(&mut body, c),
            _ => self.settings_fixed_body(&mut body, c, "about", Self::settings_about),
        }
    }

    /// Hand-positioned option pages share the same independent right-pane
    /// scrolling. Each section retains its own offset and measured extent.
    fn settings_fixed_body(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        id: &str,
        draw: fn(&mut Self, &mut Ui, Rect),
    ) {
        self.fixed_section_body(
            ui,
            view,
            egui::Id::new(("settings-fixed-scroll", id, 2)),
            draw,
        );
    }

    fn settings_scroll(ui: &Ui, view: Rect, key: egui::Id, height: f32) -> f32 {
        let old: f32 = ui.ctx().data(|d| d.get_temp(key).unwrap_or(0.));
        let off = vice_scroll(ui, view, key.with("bar"), height, old);
        ui.ctx().data_mut(|d| d.insert_temp(key, off));
        if (off - old).abs() > 0.1 {
            ui.ctx().request_repaint();
        }
        off
    }

    fn segments(
        ui: &mut Ui,
        row: Rect,
        id: &str,
        labels: &[&str],
        sel: usize,
        enabled: &[bool],
    ) -> Option<usize> {
        segmented(
            ui,
            pos2(row.right() - 18.0, row.center().y),
            id,
            labels,
            Some(sel),
            enabled,
            SegmentStyle::STANDARD,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_content_uses_the_full_right_pane() {
        for (width, height) in [(658., 518.), (960., 676.), (1000., 676.)] {
            let area = Rect::from_min_size(pos2(206., 0.), vec2(width, height));
            let l = SettingsLayout::new(area);
            assert!(area.contains_rect(l.pane));
            assert!(l.body.width() >= 630.);
            assert!(l.body.height() > 340.);
            assert!(l.pane.contains_rect(l.body));
            assert!(l.pane.contains_rect(l.search) && l.pane.contains_rect(l.clear));
            assert!(l.search.right() < l.clear.left());
            assert!(l.search.bottom() < l.body.top());
        }
    }

    #[test]
    fn settings_icons_exist_in_bundled_font_awesome() {
        assert!(
            !crate::skin::assets::ICON_FONT.is_empty(),
            "Font Awesome must be bundled"
        );
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            ctx.fonts(|fonts| {
                for icon in TAB_ICONS.into_iter().chain([Icon::Search, Icon::Close]) {
                    assert!(
                        fonts.has_glyph(&font(17., "icons"), font_awesome_glyph(icon)),
                        "missing Font Awesome glyph {}",
                        font_awesome_glyph(icon)
                    );
                }
            });
        });
    }
}
