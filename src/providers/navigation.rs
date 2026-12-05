//! Stable, local navigation descriptors shared by views, input and CLI.
use crate::{theme::Icon, Page};

#[derive(Clone, Copy)]
pub struct SettingsSection {
    pub key: &'static str, pub title: &'static str, pub icon: Icon, pub order: usize,
}
pub const SETTINGS: [SettingsSection; 6] = [
    SettingsSection { key: "game", title: "Game", icon: Icon::Gamepad, order: 0 },
    SettingsSection { key: "display", title: "Display", icon: Icon::Monitor, order: 3 },
    SettingsSection { key: "options", title: "Options", icon: Icon::Sliders, order: 4 },
    SettingsSection { key: "about", title: "About", icon: Icon::Info, order: 5 },
    SettingsSection { key: "runtime", title: "Runtime", icon: Icon::Server, order: 1 },
    SettingsSection { key: "features", title: "Features", icon: Icon::Mods, order: 2 },
];
const fn order() -> [usize; 6] {
    let mut result = [0; 6];
    let mut i = 0;
    while i < SETTINGS.len() { result[SETTINGS[i].order] = i; i += 1; }
    result
}
pub const TAB_ORDER: [usize; 6] = order();
pub fn tab_index(key: &str) -> Option<usize> { SETTINGS.iter().position(|s| s.key == key) }

#[derive(Clone, Copy)]
pub struct ToolSection {
    pub page: Page,
    pub en: &'static str,
    pub title_en: &'static str,
    pub icon: Icon,
}

pub use super::modules::TOOLS;
