//! Local typed data bindings. Read methods are pure; editor actions cannot be
//! constructed from catalog JSON. No generic string-to-config patch endpoint.
use crate::{Config, display, advanced_launch, launch_profiles};
use super::ui_schema::{ToggleSetting, FeatureControl, FEATURES, SHADER_TIMEOUTS};
use super::view_model::EditorViewModel;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathField { Cache, LocalExecutable, LocalCache }
#[derive(Clone, Copy)]
pub struct Binding<T> {
    pub read: fn(&EditorViewModel)->T,
    pub edit: fn(T)->Edit,
}
impl<T> Binding<T> {
    pub fn get(&self, model: &EditorViewModel)->T { (self.read)(model) }
    pub fn change(&self, value:T)->Edit { (self.edit)(value) }
}
pub const FPS: Binding<u32> = Binding { read: |c|c.display.fps_cap, edit: Edit::Fps };
pub const MODE: Binding<String> = Binding { read: |c|c.display.mode.clone(), edit: Edit::DisplayMode };
pub const RESOLUTION: Binding<String> = Binding { read: |c|c.display.resolution.clone(), edit: Edit::Resolution };
pub const MONITOR: Binding<u32> = Binding { read: |c|c.display.monitor, edit: Edit::Monitor };
pub const TIMEOUT: Binding<u64> = Binding { read: |c|c.shader_timeout, edit: Edit::ShaderTimeout };
pub const CACHE: Binding<String> = Binding { read: |c|c.cache.clone(), edit: |v| Edit::Path(PathField::Cache,v) };
pub const LOCAL_EXE: Binding<String> = Binding { read: |c|c.local_executable.clone(), edit: |v| Edit::Path(PathField::LocalExecutable,v) };
pub const LOCAL_CACHE: Binding<String> = Binding { read: |c|c.local_cache.clone(), edit: |v| Edit::Path(PathField::LocalCache,v) };

/// Only the adapter materializes this immutable editor projection. A comparison
/// avoids copying profile maps or override strings on stable frames.
pub fn matches_editor(m:&EditorViewModel,c:&Config)->bool {
    m.display==c.display && m.tuning==c.tuning && m.overrides==c.advanced_launch && m.profiles==c.launch_profiles
        && m.preset==c.preset && m.cache==c.cache_dir && m.local_executable==c.local_exe && m.local_cache==c.local_cache
        && m.shader_timeout==c.slow_secs && m.language==c.language && m.theme==c.theme
        && m.toggles==ToggleSetting::ALL.map(|s|s.get(c))
}
pub fn editor_model(c:&Config)->EditorViewModel {
    EditorViewModel{display:c.display.clone(),tuning:c.tuning.clone(),overrides:c.advanced_launch.clone(),profiles:c.launch_profiles.clone(),
        preset:c.preset.clone(),cache:c.cache_dir.clone(),local_executable:c.local_exe.clone(),local_cache:c.local_cache.clone(),
        shader_timeout:c.slow_secs,language:c.language,theme:c.theme,toggles:ToggleSetting::ALL.map(|s|s.get(c))}
}

