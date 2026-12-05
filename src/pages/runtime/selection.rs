use super::*;

impl Launcher {
    pub(super) fn runtime_selection(&mut self, ui: &mut Ui, w: f32, busy: bool) {
            let lang=self.config.language;
            let busy = busy || self.engine_selection_locked();
            let p = ui.painter().clone();
            let r = Self::take(ui, w, 18.);
            caption(&p, r.min, Align2::LEFT_TOP, lang.tr("Runtime","Игровой runtime"));
            let r = Self::take(ui, w, 42.);
            self.installed_engine_selector(ui, r, "runtime-settings", self.running);
            let r = Self::take(ui, w, 44.);
            let half = (w - 10.) / 2.;
            if button(ui, Rect::from_min_size(r.min, vec2(half, 44.)), "engine-registry",
                lang.tr("Manage engines", "Управление движками"), Kind::Secondary, !self.engine_selection_locked(), Some(Icon::Server)) {
                self.open_engine_picker();
            }
            if button(ui, Rect::from_min_size(pos2(r.min.x + half + 10., r.min.y), vec2(half, 44.)), "rt-pick-local",
                lang.tr("Add local EXE", "Добавить локальный EXE"), Kind::Secondary, !self.engine_selection_locked(), Some(Icon::Folder)) {
                self.pick_local_exe();
            }
            if self.local_selected() {
                let r = Self::take(ui, w, 44.);
                let field = Rect::from_min_size(r.min, vec2(w - 120., 44.));
                if text_field(ui, field, "rt-exe", &mut self.config.local_exe, "scarlett.exe", Some(Icon::Server), !busy).lost_focus() {
                    self.save();
                    self.refresh_local();
                }
                if button(ui, Rect::from_min_size(pos2(field.max.x + 10., r.center().y - CONTROL / 2.), vec2(110., CONTROL)), "rt-browse", lang.tr("Browse","Обзор"), Kind::Secondary, !busy, Some(Icon::Folder)) {
                    self.pick_local_exe();
                }
                let r = Self::take(ui, w, 18.);
                let (text, color) = if self.config.local_exe.trim().is_empty() {
                    (lang.tr("Pick the scarlett.exe of your build (its D3D12 folder must sit beside it).","Выберите scarlett.exe своей сборки (папка D3D12 рядом).").to_string(), TEXT_MUTED)
                } else if !self.local_ok() {
                    (lang.tr("That file does not exist.","Файл не существует.").to_string(), WARNING)
                } else if self.runtime.local_desc.is_empty() {
                    (lang.tr("Reading the build…","Чтение сборки…").to_string(), TEXT_MUTED)
                } else {
                    (format!("{}: {}",lang.tr("Build","Сборка"), self.runtime.local_desc), SUCCESS)
                };
                p.text(r.left_center(), Align2::LEFT_CENTER, fit(ui, &text, font(12.5, "regular"), w), font(12.5, "regular"), color);
                if self.local_ok() && crate::update::base_dir().is_some_and(|b| std::path::Path::new(self.config.local_exe.trim()).starts_with(b.join("runtime"))) {
                    let r = Self::take(ui, w, 18.);
                    p.text(r.left_center(), Align2::LEFT_CENTER, lang.tr("This file is inside the bundled runtime folder: a launcher update replaces it. Keep local builds elsewhere.","Файл внутри встроенного runtime: обновление лаунчера заменит его."), font(12.5, "regular"), WARNING);
                }
                let r = Self::take(ui, w, 18.);
                caption(&p, pos2(r.min.x, r.min.y + 4.), Align2::LEFT_TOP, lang.tr("Local build cache (SCARLETT_CACHE_DIR)","Кэш локальной сборки (SCARLETT_CACHE_DIR)"));
                let r = Self::take(ui, w, 44.);
                let field = Rect::from_min_size(r.min, vec2(w - 240., 44.));
                if text_field(ui, field, "rt-cache", &mut self.config.local_cache, "Cache folder (empty: <cache>\\local)", Some(Icon::Folder), !busy).changed() {
                    self.save();
                }
                if button(ui, Rect::from_min_size(pos2(field.max.x + 10., r.center().y - CONTROL / 2.), vec2(110., CONTROL)), "rt-cache-browse", lang.tr("Browse","Обзор"), Kind::Secondary, !busy, Some(Icon::Folder)) {
                    self.pick_local_cache();
                }
                if button(ui, Rect::from_min_size(pos2(field.max.x + 130., r.center().y - CONTROL / 2.), vec2(110., CONTROL)), "rt-cache-def", lang.tr("Default","По умолч."), Kind::Secondary, !busy, Some(Icon::Refresh)) {
                    self.config.local_cache.clear();
                    self.save();
                }
                let r = Self::take(ui, w, 18.);
                let note = format!("Runs use {} (Experimental adds -experimental).", self.scarlett_cache_base().display());
                p.text(r.left_center(), Align2::LEFT_CENTER, fit(ui, crate::i18n::catalog::tr(&note), font(12., "regular"), w), font(12., "regular"), TEXT_FAINT);
            }

            let (summary, color) = match self.capability_report() {
                Some(crate::runtime_capabilities::Report::Declared { .. }) => (lang.tr("Capabilities reported by selected runtime", "Возможности сообщены выбранным runtime"), SUCCESS),
                Some(crate::runtime_capabilities::Report::Legacy { .. }) => (lang.tr("Legacy runtime: parameter references only; support is not confirmed.", "Старый runtime: только ссылки на параметры; поддержка не подтверждена."), TEXT_MUTED),
                Some(crate::runtime_capabilities::Report::Unavailable) => (lang.tr("Capabilities unavailable; support is unknown.", "Возможности недоступны; поддержка неизвестна."), TEXT_MUTED),
                None => (lang.tr("Reading runtime capabilities…", "Чтение возможностей runtime…"), TEXT_MUTED),
            };
            ui.add(egui::Label::new(egui::RichText::new(summary).font(font(12., "regular")).color(color)).wrap());
            ui.add_space(6.);
            let r = Self::take(ui, w, 18.);
            caption(&p, r.min, Align2::LEFT_TOP, lang.tr("Preset","Базовая конфигурация"));
            for pr in presets::ALL {
                let extra = match pr {
                    presets::EXPERIMENTAL => presets::EXPERIMENTAL_ON.as_slice(),
                    presets::LOOK => presets::LOOK_ON.as_slice(),
                    _ => &[],
                };
                let keys: Vec<_> = extra.iter().map(|(key, _)| *key).collect();
                let build = self.capability_notice(&keys).map(|(label, _)| label.to_string()).unwrap_or_else(|| self.build_label());
                let meta = format!("{build} · {}",lang.preset_help(pr));
                let r = Self::take(ui, w, 64.);
                let allowed = !self.preset_selection_locked();
                let detail = fit(ui, &meta, font(12., "regular"), w - 60.);
                if ui.add_enabled_ui(allowed, |ui| choice(ui, r, ("rt-preset", pr), lang.preset_name(pr), &detail, self.config.preset == pr)).inner {
                    self.select_preset(pr);
                }
            }
            let lang = self.config.language;
            ui.add_space(10.);
            ui.horizontal(|ui| {
                ui.label(lang.tr("Interface language","Язык интерфейса"));
                let mut selected=lang;
                for language in crate::i18n::Language::ALL { ui.selectable_value(&mut selected, language, language.native_name()); }
                if selected!=lang {self.config.language=selected;crate::i18n::catalog::set_language(selected);self.save();ui.ctx().request_repaint();}
            });
    }
}
