//! Capability queries used by local consumers. Never infer engine support from
//! the launcher version or assume configured web transport means signed in.
use crate::{Launcher, runtime_capabilities::{Report, Support}};
use super::{Providers, modules::ServiceModule, web::account::AccountState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceAvailability { Local, Disabled, Configured, SignedIn, Unknown }

pub struct CapabilityRegistry;
impl CapabilityRegistry {
    pub fn service(providers: &Providers, module: ServiceModule) -> ServiceAvailability {
        use ServiceAvailability::*;
        use ServiceModule::*;
        match module {
            WebApi => if providers.web.api.configured() { Configured } else { Disabled },
            Account => match providers.web.account.snapshot() {
                AccountState::Unavailable => Disabled,
                AccountState::SignedOut => Configured,
                AccountState::SignedIn(_) => SignedIn,
            },
            // Cloud has no live enablement contract yet; never mark it as ready
            // merely because an HTTP transport has been configured.
            CloudConfig => if providers.web.api.configured() { Unknown } else { Disabled },
            OfflineCache => if providers.web.api.configured() { Local } else { Disabled },
            Settings | Engine | Updates | Runtime | Files | Hardware | Presence | Catalog | Events | Design => Local,
        }
    }
    pub fn engine_ready(launcher: &Launcher) -> bool { launcher.engine_ready() }
    pub fn switch_support(report: Option<&Report>, keys: &[&str]) -> Support {
        report.map_or(Support::Unknown, |r| r.group(keys))
    }
    pub fn fsr_available(launcher: &Launcher) -> bool {
        launcher.providers.files.fsr_available(&launcher.scarlett_dir(), std::path::Path::new(&launcher.config.game_path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_web_capabilities_are_not_advertised_as_available() {
        let p = Providers::local(true);
        assert_eq!(CapabilityRegistry::service(&p,ServiceModule::WebApi),ServiceAvailability::Disabled);
        assert_eq!(CapabilityRegistry::service(&p,ServiceModule::Account),ServiceAvailability::Disabled);
        assert_eq!(CapabilityRegistry::service(&p,ServiceModule::CloudConfig),ServiceAvailability::Disabled);
        assert_eq!(CapabilityRegistry::service(&p,ServiceModule::Catalog),ServiceAvailability::Local);
    }
    #[test]
    fn runtime_evidence_distinguishes_unsupported_unknown_and_supported() {
        use std::collections::BTreeMap;
        let r = Report::Declared { version: "test".into(), switches: BTreeMap::from([
            ("SCARLETT_A".into(), true), ("SCARLETT_B".into(), false)
        ]) };
        assert_eq!(CapabilityRegistry::switch_support(None,&["SCARLETT_A"]),Support::Unknown);
        assert_eq!(CapabilityRegistry::switch_support(Some(&r),&["SCARLETT_A"]),Support::Supported);
        assert_eq!(CapabilityRegistry::switch_support(Some(&r),&["SCARLETT_A","SCARLETT_B"]),Support::Unsupported);
        assert_eq!(CapabilityRegistry::switch_support(Some(&r),&["SCARLETT_C"]),Support::Unknown);
    }
}
