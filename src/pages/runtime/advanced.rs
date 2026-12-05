use super::*;

static CLI_OVERRIDES: std::sync::OnceLock<Result<crate::advanced_launch::Overrides, String>> = std::sync::OnceLock::new();
static EXPAND_ADVANCED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

struct OptionMetadata {
    key_lower: String,
    title: &'static str,
    help: &'static str,
    title_lower: String,
    help_lower: String,
    labels: Vec<String>,
}

static OPTION_METADATA: std::sync::OnceLock<[Vec<OptionMetadata>; 4]> = std::sync::OnceLock::new();

fn language_index(language: crate::i18n::Language) -> usize {
    match language {
        crate::i18n::Language::En => 0,
        crate::i18n::Language::Ru => 1,
        crate::i18n::Language::Fr => 2,
        crate::i18n::Language::Es => 3,
    }
}

fn option_metadata(language: crate::i18n::Language) -> &'static [OptionMetadata] {
    let all = OPTION_METADATA.get_or_init(|| {
        std::array::from_fn(|index| {
            let language = crate::i18n::Language::ALL[index];
            crate::advanced_launch::OPTIONS.iter().map(|option| {
                let (title, help) = language.option(option.key, option.title);
                let labels = std::iter::once("").chain(option.values.iter().copied()).map(|value| {
                    if value.is_empty() {
                        language.tr("Preset / default", "Пресет / по умолчанию").to_owned()
                    } else if option.values == ["0", "1"] {
                        if value == "1" { language.tr("On", "Вкл.").to_owned() }
                        else { language.tr("Off", "Выкл.").to_owned() }
                    } else {
                        value.to_owned()
                    }
                }).collect();
                OptionMetadata {
                    key_lower: option.key.to_ascii_lowercase(),
                    title,
                    help,
                    title_lower: title.to_lowercase(),
                    help_lower: help.to_lowercase(),
                    labels,
                }
            }).collect()
        })
    });
    &all[language_index(language)]
}

/// A binary override has three persisted states. Inheritance is a separate
/// switch, so toggling the value never silently converts an inherited setting.
fn boolean_override_value(inherit: bool, on: bool) -> &'static str {
    if inherit { "" } else if on { "1" } else { "0" }
}

fn boolean_override(ui: &mut Ui, metadata: &OptionMetadata, old: &str, effective: Option<&str>, lang: crate::i18n::Language) -> Option<&'static str> {
    let mut inherit = old.is_empty();
    let mut on = if inherit { effective == Some("1") } else { old == "1" };
    let mut changed = false;
    let id = ui.id().with("boolean-override");
    ui.horizontal_wrapped(|ui| {
        ui.horizontal(|ui| {
            let rect = ui.allocate_exact_size(vec2(40., 24.), Sense::hover()).0;
            changed |= switch(ui, rect, id.with("inherit"), &mut inherit);
            ui.label(egui::RichText::new(&metadata.labels[0]).font(font(12.5, "semibold")).color(TEXT));
        });
        ui.add_space(12.);
        ui.horizontal(|ui| {
            let rect = ui.allocate_exact_size(vec2(40., 24.), Sense::hover()).0;
            changed |= switch_enabled(ui, rect, id.with("enabled"), &mut on, !inherit);
            let label = if inherit && !matches!(effective, Some("0" | "1")) {
                lang.tr("runtime default", "по умолчанию runtime")
            } else {
                metadata.labels[if on { 2 } else { 1 }].as_str()
            };
            ui.label(egui::RichText::new(label).font(font(12.5, "semibold")).color(if inherit { TEXT_MUTED } else { TEXT }));
        });
    });
    changed.then(|| boolean_override_value(inherit, on))
}

