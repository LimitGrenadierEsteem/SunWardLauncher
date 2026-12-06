//! Local registry of screen modules and their navigation descriptors.
//! No external module loading or executable remote actions.
use crate::{Page, theme::Icon};
use super::navigation::ToolSection;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shell { Play, Setup, Settings, Welcome, Tools, Updates }
#[derive(Clone, Copy)]
pub struct PrimarySection {
    pub page: Page, pub label: &'static str, pub icon: Icon,
    pub hint: &'static str, pub order: usize,
}
impl PrimarySection {
    pub fn selected(self, page: Page) -> bool {
        match self.page {
            Page::Setup => matches!(page, Page::Setup | Page::Welcome),
            Page::Session => is_tools(page) && page != Page::Logs,
            target => target == page,
        }
    }
}
#[derive(Clone, Copy)]
pub struct ModuleSpec {
    pub page: Page, pub key: &'static str, pub aliases: &'static [&'static str],
    pub shell: Shell, pub tool: Option<ToolSection>, pub primary: Option<PrimarySection>,
}
pub const MODULES: [ModuleSpec; 11] = [
    ModuleSpec { page: Page::Session, key: "session", aliases: &["tools"], shell: Shell::Tools, tool: Some(ToolSection { page: Page::Session, en: "Session", title_en: "Session overview", icon: Icon::Monitor }), primary: Some(PrimarySection { page: Page::Session, label: "Tools", icon: Icon::Server, hint: "Ctrl+3", order: 2 }) },
    ModuleSpec { page: Page::Verify, key: "verify", aliases: &[], shell: Shell::Tools, tool: Some(ToolSection { page: Page::Verify, en: "Files", title_en: "Game files", icon: Icon::Folder }), primary: None },
    ModuleSpec { page: Page::Saves, key: "saves", aliases: &[], shell: Shell::Tools, tool: Some(ToolSection { page: Page::Saves, en: "Saves", title_en: "Saves & backups", icon: Icon::History }), primary: None },
    ModuleSpec { page: Page::Logs, key: "logs", aliases: &[], shell: Shell::Tools, tool: Some(ToolSection { page: Page::Logs, en: "Logs", title_en: "Logs & crashes", icon: Icon::Warning }), primary: Some(PrimarySection { page: Page::Logs, label: "Logs", icon: Icon::News, hint: "Ctrl+L", order: 4 }) },
    ModuleSpec { page: Page::News, key: "news", aliases: &[], shell: Shell::Tools, tool: Some(ToolSection { page: Page::News, en: "Notes", title_en: "Progress notes", icon: Icon::News }), primary: None },
    ModuleSpec { page: Page::Links, key: "links", aliases: &[], shell: Shell::Tools, tool: Some(ToolSection { page: Page::Links, en: "Links", title_en: "Project links", icon: Icon::Info }), primary: None },
    ModuleSpec { page: Page::Play, key: "play", aliases: &[], shell: Shell::Play, tool: None, primary: Some(PrimarySection { page: Page::Play, label: "Home", icon: Icon::Play, hint: "Ctrl+1", order: 0 }) },
    ModuleSpec { page: Page::Setup, key: "setup", aliases: &[], shell: Shell::Setup, tool: None, primary: Some(PrimarySection { page: Page::Setup, label: "Setup", icon: Icon::Download, hint: "Ctrl+2", order: 1 }) },
    ModuleSpec { page: Page::Settings, key: "settings", aliases: &[], shell: Shell::Settings, tool: None, primary: Some(PrimarySection { page: Page::Settings, label: "Settings", icon: Icon::Gear, hint: "Ctrl+4", order: 3 }) },
    ModuleSpec { page: Page::Updates, key: "updates", aliases: &["releases"], shell: Shell::Updates, tool: None, primary: Some(PrimarySection { page: Page::Updates, label: "Updates", icon: Icon::Download, hint: "", order: 5 }) },
    ModuleSpec { page: Page::Welcome, key: "welcome", aliases: &[], shell: Shell::Welcome, tool: None, primary: None },
];

pub struct ModuleRegistry;
impl ModuleRegistry {
    pub fn route(key: &str) -> Option<Page> {
        MODULES.iter().find(|m| m.key == key || m.aliases.contains(&key)).map(|m| m.page)
    }
    pub fn module(page: Page) -> &'static ModuleSpec {
        MODULES.iter().find(|m| m.page == page).expect("all Page variants registered")
    }
    pub fn shell(page: Page) -> Shell { Self::module(page).shell }
}
pub fn is_tools(page: Page) -> bool { ModuleRegistry::shell(page) == Shell::Tools }

const fn tool_sections() -> [ToolSection; 6] {
    let mut result = [MODULES[0].tool.unwrap(); 6];
    let mut i = 0;
    let mut at = 0;
    while i < MODULES.len() {
        if let Some(tool) = MODULES[i].tool { result[at] = tool; at += 1; }
        i += 1;
    }
    assert!(at == result.len());
    result
}
pub const TOOLS: [ToolSection; 6] = tool_sections();
const fn primary_sections() -> [PrimarySection; 6] {
    let mut result = [MODULES[0].primary.unwrap(); 6];
    let mut i = 0;
    let mut count = 0;
    while i < MODULES.len() {
        if let Some(primary) = MODULES[i].primary { result[primary.order] = primary; count += 1; }
        i += 1;
    }
    assert!(count == result.len());
    result
}
pub const PRIMARY: [PrimarySection; 6] = primary_sections();

/// Provider subsystem inventory. Registration is descriptive, not a claim that
/// a remote service is configured or a particular runtime is compatible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceModule { Settings, Engine, Updates, Runtime, Files, Hardware, Presence, Catalog, WebApi, Account, CloudConfig, OfflineCache, Events, Design }
pub const SERVICES: &[ServiceModule] = &[
    ServiceModule::Settings, ServiceModule::Engine, ServiceModule::Updates,
    ServiceModule::Runtime, ServiceModule::Files, ServiceModule::Hardware,
    ServiceModule::Presence, ServiceModule::Catalog, ServiceModule::WebApi,
    ServiceModule::Account, ServiceModule::CloudConfig, ServiceModule::OfflineCache,
    ServiceModule::Events, ServiceModule::Design,
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_routes_and_pages_are_unique_and_primary_order_is_stable() {
        let mut keys = std::collections::BTreeSet::new();
        for (i,m) in MODULES.iter().enumerate() {
            assert!(keys.insert(m.key));
            assert!(!MODULES[..i].iter().any(|other| other.page == m.page));
            assert!(ModuleRegistry::route(m.key) == Some(m.page));
            for alias in m.aliases {
                assert!(keys.insert(*alias));
                assert!(ModuleRegistry::route(alias) == Some(m.page));
            }
        }
        assert!(ModuleRegistry::route("unknown").is_none());
        assert!(PRIMARY.map(|s| s.page) == [Page::Play, Page::Setup, Page::Session, Page::Settings, Page::Logs, Page::Updates]);
        assert!(TOOLS.map(|s| s.page) == [Page::Session, Page::Verify, Page::Saves, Page::Logs, Page::News, Page::Links]);
        assert!(PRIMARY[1].selected(Page::Welcome));
        assert!(PRIMARY[2].selected(Page::News));
        assert!(!PRIMARY[2].selected(Page::Logs));
        assert_eq!(SERVICES.len(), 14);
    }
}
