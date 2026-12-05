//! Versioned portable performance profiles. No paths, credentials or arbitrary environment.
use crate::advanced_launch::{self,Overrides};
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};

pub type Profiles=BTreeMap<String,Profile>;
pub const MAX_BYTES:usize=65536;
pub const MAX_PROFILES:usize=32;

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub schema:u32,
    pub name:String,
    pub preset:String,
    pub overrides:Overrides,
}
impl Profile {
    pub fn new(name:&str,preset:&str,overrides:&Overrides)->Result<Self,String>{
        let p=Self{schema:1,name:name.trim().into(),preset:preset.into(),overrides:overrides.clone()};
        p.validate()?;
        Ok(p)
    }
    pub fn validate(&self)->Result<(),String>{
        if self.schema!=1 {return Err(crate::i18n::catalog::tr("profile.schema").to_owned());}
        if self.name.is_empty() || self.name.trim()!=self.name || self.name.chars().count()>64 || self.name.chars().any(char::is_control) {
            return Err(crate::i18n::catalog::tr("profile.name").to_owned());
        }
        if !crate::presets::ALL.contains(&self.preset.as_str()) {return Err(crate::i18n::catalog::tr("profile.preset").to_owned());}
        for (k,v) in &self.overrides {advanced_launch::validate(k,v)?;}
        Ok(())
    }
    pub fn parse(s:&str)->Result<Self,String>{
        if s.len()>MAX_BYTES {return Err(crate::i18n::catalog::tr("profile.size").to_owned());}
        let p:Self=serde_json::from_str(s).map_err(|e|crate::i18n::catalog::message("profile.json_error",&[("error",&e.to_string())]))?;
        p.validate()?;
        Ok(p)
    }
    pub fn json(&self)->Result<String,String>{
        self.validate()?;
        serde_json::to_string_pretty(self).map_err(|e|e.to_string())
    }

    /// Apply a validated profile to the next-launch configuration.
    pub fn apply_to(&self, preset: &mut String, overrides: &mut Overrides) -> Result<(), String> {
        self.validate()?;
        preset.clone_from(&self.preset);
        overrides.clone_from(&self.overrides);
        Ok(())
    }
}
pub fn insert(profiles:&mut Profiles,p:Profile)->Result<(),String>{
    p.validate()?;
    if profiles.contains_key(&p.name) {return Err(crate::i18n::catalog::tr("profile.duplicate").to_owned());}
    if profiles.len()>=MAX_PROFILES {return Err(crate::i18n::catalog::tr("profile.limit").to_owned());}
    profiles.insert(p.name.clone(),p);
    Ok(())
}

/// Import one versioned JSON profile without mutating the collection on failure.
pub fn import_json(profiles: &mut Profiles, json: &str) -> Result<String, String> {
    let profile = Profile::parse(json)?;
    let name = profile.name.clone();
    insert(profiles, profile)?;
    Ok(name)
}

/// Remove a profile by its exact stored name.
pub fn remove(profiles: &mut Profiles, name: &str) -> bool {
    profiles.remove(name).is_some()
}

/// Compares *explicit* overrides only; absent values follow each preset/runtime.
#[cfg(test)]
pub fn differences(a: &Profile, b: &Profile) -> Vec<(String, Option<String>, Option<String>)> {
    differences_between(&a.overrides, &b.overrides)
}

/// Compare explicit overrides without constructing temporary Profile values.
pub fn differences_between(
    a: &Overrides,
    b: &Overrides,
) -> Vec<(String, Option<String>, Option<String>)> {
    let keys: BTreeSet<_> = a.keys().chain(b.keys()).collect();
    keys.into_iter().filter_map(|key| {
        let left = a.get(key);
        let right = b.get(key);
        (left != right).then(|| (key.clone(), left.cloned(), right.cloned()))
    }).collect()
}
#[derive(Clone,Default)]
struct Editor {
    name:String,
    selected:String,
    compare:String,
    json:String,
    status:String,
    error:bool,
}

