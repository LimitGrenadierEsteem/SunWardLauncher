use super::*;

impl Launcher {
    /// The home and session pages use the same named values, never a
    /// positional index that can drift when a preset is added.
    pub(crate) fn preset_selector(&mut self,ui:&mut Ui,rect:Rect,id:&str){
        let model=self.preset_view_model();
        if let Some(preset)=crate::view::draw_preset_selector(ui,rect,id,&model){
            self.dispatch(crate::providers::commands::Command::SelectPreset(preset));
        }
    }

    // ------------------------------------------------------------------ settings: runtime

    pub(crate) fn settings_runtime(&mut self,ui:&mut Ui,area:Rect,sections:&[crate::providers::presentation::RuntimeSection]){
        self.scrolled(ui, area, "rt-scroll", |me, ui, width| {
            let width = width.min(660.);
            let busy = me.engine_selection_locked();
            use crate::providers::presentation::RuntimeSection::*;
            for section in sections{
                match section{
                    Selection=>{
                        let title=me.config.language.tr("Runtime selection","Выбор runtime");
                        vice_section(ui,"runtime-selection",title,"",true,false,true,|ui|me.runtime_selection(ui,width,busy));
                    }
                    Profiles=>{let model=me.editor_view_model();crate::launch_profiles::ui(model,ui,busy,|edit|me.dispatch_edit(edit));}
                    Performance=>crate::performance_profiler::ui(me,ui),
                    Advanced=>me.advanced_launch_panel(ui,width,busy),
                }
            }
        });
    }
}

mod advanced;
mod selection;
