//! Local presentation schemas. Each descriptor selects a trusted renderer,
//! not a script, callback from a service, or arbitrary data-driven command.
use crate::Page;
use super::modules::{ModuleRegistry,Shell};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Renderer { Home, Setup, Welcome, Settings, Session, Files, Saves, Logs, News, Links, Updates }
#[derive(Clone,Copy,PartialEq,Eq)]
pub enum ScrollPolicy { Home, Outer, Pane, List }
#[derive(Clone,Copy)]
pub struct ScreenSchema {
    pub page: Page, pub renderer: Renderer, pub title: &'static str,
    pub max_width: f32, pub scroll: ScrollPolicy,
}
pub const SCREENS: &[ScreenSchema]=&[
    ScreenSchema{page:Page::Play,renderer:Renderer::Home,title:"",max_width:1040.,scroll:ScrollPolicy::Home},
    ScreenSchema{page:Page::Setup,renderer:Renderer::Setup,title:"Setup",max_width:1040.,scroll:ScrollPolicy::Outer},
    ScreenSchema{page:Page::Welcome,renderer:Renderer::Welcome,title:"Welcome to Sunward",max_width:1040.,scroll:ScrollPolicy::Outer},
    ScreenSchema{page:Page::Settings,renderer:Renderer::Settings,title:"Settings",max_width:1080.,scroll:ScrollPolicy::Pane},
    ScreenSchema{page:Page::Session,renderer:Renderer::Session,title:"Session overview",max_width:1080.,scroll:ScrollPolicy::Pane},
    ScreenSchema{page:Page::Verify,renderer:Renderer::Files,title:"Game files",max_width:1080.,scroll:ScrollPolicy::List},
    ScreenSchema{page:Page::Saves,renderer:Renderer::Saves,title:"Saves",max_width:1080.,scroll:ScrollPolicy::List},
    ScreenSchema{page:Page::Logs,renderer:Renderer::Logs,title:"Logs & crashes",max_width:1080.,scroll:ScrollPolicy::List},
    ScreenSchema{page:Page::News,renderer:Renderer::News,title:"Progress notes",max_width:1080.,scroll:ScrollPolicy::List},
    ScreenSchema{page:Page::Links,renderer:Renderer::Links,title:"Project links",max_width:1080.,scroll:ScrollPolicy::Pane},
    ScreenSchema{page:Page::Updates,renderer:Renderer::Updates,title:"Updates",max_width:1080.,scroll:ScrollPolicy::Pane},
];
pub fn screen(page:Page)->&'static ScreenSchema {
    SCREENS.iter().find(|s|s.page==page).expect("all native pages registered")
}
impl ScreenSchema {
    pub fn shell(&self)->Shell {ModuleRegistry::shell(self.page)}
    pub fn home(&self)->bool {self.scroll==ScrollPolicy::Home}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum SettingsRenderer { Game, Display, Options, About, Runtime, Features }
#[derive(Clone,Copy)]
pub struct SettingsSchema { pub key:&'static str,pub renderer:SettingsRenderer }
pub const SETTINGS_SCHEMAS:[SettingsSchema;6]=[
    SettingsSchema{key:"game",renderer:SettingsRenderer::Game},
    SettingsSchema{key:"display",renderer:SettingsRenderer::Display},
    SettingsSchema{key:"options",renderer:SettingsRenderer::Options},
    SettingsSchema{key:"about",renderer:SettingsRenderer::About},
    SettingsSchema{key:"runtime",renderer:SettingsRenderer::Runtime},
    SettingsSchema{key:"features",renderer:SettingsRenderer::Features},
];
pub fn settings(index:usize)->SettingsSchema {SETTINGS_SCHEMAS.get(index).copied().unwrap_or(SETTINGS_SCHEMAS[3])}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn all_native_routes_and_settings_have_schema(){
        assert_eq!(SCREENS.len(),super::super::modules::MODULES.len());
        for m in super::super::modules::MODULES {
            assert_eq!(SCREENS.iter().filter(|s|s.page==m.page).count(),1);
            assert!(screen(m.page).shell()==m.shell);
        }
        for (i,s) in super::super::navigation::SETTINGS.iter().enumerate(){assert_eq!(settings(i).key,s.key);}
        assert_eq!(settings(999).renderer,SettingsRenderer::About);
    }
}
