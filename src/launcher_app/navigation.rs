use super::*;

impl Launcher {
    pub fn go(&mut self, page: Page) {
        if self.page != page {
            if page == Page::Settings {
                self.settings_return = self.page;
            }
            self.dd = None;
            self.settings_search.clear();
            if crate::view::is_tools_page(page) && page != Page::Logs {
                self.tools_return = page;
            }
            self.page = page;
            self.page_at = Instant::now();
        }
    }
}
