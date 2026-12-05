//! Stable window geometry shared by all top-level pages.
use eframe::egui::{pos2, vec2, Pos2, Rect};

pub(super) const HEADER_HEIGHT: f32 = 68.;
pub(super) const NAV_HEIGHT: f32 = 42.;
pub(super) const NAV_STEP: f32 = 47.;
const SECTION_HEIGHT: f32 = 32.;
const SECTION_STEP: f32 = 35.;

/// Home controls occupy one aligned card. Everything else remains artwork.
pub(super) fn home_card(area: Rect) -> Rect {
    let width = (area.width() * 0.60).clamp(530., 604.);
    let height = 478.;
    let right = area.right() - 6.;
    let top = area.top() + ((area.height() - height) * 0.72).max(0.);
    Rect::from_min_size(pos2(right - width - 32., top), vec2(width + 32., height))
}

#[derive(Clone, Copy)]
pub(super) struct ShellLayout {
    pub rail: Rect,
    pub content: Rect,
}

impl ShellLayout {
    pub(super) fn new(window: Rect) -> Self {
        let w = (window.width() * 0.19).clamp(164., 190.);
        let top = window.top() + HEADER_HEIGHT + 10.;
        let bottom = window.bottom() - 12.;
        let rail = Rect::from_min_max(
            pos2(window.left() + 12., top),
            pos2(window.left() + 12. + w, bottom),
        );
        let content = Rect::from_min_max(
            pos2(rail.right() + 12., top),
            pos2(window.right() - 12., bottom),
        );
        Self { rail, content }
    }

    pub(super) fn primary(self, row: usize) -> Rect {
        let r = self.rail.shrink(8.);
        Rect::from_min_size(
            pos2(r.left(), self.rail.top() + 26. + row as f32 * NAV_STEP),
            vec2(r.width(), NAV_HEIGHT),
        )
    }

    pub(super) fn section_title(self) -> Pos2 {
        pos2(self.rail.left() + 12., self.primary(4).bottom() + 12.)
    }

    pub(super) fn secondary(self, row: usize) -> Rect {
        let r = self.rail.shrink(10.);
        Rect::from_min_size(
            pos2(
                r.left(),
                self.section_title().y + 22. + row as f32 * SECTION_STEP,
            ),
            vec2(r.width(), SECTION_HEIGHT),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn home_card_keeps_artwork_and_controls_inside_the_shell() {
        for (w, h) in [(900., 620.), (1240., 800.), (1920., 1080.)] {
            let shell = ShellLayout::new(Rect::from_min_size(pos2(0., 0.), vec2(w, h)));
            let card = home_card(shell.content);
            assert!(shell.content.contains_rect(card));
            assert!(!card.intersects(shell.rail));
            assert!((card.height() - 478.).abs() < 0.01);
            assert!(card.left() - shell.content.left() >= 105.);
            assert!(card.right() <= shell.content.right() - 6.);
        }
    }
    #[test]
    fn one_rail_fits_every_page_including_six_settings_sections() {
        for (w, h) in [(900., 620.), (1240., 800.), (1920., 1080.)] {
            let win = Rect::from_min_size(pos2(0., 0.), vec2(w, h));
            let l = ShellLayout::new(win);
            assert!(win.contains_rect(l.rail) && win.contains_rect(l.content));
            assert!(l.content.width() >= 680.);
            assert!(l.content.height() >= 520.);
            assert!(l.rail.right() < l.content.left());
            let mut last = l.primary(0);
            for row in 0..5 {
                let r = l.primary(row);
                assert!(l.rail.contains_rect(r) && !r.intersects(l.content));
                if row > 0 {
                    assert!(r.top() > last.bottom());
                }
                last = r;
            }
            for row in 0..6 {
                let r = l.secondary(row);
                assert!(l.rail.contains_rect(r) && !r.intersects(l.content));
                assert!(r.top() > last.bottom());
                last = r;
            }
            assert!(last.bottom() + 22. <= l.rail.bottom());
        }
    }
}
