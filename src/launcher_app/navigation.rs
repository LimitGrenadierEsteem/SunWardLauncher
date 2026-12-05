use super::*;

impl Launcher {
    pub fn go(&mut self, page: Page) {
        if self.page != page {
            if page == Page::Settings {
                self.settings_return = self.page;
            }
            self.dd = None;
            self.settings_search.clear();
            if crate::providers::modules::is_tools(page) && page != Page::Logs {
                self.tools_return = page;
            }
            self.page = page;
            self.page_at = Instant::now();
        }
    }

    pub(crate) fn open_primary_page(&mut self, page: Page) {
        if page == Page::Session {
            if !crate::providers::modules::is_tools(self.page) || self.page == Page::Logs {
                let target = if self.tools_return == Page::Logs {
                    Page::Session
                } else {
                    self.tools_return
                };
                self.go(target);
            }
        } else {
            self.go(page);
        }
    }

    pub(crate) fn select_settings_tab(&mut self, tab: usize) {
        if tab >= crate::providers::navigation::SETTINGS.len() {
            return;
        }
        self.settings_tab = tab;
        self.settings_search.clear();
        self.dd = None;
    }

    pub(crate) fn preset_selection_locked(&self) -> bool {
        self.engine_selection_locked()
            || self.verify_busy
            || self.folder_busy
            || !self.world_selected()
    }

    pub(crate) fn select_preset(&mut self, preset: &str) -> bool {
        if self.preset_selection_locked()
            || !presets::ALL.contains(&preset)
            || self.config.preset == preset
        {
            return false;
        }
        self.config.preset = preset.to_owned();
        self.invalidate_save_listing();
        self.save();
        true
    }

}