// The preview is read-only and can lag external filesystem changes by at
// most one second. A real launch always computes the environment afresh.
struct Preview {
    at: std::time::Instant,
    config: crate::Config,
    env: Vec<(&'static str, String)>,
    lookup: std::collections::HashMap<&'static str, usize>,
    error: Option<String>,
}

fn same_launch_inputs(a: &crate::Config, b: &crate::Config) -> bool {
    a.game_path == b.game_path && a.cache_dir == b.cache_dir
        && a.preset == b.preset && a.runtime_mode == b.runtime_mode
        && a.local_exe == b.local_exe && a.local_cache == b.local_cache
        && a.tuning == b.tuning && a.display == b.display
        && a.advanced_launch == b.advanced_launch && a.player_name == b.player_name
        && a.raytracing == b.raytracing && a.fallback_light == b.fallback_light
        && a.debug_view == b.debug_view && a.auto_menu == b.auto_menu
}

impl Preview {
    fn value(&self, key: &str) -> Option<&str> {
        self.lookup.get(key).map(|&index| self.env[index].1.as_str())
    }
}

impl Launcher {
    fn launch_preview(&self, ui: &Ui, instrument: bool) -> std::sync::Arc<Preview> {
        let id = ui.id().with("launch-env-preview");
        let cached = ui.ctx().data(|data| data.get_temp::<std::sync::Arc<Preview>>(id));
        if let Some(preview) = cached {
            if preview.at.elapsed() < std::time::Duration::from_secs(1)
                && same_launch_inputs(&preview.config, &self.config) {
                return preview;
            }
        }
        let game = std::path::Path::new(if self.config.game_path.is_empty() { "<game>" } else { self.config.game_path.as_str() });
        let result = {
            let _span = crate::ui_profile::span(instrument, crate::ui_profile::Span::EffectiveEnv);
            self.effective_play_env(game)
        };
        let (env, error) = match result {
            Ok((env, _)) => (env, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        // Preserve the original first-match semantics if a preset contains a duplicate key.
        let mut lookup = std::collections::HashMap::with_capacity(env.len());
        for (index, (key, _)) in env.iter().enumerate() {
            lookup.entry(*key).or_insert(index);
        }
        let preview = std::sync::Arc::new(Preview {
            at: std::time::Instant::now(), config: self.config.clone(), env, lookup, error,
        });
        ui.ctx().data_mut(|data| data.insert_temp(id, preview.clone()));
        preview
    }

    pub(super) fn advanced_launch_panel(&mut self, ui: &mut Ui, w: f32, busy: bool) {
        let lang = self.config.language;
        let cli = CLI_OVERRIDES.get_or_init(|| crate::advanced_launch::cli_overrides(std::env::args().skip(1)));
        let instrument = crate::ui_profile::spans_enabled();
        let preview = self.launch_preview(ui, instrument);
        let env = &preview.env;

        if crate::advanced_launch::unsafe_copy_enabled(env) {
            let translate = |key| crate::i18n::catalog::for_language(lang, key);
            vice_warning(ui, translate("advanced.COPY_MODE.warning.title"), translate("advanced.COPY_MODE.warning.body"), translate("advanced.COPY_MODE.warning.active"), true);
        }

        let configured = self.config.advanced_launch.len();
        let qa_expand = (self.shot.is_some() || crate::ui_profile::enabled()) && *EXPAND_ADVANCED.get_or_init(|| {
            std::env::args().any(|arg| arg == "--expand-advanced" || arg == "--advanced-scroll-bottom")
        });

        egui::Frame::new().fill(BG_100).stroke(Stroke::new(1.0_f32, LINE))
            .corner_radius(RADIUS_LG).inner_margin(12).show(ui, |ui| {
                ui.set_max_width((w - 24.).max(100.));
                ui.set_min_width((w - 24.).max(100.));
                let header = lang.tr("Advanced launch configuration", "Расширенная конфигурация запуска");
                let detail = format!("{configured} / {}", crate::advanced_launch::OPTIONS.len());
                vice_section(ui, "advanced-launch-configuration", header, &detail, qa_expand, false, true, |ui| {
                    ui.spacing_mut().item_spacing = vec2(6., 10.);
                    ui.add(egui::Label::new(egui::RichText::new(lang.tr(
                        "Overrides apply on the next Scarlett (World) launch. Experimental settings can affect stability; change one at a time.",
                        "Переопределения применяются при следующем запуске Scarlett (World). Экспериментальные параметры могут влиять на стабильность; меняйте по одному."
                    )).font(font(12., "regular")).color(TEXT_MUTED)).wrap());
                    if let Some(error) = &preview.error { ui.colored_label(WARNING, error); }

                    let search_id = ui.id().with("advanced-search");
                    let mut search = ui.ctx().data_mut(|data| data.get_temp::<String>(search_id).unwrap_or_default());
                    let rect = Self::take(ui, ui.available_width(), 44.);
                    text_field(ui, rect, search_id, &mut search, lang.tr("Find a parameter or technical key…", "Найти параметр или технический ключ…"), None, true);
                    ui.ctx().data_mut(|data| data.insert_temp(search_id, search.clone()));

                    let query = search.trim().to_lowercase();
                    let metadata = option_metadata(lang);
                    let matches = |index: usize| {
                        let item = &metadata[index];
                        query.is_empty()
                            || item.key_lower.contains(&query)
                            || item.title_lower.contains(&query)
                            || item.help_lower.contains(&query)
                    };
                    let mut changed = false;
                    ui.add_enabled_ui(!busy, |ui| {
                        if vice_action(ui, "reset-advanced", lang.tr("Reset all overrides", "Сбросить все переопределения"), Kind::Secondary, 270., Some(Icon::Refresh)) {
                            self.config.advanced_launch.clear();
                            changed = true;
                        }

                        let mut found = 0;
                        for group in crate::advanced_launch::GROUPS {
                            let count = crate::advanced_launch::OPTIONS.iter().enumerate()
                                .filter(|(index, option)| option.group == *group && matches(*index)).count();
                            if count == 0 { continue; }
                            found += count;
                            ui.push_id(*group, |ui| {
                                egui::Frame::new().fill(BG_200).stroke(Stroke::new(1.0_f32, LINE))
                                    .corner_radius(RADIUS_MD).inner_margin(9).show(ui, |ui| {
                                        vice_section(ui, *group, lang.group(group), &format!("{count:02}"),
                                            qa_expand && *group == "Submission / copy-back", !query.is_empty(), false, |ui| {
                                                for (option_index, option) in crate::advanced_launch::OPTIONS.iter().enumerate()
                                                    .filter(|(index, option)| option.group == *group && matches(*index))
                                                {
                                                    let localized = &metadata[option_index];
                                                    ui.push_id(option.key, |ui| {
                                                        let _card = crate::ui_profile::span(instrument, crate::ui_profile::Span::Card);
                                                        let old = self.config.advanced_launch.get(option.key).map(String::as_str).unwrap_or("");
                                                        let mut chosen = old;
                                                        let cli_value = cli.as_ref().ok().and_then(|values| values.get(option.key));
                                                        let edge = if !old.is_empty() { fade(ACCENT_END, 0.72) } else { LINE };
                                                        egui::Frame::new().fill(BG_100).stroke(Stroke::new(1.0_f32, edge))
                                                            .corner_radius(RADIUS_MD).inner_margin(11).show(ui, |ui| {
                                                                ui.set_min_width((ui.available_width() - 1.).max(0.));
                                                                ui.label(egui::RichText::new(localized.title).font(font(14., "semibold")).color(TEXT));
                                                                ui.label(egui::RichText::new(option.key).monospace().size(10.5).color(ACCENT));
                                                                if let Some((notice, unsupported)) = self.capability_notice(&[option.key]) {
                                                                    ui.add(egui::Label::new(egui::RichText::new(notice).size(11.).color(if unsupported { WARNING } else { TEXT_FAINT })).wrap());
                                                                }
                                                                ui.add(egui::Label::new(egui::RichText::new(localized.help).font(font(12., "regular")).color(TEXT_MUTED)).wrap());

                                                                let selected = if chosen.is_empty() { 0 } else {
                                                                    option.values.iter().position(|value| *value == chosen).map_or(0, |index| index + 1)
                                                                };
                                                                if option.values == ["0", "1"] {
                                                                    if let Some(value) = boolean_override(ui, localized, chosen, preview.value(option.key), lang) {
                                                                        chosen = value;
                                                                    }
                                                                } else if let Some(index) = vice_select(ui, "value", &localized.labels, selected) {
                                                                    chosen = if index == 0 { "" } else { option.values[index - 1] };
                                                                }

                                                                let effective = cli_value.map(String::as_str)
                                                                    .or_else(|| (!chosen.is_empty()).then_some(chosen))
                                                                    .or_else(|| (chosen == old).then(|| preview.value(option.key)).flatten());
                                                                let effective_text = {
                                                                    let _text = crate::ui_profile::span(instrument, crate::ui_profile::Span::Text);
                                                                    format!("{}: {}", lang.tr("Effective", "Итоговое значение"), effective.unwrap_or(lang.tr("runtime default", "по умолчанию runtime")))
                                                                };
                                                                ui.label(egui::RichText::new(effective_text).size(11.).color(TEXT_FAINT));
                                                                if let Some(value) = cli_value {
                                                                    let _text = crate::ui_profile::span(instrument, crate::ui_profile::Span::Text);
                                                                    ui.colored_label(WARNING, format!("{}: {value}", lang.tr("CLI override", "Переопределение CLI")));
                                                                }
                                                                if option.key == "SCARLETT_COPY_MODE" {
                                                                    let active = crate::advanced_launch::unsafe_copy_mode(effective);
                                                                    let translate = |key| crate::i18n::catalog::for_language(lang, key);
                                                                    vice_warning(ui, translate("advanced.COPY_MODE.warning.title"), translate("advanced.COPY_MODE.warning.body"), translate(if active { "advanced.COPY_MODE.warning.active" } else { "advanced.COPY_MODE.warning.inactive" }), active);
                                                                }
                                                            });
                                                        if chosen != old {
                                                            if chosen.is_empty() {
                                                                self.config.advanced_launch.remove(option.key);
                                                            } else {
                                                                self.config.advanced_launch.insert(option.key.into(), chosen.to_owned());
                                                            }
                                                            changed = true;
                                                        }
                                                    });
                                                }
                                            });
                                    });
                            });
                        }
                        if found == 0 { ui.label(lang.tr("No matching parameters", "Параметры не найдены")); }
                    });
                    if changed { self.save(); ui.ctx().request_repaint(); }

                    if vice_action(ui, "copy-advanced", lang.tr("Copy launcher arguments", "Копировать аргументы запуска"), Kind::Primary, 280., None) {
                        let args = self.config.advanced_launch.iter().map(|(key, value)| format!("--sunward-env={key}={value}")).collect::<Vec<_>>().join(" ");
                        ui.ctx().copy_text(args);
                    }
                    ui.add(egui::Label::new(egui::RichText::new(lang.tr(
                        "The runtime receives environment variables; actual launch details are saved to .launch.json.",
                        "Runtime получает переменные окружения; фактическая конфигурация сохраняется в .launch.json."
                    )).size(11.).color(TEXT_FAINT)).wrap());
                });
            });

        // A collapsed preview does not allocate its formatted environment text.
        ui.collapsing(lang.tr("Next launch environment preview", "Предпросмотр окружения следующего запуска"), |ui| {
            let shown = {
                let _text = crate::ui_profile::span(instrument, crate::ui_profile::Span::Text);
                env.iter().filter(|(key, _)| !matches!(*key, "SCARLETT_GAME_DIR" | "SCARLETT_CONFIG"))
                    .map(|(key, value)| format!("{key}={value}")).collect::<Vec<_>>().join("\n")
            };
            if vice_action(ui, "copy-env", lang.tr("Copy environment", "Копировать окружение"), Kind::Secondary, 230., None) {
                ui.ctx().copy_text(shown.clone());
            }
            ui.add(egui::Label::new(egui::RichText::new(shown).monospace().small().color(TEXT_MUTED)).wrap());
        });

        if self.config.preset == presets::EXPERIMENTAL {
            let off: Vec<String> = presets::EXPERIMENTAL_OFF.iter().map(|(key, why)| format!("{key}: {why}")).collect();
            ui.add(egui::Label::new(egui::RichText::new(format!("Left out: {}", off.join("; "))).font(font(12., "regular")).color(TEXT_FAINT)).wrap());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_invalidates_on_launch_inputs_not_navigation() {
        let a = crate::Config::default();
        let mut b = a.clone();
        b.wizard_done = !a.wizard_done;
        assert!(same_launch_inputs(&a, &b));
        b.display.fps_cap = a.display.fps_cap + 1;
        assert!(!same_launch_inputs(&a, &b));
        b = a.clone();
        b.advanced_launch.insert("SCARLETT_COPY_MODE".into(), "safe".into());
        assert!(!same_launch_inputs(&a, &b));
        b = a.clone();
        b.local_exe = "D:/different.exe".into();
        assert!(!same_launch_inputs(&a, &b));
        b = a.clone();
        b.tuning.overlay = !a.tuning.overlay;
        assert!(!same_launch_inputs(&a, &b));
    }

    #[test]
    fn boolean_overrides_keep_all_three_persisted_states() {
        assert_eq!(boolean_override_value(true, true), "");
        assert_eq!(boolean_override_value(true, false), "");
        assert_eq!(boolean_override_value(false, true), "1");
        assert_eq!(boolean_override_value(false, false), "0");
    }

    #[test]
    fn localized_option_metadata_is_cached_per_language() {
        for language in crate::i18n::Language::ALL {
            let metadata = option_metadata(language);
            assert_eq!(metadata.len(), crate::advanced_launch::OPTIONS.len());
            for (index, option) in crate::advanced_launch::OPTIONS.iter().enumerate() {
                assert_eq!(metadata[index].labels.len(), option.values.len() + 1);
                assert!(!metadata[index].title.is_empty());
                assert!(!metadata[index].help.is_empty());
            }
        }
    }
}
