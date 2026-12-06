//! Engine selection is explicit. Browsing/installing never changes the active engine.
use crate::theme::{engine_controls as gta, font};
use crate::{
    engine, engine_manager as manager, engine_registry as registry, Launcher, Message, RunKind,
    BUNDLED, LOCAL,
};
use eframe::egui::{self, RichText};
use std::collections::BTreeMap;

mod catalog;
mod installed;
mod modal;
mod selection;
mod updates;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    #[default]
    Bundled,
    Classic,
    Local,
    Managed(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Tab {
    #[default]
    Installed,
    Discover,
    Direct,
}

#[derive(Default)]
pub struct Picker {
    services: crate::providers::EngineServices,
    pub open: bool,
    pub installing: bool,
    pub installed: Vec<manager::Installed>,
    choice: Choice,
    repo: String,
    custom_repo: String,
    query: String,
    zip_only: bool,
    // Only successful repository lookups are eligible for search results.
    metadata: BTreeMap<String, registry::Metadata>,
    catalog_cache: std::cell::RefCell<catalog::CatalogCache>,
    lookup_errors: BTreeMap<String, registry::LookupError>,
    catalog_started: bool,
    requested_repo: Option<String>,
    pending: usize,
    asset: usize,
    checksum: String,
    direct: String,
    direct_hash: String,
    note: String,
    acknowledge: bool,
    tab: Tab,
    download_bytes: Option<(u64, u64)>,
}

impl Picker {
    pub fn new(services: crate::providers::EngineServices) -> Self {
        Self {
            installed: services.installed(),
            services,
            ..Default::default()
        }
    }

    pub fn screenshot_waits_for_metadata(&self) -> bool {
        self.open && self.tab == Tab::Discover && self.pending > 0
    }

    pub(crate) fn refresh_installed(&mut self) {
        self.installed = self.services.installed();
    }

    fn installed_for_asset(&self, asset: &manager::Asset) -> Option<&manager::Installed> {
        manager::matching_install(&self.installed, asset, &self.services.root())
    }

    pub fn progress(&mut self, got: u64, total: u64) {
        self.download_bytes = Some((got, total));
        self.note = if total > 0 && got >= total {
            format!("Verifying and installing {}…", crate::game::human(got))
        } else if total > 0 {
            format!(
                "Downloading: {} / {}",
                crate::game::human(got),
                crate::game::human(total)
            )
        } else {
            format!("Downloading: {}", crate::game::human(got))
        };
    }

    pub fn finished(&mut self, result: Result<manager::Installed, String>) {
        self.installing = false;
        self.download_bytes = None;
        match result {
            Ok(entry) => {
                self.choice = Choice::Managed(entry.id.clone());
                self.tab = Tab::Installed;
                self.acknowledge = false;
                self.note = format!("Installed {}. Select and confirm to use it.", entry.label());
                self.refresh_installed();
            }
            Err(e) => self.note = format!("Installation failed: {e}"),
        }
    }
}

#[derive(Default)]
struct PickerActions {
    load: Option<String>,
    load_all: bool,
    install: Option<(manager::Asset, String)>,
    confirm: bool,
    close: bool,
    browse_local: bool,
    select_installed: Option<String>,
    forget_source: Option<String>,
}
