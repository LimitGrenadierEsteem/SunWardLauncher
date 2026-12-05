//! Opt-in preference projection. Never serialize the complete launcher Config.
use super::api::WebError;
use crate::{Config, i18n::Language};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CloudLanguage { En, Ru, Fr, Es }
impl From<Language> for CloudLanguage {
    fn from(v: Language) -> Self {
        match v { Language::En => Self::En, Language::Ru => Self::Ru, Language::Fr => Self::Fr, Language::Es => Self::Es }
    }
}
impl From<CloudLanguage> for Language {
    fn from(v: CloudLanguage) -> Self {
        match v { CloudLanguage::En => Self::En, CloudLanguage::Ru => Self::Ru, CloudLanguage::Fr => Self::Fr, CloudLanguage::Es => Self::Es }
    }
}
/// Deliberately small allowlist. Paths, engine/runtime flags, profiles, saves,
/// diagnostics, presence and update preferences are not in the cloud model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloudPreferences {
    pub language: CloudLanguage,
    pub reduced_motion: bool,
}
impl CloudPreferences {
    pub fn from_local(config: &Config) -> Self {
        Self { language: config.language.into(), reduced_motion: config.reduced_motion }
    }
}

/// Internal contract, not a promised wire format or server endpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudSnapshot {
    pub revision: String,
    pub preferences: CloudPreferences,
}
pub trait CloudConfigProvider: Send + Sync {
    fn pull(&self) -> Result<Option<CloudSnapshot>, WebError>;
    /// Future adapter must use conditional writes and reject stale revisions.
    fn push(&self, expected_revision: Option<&str>, preferences: CloudPreferences) -> Result<CloudSnapshot, WebError>;
}
pub struct OfflineCloudConfig;
impl CloudConfigProvider for OfflineCloudConfig {
    fn pull(&self) -> Result<Option<CloudSnapshot>, WebError> { Err(WebError::Disabled) }
    fn push(&self, _: Option<&str>, _: CloudPreferences) -> Result<CloudSnapshot, WebError> { Err(WebError::Disabled) }
}

/// Three-way merge of allowed fields. No implicit last-writer-wins.
/// Without a common base, only identical local/remote snapshots can merge.
fn merge<T: Copy + Eq>(local: T, base: Option<T>, remote: T) -> Result<T, WebError> {
    if local == remote || base == Some(remote) { Ok(local) }
    else if base == Some(local) { Ok(remote) }
    else { Err(WebError::Conflict) }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreferencePlan {
    observed_local: CloudPreferences,
    proposed: CloudPreferences,
}
impl PreferencePlan {
    pub fn preview(local: &Config, base: Option<CloudPreferences>, remote: CloudPreferences) -> Result<Self, WebError> {
        let local = CloudPreferences::from_local(local);
        let proposed = CloudPreferences {
            language: merge(local.language, base.map(|v| v.language), remote.language)?,
            reduced_motion: merge(local.reduced_motion, base.map(|v| v.reduced_motion), remote.reduced_motion)?,
        };
        Ok(Self { observed_local: local, proposed })
    }
    pub fn proposed(&self) -> CloudPreferences { self.proposed }

    /// The future controller must request consent and commit via SettingsState.
    /// No persistence, network call, or launch-side effect occurs here.
    pub fn apply_confirmed(&self, local: &mut Config, confirmed: bool) -> Result<(), WebError> {
        if !confirmed { return Err(WebError::ConsentRequired); }
        if CloudPreferences::from_local(local) != self.observed_local { return Err(WebError::LocalChanged); }
        local.language = self.proposed.language.into();
        local.reduced_motion = self.proposed.reduced_motion;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projection_contains_only_two_explicit_fields_and_rejects_unknowns() {
        let mut c = Config::default();
        c.game_path = "private path".into();
        c.player_name = "private name".into();
        let dto = CloudPreferences::from_local(&c);
        let v = serde_json::to_value(dto).unwrap();
        assert_eq!(v.as_object().unwrap().len(), 2);
        assert!(v.get("game_path").is_none());
        assert!(serde_json::from_str::<CloudPreferences>(r#"{"language":"en","reduced_motion":false,"game_path":"remote"}"#).is_err());
        assert!(serde_json::from_str::<CloudPreferences>(r#"{"language":"unknown","reduced_motion":false}"#).is_err());
    }
    #[test]
    fn merge_requires_consent_and_preserves_every_other_field() {
        let mut c = Config::default();
        c.game_path = "local path".into();
        let base = CloudPreferences::from_local(&c);
        c.reduced_motion = !base.reduced_motion;
        let remote = CloudPreferences { language: CloudLanguage::Ru, ..base };
        let plan = PreferencePlan::preview(&c, Some(base), remote).unwrap();
        assert_eq!(plan.proposed(), CloudPreferences { language: CloudLanguage::Ru, reduced_motion: !base.reduced_motion });
        let mut expected = c.clone();
        assert_eq!(plan.apply_confirmed(&mut c, false), Err(WebError::ConsentRequired));
        expected.language = Language::Ru;
        plan.apply_confirmed(&mut c, true).unwrap();
        assert_eq!(serde_json::to_value(&c).unwrap(), serde_json::to_value(&expected).unwrap());
    }
    #[test]
    fn conflict_and_stale_preview_are_rejected() {
        let mut c = Config::default();
        let base = CloudPreferences::from_local(&c);
        c.language = Language::Fr;
        let remote = CloudPreferences { language: CloudLanguage::Ru, ..base };
        assert_eq!(PreferencePlan::preview(&c, Some(base), remote), Err(WebError::Conflict));
        assert_eq!(PreferencePlan::preview(&c, None, remote), Err(WebError::Conflict));
        let plan = PreferencePlan::preview(&c, Some(base), base).unwrap();
        c.language = Language::Es;
        assert_eq!(plan.apply_confirmed(&mut c, true), Err(WebError::LocalChanged));
    }
    #[test]
    fn offline_never_uploads_or_downloads() {
        let provider = OfflineCloudConfig;
        assert_eq!(provider.pull(), Err(WebError::Disabled));
        assert_eq!(provider.push(None, CloudPreferences::from_local(&Config::default())), Err(WebError::Disabled));
    }
}