#[path = "launch_profiles/ui.rs"]
mod ui;
pub use ui::ui;

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn critical_path_profiles_import_and_isolate_three_switches(){
        let a=Profile::parse(include_str!("../launch-profiles/v11-critical-path-control.json")).unwrap();
        let b=Profile::parse(include_str!("../launch-profiles/v11-critical-path-candidate.json")).unwrap();
        assert_eq!(a.preset,b.preset);
        assert_eq!(differences(&a,&b),vec![
            ("SCARLETT_SMALL_COPY".into(),Some("0".into()),Some("1024".into())),
            ("SCARLETT_WRITEWATCH_REFUSED_CACHE".into(),Some("0".into()),Some("1".into())),
            ("SCARLETT_WRITEWATCH_SINGLE_PASS".into(),Some("0".into()),Some("1".into())),
        ]);
    }
    #[test] fn roundtrip_and_comparison(){
        let a=Profile::new("Control","stable",&Overrides::new()).unwrap();
        let b=Profile::new("Candidate","stable",&Overrides::from([("SCARLETT_COPYBACK_SCRATCH".into(),"1".into())])).unwrap();
        assert_eq!(Profile::parse(&b.json().unwrap()).unwrap(),b);
        assert_eq!(differences(&a,&b),vec![("SCARLETT_COPYBACK_SCRATCH".into(),None,Some("1".into()))]);
        assert!(differences(&a,&a).is_empty());
    }
    #[test] fn invalid_import_does_not_mutate(){
        let mut saved=Profiles::new();
        let a=Profile::new("A","stable",&Overrides::new()).unwrap();
        insert(&mut saved,a.clone()).unwrap();
        assert!(insert(&mut saved,a).is_err());
        for s in [
            r#"{"schema":2,"name":"x","preset":"stable","overrides":{}}"#,
            r#"{"schema":1,"name":"x","preset":"stable","overrides":{"PATH":"bad"}}"#,
            r#"{"schema":1,"name":"x","preset":"stable","overrides":{"SCARLETT_COPYBACK_SCRATCH":"yes"}}"#,
            r#"{"schema":1,"name":"x","preset":"stable","overrides":{},"executable":"bad"}"#,
        ] {assert!(Profile::parse(s).is_err());}
        assert!(Profile::parse(&" ".repeat(MAX_BYTES+1)).is_err());
        assert_eq!(saved.len(),1);
    }

    #[test]
    fn apply_is_validated_and_updates_only_launch_fields() {
        let source = Overrides::from([("SCARLETT_COPYBACK_SCRATCH".into(), "1".into())]);
        let profile = Profile::new("Candidate", "experimental", &source).unwrap();
        let mut preset = "stable".to_owned();
        let mut overrides = Overrides::new();
        profile.apply_to(&mut preset, &mut overrides).unwrap();
        assert_eq!(preset, "experimental");
        assert_eq!(overrides, source);

        let mut invalid = profile.clone();
        invalid.preset = "unknown-preset".into();
        let before_preset = preset.clone();
        let before_overrides = overrides.clone();
        assert!(invalid.apply_to(&mut preset, &mut overrides).is_err());
        assert_eq!(preset, before_preset);
        assert_eq!(overrides, before_overrides);
    }

    #[test]
    fn import_export_delete_and_config_roundtrip() {
        let profile = Profile::new("Vice City", "stable", &Overrides::new()).unwrap();
        let json = profile.json().unwrap();
        let mut profiles = Profiles::new();
        assert_eq!(import_json(&mut profiles, &json).unwrap(), "Vice City");
        assert!(import_json(&mut profiles, &json).is_err());
        assert_eq!(profiles.len(), 1);
        assert!(remove(&mut profiles, "Vice City"));
        assert!(!remove(&mut profiles, "Vice City"));
        assert!(profiles.is_empty());

        let mut config = crate::Config::default();
        insert(&mut config.launch_profiles, profile.clone()).unwrap();
        let encoded = serde_json::to_vec(&config).unwrap();
        let decoded: crate::Config = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(decoded.launch_profiles.get("Vice City"), Some(&profile));
    }
}
