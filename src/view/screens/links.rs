//! Pure collection renderer. The native command handler resolves the current
//! validated catalog link when an actual user click occurs.
use crate::{theme::*,providers::catalog::{LinkKind,ProjectCatalog}};
use eframe::egui::{pos2,Rect,Ui};
pub(in crate::view) fn list(ui:&mut Ui,area:Rect,catalog:&ProjectCatalog,emit:&mut impl FnMut(String))->f32{
    let mut y=area.top();
    for entry in &catalog.links{
        let icon=match entry.kind{LinkKind::Repository=>Icon::News,LinkKind::Community=>Icon::Discord,LinkKind::Website=>Icon::Info};
        let r=Rect::from_min_max(pos2(area.left(),y),pos2(area.right(),y+58.));
        if section_row(ui,r,("catalog-link",&entry.id),icon,crate::i18n::catalog::tr(&entry.title),
            crate::i18n::catalog::tr(&entry.description),Status{text:"Open",color:None},true){emit(entry.id.clone());}
        y+=68.;
    }
    y
}
