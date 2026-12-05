use super::*;

pub fn ui(me: &mut crate::Launcher, ui: &mut eframe::egui::Ui, busy: bool) -> bool {
    use eframe::egui;
    let lang = me.config.language;
    let tr = |en, ru| lang.tr(en, ru);
    let id = ui.id().with("launch-profile-editor");
    let mut editor = ui.ctx().data_mut(|data| data.get_temp::<Editor>(id).unwrap_or_default());
    let mut dirty = false;

    egui::CollapsingHeader::new(tr("Performance profiles", "Профили производительности"))
        .id_salt("performance-profiles")
        .show(ui, |ui| {
            ui.label(tr(
                "Profiles store the base preset and advanced overrides, not game paths or display settings.",
                "Профили сохраняют базовый пресет и расширенные параметры, но не пути игры и настройки экрана.",
            ));
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut editor.name)
                        .hint_text(tr("Profile name", "Имя профиля"))
                        .char_limit(64));
                    if ui.button(tr("Save current", "Сохранить текущий")).clicked() {
                        match Profile::new(&editor.name, &me.config.preset, &me.config.advanced_launch)
                            .and_then(|profile| insert(&mut me.config.launch_profiles, profile))
                        {
                            Ok(()) => {
                                editor.selected.clone_from(&editor.name);
                                editor.selected = editor.selected.trim().to_owned();
                                editor.status = tr("Profile saved", "Профиль сохранён").into();
                                editor.error = false;
                                dirty = true;
                            }
                            Err(error) => {
                                editor.status = error;
                                editor.error = true;
                            }
                        }
                    }
                });

                egui::ComboBox::from_id_salt("profile-selected")
                    .selected_text(if editor.selected.is_empty() {
                        tr("Select profile", "Выберите профиль")
                    } else {
                        &editor.selected
                    })
                    .show_ui(ui, |ui| {
                        for name in me.config.launch_profiles.keys() {
                            if ui.selectable_label(editor.selected == *name, name.as_str()).clicked() {
                                editor.selected.clone_from(name);
                            }
                        }
                    });

                let mut apply_requested = false;
                let mut delete_requested = false;
                if let Some(profile) = me.config.launch_profiles.get(&editor.selected) {
                    ui.label(format!(
                        "{}: {} · {} {}",
                        tr("Preset", "Пресет"),
                        lang.preset_name(&profile.preset),
                        profile.overrides.len(),
                        tr("overrides", "переопределений"),
                    ));
                    ui.horizontal(|ui| {
                        apply_requested = ui.button(tr("Apply", "Применить")).clicked();
                        if ui.button(tr("Export JSON", "Экспорт JSON")).clicked() {
                            match profile.json() {
                                Ok(json) => {
                                    editor.json.clone_from(&json);
                                    ui.ctx().copy_text(json);
                                    editor.status = tr("JSON copied", "JSON скопирован").into();
                                    editor.error = false;
                                }
                                Err(error) => {
                                    editor.status = error;
                                    editor.error = true;
                                }
                            }
                        }
                    });
                    ui.menu_button(tr("Manage profile", "Управление профилем"), |ui| {
                        if ui.button(tr("Delete saved profile", "Удалить сохранённый профиль")).clicked() {
                            delete_requested = true;
                            ui.close_menu();
                        }
                    });
                }

                // Mutate the config only after the immutable profile borrow has ended.
                if apply_requested {
                    if let Some(profile) = me.config.launch_profiles.get(&editor.selected) {
                        match profile.apply_to(&mut me.config.preset, &mut me.config.advanced_launch) {
                            Ok(()) => {
                                editor.status = tr("Applied for next launch", "Применено для следующего запуска").into();
                                editor.error = false;
                                dirty = true;
                            }
                            Err(error) => {
                                editor.status = error;
                                editor.error = true;
                            }
                        }
                    }
                }
                if delete_requested {
                    if remove(&mut me.config.launch_profiles, &editor.selected) {
                        editor.selected.clear();
                        dirty = true;
                        editor.status = tr("Saved profile removed", "Сохранённый профиль удалён").into();
                        editor.error = false;
                    }
                }

                ui.collapsing(tr("Import / export JSON", "Импорт / экспорт JSON"), |ui| {
                    ui.label(tr(
                        "Paste a versioned profile below. Import validates all keys and never overwrites an existing name.",
                        "Вставьте JSON профиля. Импорт проверяет все ключи и не перезаписывает существующее имя.",
                    ));
                    ui.add(egui::TextEdit::multiline(&mut editor.json)
                        .desired_rows(5)
                        .desired_width(f32::INFINITY)
                        .char_limit(MAX_BYTES));
                    if ui.button(tr("Import profile", "Импортировать профиль")).clicked() {
                        match import_json(&mut me.config.launch_profiles, &editor.json) {
                            Ok(name) => {
                                editor.selected = name;
                                dirty = true;
                                editor.error = false;
                                editor.status = tr("Profile imported", "Профиль импортирован").into();
                            }
                            Err(error) => {
                                editor.status = error;
                                editor.error = true;
                            }
                        }
                    }
                });
            });

            ui.collapsing(tr("A/B configuration comparison", "Сравнение конфигураций A/B"), |ui| {
                egui::ComboBox::from_id_salt("profile-compare")
                    .selected_text(if editor.compare.is_empty() {
                        tr("Select B profile", "Выберите профиль B")
                    } else {
                        &editor.compare
                    })
                    .show_ui(ui, |ui| {
                        for name in me.config.launch_profiles.keys() {
                            if ui.selectable_label(editor.compare == *name, name.as_str()).clicked() {
                                editor.compare.clone_from(name);
                            }
                        }
                    });
                if let Some(profile_b) = me.config.launch_profiles.get(&editor.compare) {
                    ui.label(format!(
                        "A: {} / B: {}",
                        lang.preset_name(&me.config.preset),
                        lang.preset_name(&profile_b.preset),
                    ));
                    let differences = differences_between(&me.config.advanced_launch, &profile_b.overrides);
                    if differences.is_empty() {
                        ui.label(tr("Explicit overrides are identical", "Явные переопределения совпадают"));
                    }
                    for (key, a, b) in differences {
                        ui.label(egui::RichText::new(key).monospace().small());
                        ui.label(format!(
                            "A: {}  →  B: {}",
                            a.as_deref().unwrap_or(tr("default", "по умолчанию")),
                            b.as_deref().unwrap_or(tr("default", "по умолчанию")),
                        ));
                    }
                    ui.label(tr(
                        "Configuration diff only; no performance result or automatic benchmark.",
                        "Только различия конфигураций; не результат замера и не автоматический бенчмарк.",
                    ));
                }
            });
            if !editor.status.is_empty() {
                ui.colored_label(
                    if editor.error { crate::theme::WARNING } else { crate::theme::TEXT_MUTED },
                    &editor.status,
                );
            }
        });

    ui.ctx().data_mut(|data| data.insert_temp(id, editor));
    dirty
}


