//! Native component registry: stable identifiers and shared renderer adapters.
//! Consumers supply state and typed local commands, not executable schemas.
use crate::theme::{self, Icon, Kind};
use eframe::egui::{self, Rect, Ui};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ComponentKind { Action, Toggle, Segments, Field, Card, SettingRow, Tree }
#[derive(Clone, Copy)]
pub struct ComponentSpec { pub id: &'static str, pub kind: ComponentKind, pub interactive: bool }
pub const COMPONENTS: &[ComponentSpec] = &[
    ComponentSpec { id: "action", kind: ComponentKind::Action, interactive: true },
    ComponentSpec { id: "toggle", kind: ComponentKind::Toggle, interactive: true },
    ComponentSpec { id: "segments", kind: ComponentKind::Segments, interactive: true },
    ComponentSpec { id: "field", kind: ComponentKind::Field, interactive: true },
    ComponentSpec { id: "card", kind: ComponentKind::Card, interactive: false },
    ComponentSpec { id: "setting-row", kind: ComponentKind::SettingRow, interactive: false },
    ComponentSpec { id: "tree", kind: ComponentKind::Tree, interactive: true },
];
pub struct ComponentRegistry;
impl ComponentRegistry {
    pub(crate) fn disclosure(ui:&mut Ui,rect:Rect,id:egui::Id,row:theme::tree::TreeRow<'_>,default_open:bool)->theme::tree::Disclosure{
        debug_assert!(Self::spec(ComponentKind::Tree).interactive);
        theme::tree::branch(ui,rect,id,row,default_open)
    }

    pub fn spec(kind: ComponentKind) -> &'static ComponentSpec {
        COMPONENTS.iter().find(|s| s.kind==kind).expect("native component registered")
    }
    pub fn toggle(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, value: &mut bool, enabled: bool) -> bool {
        debug_assert!(Self::spec(ComponentKind::Toggle).interactive);
        theme::switch_enabled(ui,rect,id,value,enabled)
    }
    pub fn action(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, label: &str, tone: Kind, enabled: bool, icon: Option<Icon>) -> bool {
        debug_assert!(Self::spec(ComponentKind::Action).interactive);
        theme::button(ui,rect,id,label,tone,enabled,icon)
    }
    pub fn field(ui: &mut Ui, rect: Rect, id: impl std::hash::Hash, value: &mut String, label: &str, icon: Option<Icon>, enabled: bool) -> egui::Response {
        debug_assert!(Self::spec(ComponentKind::Field).interactive);
        theme::text_field(ui,rect,id,value,label,icon,enabled)
    }
    pub fn card(p: &egui::Painter, rect: Rect, edge: egui::Color32) {
        debug_assert!(!Self::spec(ComponentKind::Card).interactive);
        theme::card(p,rect,edge)
    }
    pub fn setting_row(ui: &Ui, rect: Rect, id: impl std::hash::Hash, title: &str, detail: &str, width: f32, help: Option<&str>) {
        debug_assert!(!Self::spec(ComponentKind::SettingRow).interactive);
        theme::setting_row(ui,rect,id,title,detail,width,help)
    }
    pub fn segments(ui: &mut Ui, right: egui::Pos2, id: impl std::hash::Hash, labels: &[&str], selected: Option<usize>, enabled: &[bool], style: theme::SegmentStyle) -> Option<usize> {
        debug_assert!(Self::spec(ComponentKind::Segments).interactive);
        theme::segmented(ui,right,id,labels,selected,enabled,style)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn component_ids_are_unique_and_passive_components_are_not_actions() {
        let mut ids=std::collections::BTreeSet::new();
        for c in COMPONENTS { assert!(ids.insert(c.id)); assert_eq!(SelfTest::interactive(c.kind),c.interactive); }
        assert_eq!(COMPONENTS.len(),7);
    }
    struct SelfTest;
    impl SelfTest { fn interactive(kind: ComponentKind)->bool { !matches!(kind,ComponentKind::Card|ComponentKind::SettingRow) } }
}