#[derive(Clone)]
pub enum Edit {
    Toggle(ToggleSetting,bool),
    Language(crate::i18n::Language), Theme(super::theme_provider::ThemeId),
    Fps(u32), DisplayMode(String), Resolution(String), Monitor(u32),
    ShaderTimeout(u64), Path(PathField,String),
    FeatureToggle(&'static str,bool), FeatureChoice(&'static str,usize),
    Override(&'static str,Option<String>), ResetOverrides,
    SaveProfile(String), ImportProfile(String), ApplyProfile(String), DeleteProfile(String),
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Effect {
    pub changed: bool,
    pub fps: bool,
    pub cache: bool,
    pub local: bool,
    pub preset: bool,
    pub motion: bool,
    pub language: bool,
    pub theme: bool,
    pub profile_name: Option<String>,
}
#[derive(Clone, Copy)]
pub struct Constraints {
    pub engine_locked: bool,
    pub running: bool,
    pub world: bool,
    pub fsr: bool,
    pub monitor_count: usize,
}
pub fn apply(c:&mut Config, edit:Edit, limits:Constraints)->Result<Effect,String> {
    let mut effect=Effect::default();
    let locked=|| "The selected engine or operation is busy.".to_owned();
    let invalid=|| "Invalid or unavailable setting value.".to_owned();
    match edit {
        Edit::Toggle(setting,value)=>{
            if matches!(setting,ToggleSetting::RayTracing|ToggleSetting::FallbackLight|ToggleSetting::DebugView) && (limits.engine_locked || !limits.world) {return Err(locked());}
            effect.changed=setting.get(c)!=value;
            if effect.changed {setting.set(c,value);effect.motion=setting==ToggleSetting::ReducedMotion;}
        }
        Edit::Language(v)=>{effect.changed=c.language!=v;c.language=v;effect.language=effect.changed;}
        Edit::Theme(v)=>{effect.changed=c.theme!=v;c.theme=v;effect.theme=effect.changed;}
        Edit::Fps(v)=>{
            if v>1000 || (!limits.world && !matches!(v,0|30|60)){return Err(invalid());}
            effect.changed=c.display.fps_cap!=v; c.display.fps_cap=v; effect.fps=effect.changed;
        }
        Edit::DisplayMode(v)=>{
            if !display::MODES.contains(&v.as_str()){return Err(invalid());}
            effect.changed=c.display.mode!=v;c.display.mode=v;
        }
        Edit::Resolution(v)=>{
            if !v.is_empty() && !display::parse_res(&v).is_some_and(|(w,h)|w>=800&&h>=600&&w<=32768&&h<=32768){return Err(invalid());}
            effect.changed=c.display.resolution!=v;c.display.resolution=v;
        }
        Edit::Monitor(v)=>{
            if v as usize>=limits.monitor_count.max(1){return Err(invalid());}
            effect.changed=c.display.monitor!=v||!c.display.resolution.is_empty();
            c.display.monitor=v;c.display.resolution.clear();
        }
        Edit::ShaderTimeout(v)=>{
            if limits.running {return Err(locked());}
            if !SHADER_TIMEOUTS.contains(&v)||!c.skip_slow{return Err(invalid());}
            effect.changed=c.slow_secs!=v;c.slow_secs=v;
        }
        Edit::Path(field,v)=>{
            if v.len()>32768||v.chars().any(|ch|ch=='\0'||ch=='\r'||ch=='\n'){return Err(invalid());}
            if match field {PathField::Cache=>limits.running,_=>limits.engine_locked}{return Err(locked());}
            let dst=match field {PathField::Cache=>&mut c.cache_dir,PathField::LocalExecutable=>&mut c.local_exe,PathField::LocalCache=>&mut c.local_cache};
            effect.changed=*dst!=v;*dst=v;
            effect.cache=effect.changed&&field==PathField::Cache;
            effect.local=effect.changed&&field==PathField::LocalExecutable;
        }
        Edit::FeatureToggle(id,value)=>{
            let s=FEATURES.iter().find(|f|f.id==id).ok_or_else(invalid)?;
            if s.requires_fsr&&(!limits.fsr||c.tuning.upscaler!="fsr"){return Err(invalid());}
            match s.control {
                FeatureControl::Toggle{get,set}|FeatureControl::Combined{get,set,..}=>{
                    effect.changed=get(&c.tuning)!=value;
                    if effect.changed{set(&mut c.tuning,value);}
                }
                FeatureControl::Discord=>{effect.changed=c.discord!=value;c.discord=value;}
                _=>return Err(invalid()),
            }
        }
        Edit::FeatureChoice(id,index)=>{
            let (s,choice)=FEATURES.iter().find_map(|s|match s.control {
                FeatureControl::Choice(choice)|FeatureControl::Combined{choice,..} if choice.id==id=>Some((s,choice)),_=>None
            }).ok_or_else(invalid)?;
            if (s.requires_fsr&&(!limits.fsr||c.tuning.upscaler!="fsr"))||!choice.enabled(index,limits.fsr){return Err(invalid());}
            if let FeatureControl::Combined{get,..}=s.control {if !get(&c.tuning){return Err(invalid());}}
            effect.changed=(choice.selected)(&c.tuning)!=Some(index);
            if effect.changed{(choice.select)(&mut c.tuning,index);}
        }
        Edit::Override(key,value)=>{
            if limits.engine_locked{return Err(locked());}
            if advanced_launch::spec(key).is_none(){return Err(invalid());}
            match value {
                Some(v)=>{advanced_launch::validate(key,&v)?;effect.changed=c.advanced_launch.get(key)!=Some(&v);if effect.changed{c.advanced_launch.insert(key.into(),v);}}
                None=>{effect.changed=c.advanced_launch.remove(key).is_some();}
            }
        }
        Edit::ResetOverrides=>{
            if limits.engine_locked{return Err(locked());}
            effect.changed=!c.advanced_launch.is_empty();c.advanced_launch.clear();
        }
        Edit::SaveProfile(name)=>{
            if limits.engine_locked{return Err(locked());}
            let profile=launch_profiles::Profile::new(&name,&c.preset,&c.advanced_launch)?;
            let name=profile.name.clone();
            launch_profiles::insert(&mut c.launch_profiles,profile)?;
            effect.profile_name=Some(name);effect.changed=true;
        }
        Edit::ImportProfile(json)=>{
            if limits.engine_locked{return Err(locked());}
            effect.profile_name=Some(launch_profiles::import_json(&mut c.launch_profiles,&json)?);effect.changed=true;
        }
        Edit::ApplyProfile(name)=>{
            if limits.engine_locked{return Err(locked());}
            let profile=c.launch_profiles.get(&name).ok_or_else(invalid)?.clone();
            profile.validate()?;
            effect.preset=c.preset!=profile.preset;
            effect.changed=effect.preset||c.advanced_launch!=profile.overrides;
            profile.apply_to(&mut c.preset,&mut c.advanced_launch)?;
        }
        Edit::DeleteProfile(name)=>{
            if limits.engine_locked{return Err(locked());}
            effect.changed=launch_profiles::remove(&mut c.launch_profiles,&name);
        }
    }
    Ok(effect)
}
/// Validate and persist a draft before replacing live configuration. Failed
/// writes leave both the old settings and the native side-effect flags intact.
/// Profiling can apply an in-memory edit without writing the user's config.
pub fn commit_edit(
    c:&mut Config, edit:Edit, limits:Constraints,
    state:&super::settings_state::SettingsState, provider:&dyn super::SettingsProvider,
    read_only:bool,
)->Result<(Effect,Option<super::settings_state::ConfigChanged>),String>{
    let mut draft=c.clone();
    let effect=apply(&mut draft,edit,limits)?;
    if !effect.changed{return Ok((effect,None));}
    let event=if read_only{None}else{state.commit(provider,&draft)?};
    *c=draft;
    Ok((effect,event))
}

#[cfg(test)]
mod tests{
    use super::*;
    fn limits()->Constraints{Constraints{engine_locked:false,running:false,world:true,fsr:false,monitor_count:2}}
    #[test]fn typed_edits_validate_before_mutation(){
        let mut c=Config::default();
        let before=serde_json::to_value(&c).unwrap();
        for edit in [Edit::Fps(1001),Edit::Monitor(3),Edit::DisplayMode("bad".into()),Edit::FeatureChoice("ft-up",3),Edit::Override("SCARLETT_COPY_MODE",Some("invalid".into()))]{
            assert!(apply(&mut c,edit,limits()).is_err());
            assert_eq!(serde_json::to_value(&c).unwrap(),before);
        }
        assert!(apply(&mut c,FPS.change(144),limits()).unwrap().fps);
        assert_eq!(FPS.get(&editor_model(&c)),144);
        assert!(!apply(&mut c,FPS.change(144),limits()).unwrap().changed);
    }
    #[test]fn failed_persistence_keeps_live_state_and_revision_unchanged(){
        struct Failing;
        impl super::super::SettingsProvider for Failing{
            fn location(&self)->&std::path::Path{std::path::Path::new("memory")}
            fn load(&self)->Config{Config::default()}
            fn save(&self,_:&Config)->Result<(),String>{Err("injected write failure".into())}
        }
        let mut c=Config::default();
        let state=super::super::settings_state::SettingsState::new(&c);
        let before=serde_json::to_value(&c).unwrap();
        assert!(commit_edit(&mut c,FPS.change(144),limits(),&state,&Failing,false).is_err());
        assert_eq!(serde_json::to_value(&c).unwrap(),before);
        assert_eq!(state.revision(),0);
        let (effect,event)=commit_edit(&mut c,FPS.change(144),limits(),&state,&Failing,true).unwrap();
        assert!(effect.fps&&event.is_none());
        assert_eq!(c.display.fps_cap,144);
        assert_eq!(state.revision(),0);
    }
    #[test]fn editor_projection_tracks_changes_without_exposing_live_mutation(){
        let mut c=Config::default();
        let m=editor_model(&c);
        assert!(matches_editor(&m,&c));
        c.display.fps_cap=120;
        assert!(!matches_editor(&m,&c));
        assert_eq!(FPS.get(&m),0);
        assert_eq!(FPS.get(&editor_model(&c)),120);
    }
    #[test]fn profiles_and_paths_preserve_existing_guardrails(){
        let mut c=Config::default();
        let mut busy=limits();busy.engine_locked=true;
        assert!(apply(&mut c,LOCAL_EXE.change("local.exe".into()),busy).is_err());
        assert!(apply(&mut c,Edit::SaveProfile("A".into()),busy).is_err());
        assert_eq!(apply(&mut c,Edit::SaveProfile("A".into()),limits()).unwrap().profile_name.as_deref(),Some("A"));
        assert!(apply(&mut c,Edit::SaveProfile("A".into()),limits()).is_err());
        assert!(apply(&mut c,Edit::Override("SCARLETT_COPY_MODE",Some("plain".into())),limits()).unwrap().changed);
        assert!(apply(&mut c,Edit::ApplyProfile("A".into()),limits()).unwrap().changed);
        assert!(c.advanced_launch.is_empty());
    }
}
