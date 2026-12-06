//! Compatibility aliases for existing layout consumers.
#[cfg(test)]
use eframe::egui::Rect;
pub(super) use crate::providers::layouts::ShellLayout;
pub(super) const HEADER_HEIGHT: f32 = crate::providers::layouts::NATIVE.header;
#[cfg(test)]
pub(super) fn home_card(area: Rect) -> Rect { crate::providers::layouts::NATIVE.home_card(area) }

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2,vec2};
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
            for row in 0..crate::providers::modules::PRIMARY.len() {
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
