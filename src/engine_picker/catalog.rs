//! Verified repository state, search and release details.
use super::installed::engine_card;
use super::*;

#[derive(Default)]
pub(super) struct CatalogCache {
    verified: Option<Vec<String>>,
    filtered: Option<(String, bool, Vec<String>)>,
}

impl Picker {
    fn invalidate_catalog_cache(&mut self) {
        *self.catalog_cache.get_mut() = CatalogCache::default();
    }

    pub(super) fn verified_repos(&self) -> Vec<String> {
        if let Some(repos) = &self.catalog_cache.borrow().verified {
            return repos.clone();
        }
        let repos = self.compute_verified_repos();
        self.catalog_cache.borrow_mut().verified = Some(repos.clone());
        repos
    }

    fn compute_verified_repos(&self) -> Vec<String> {
        // Keep the built-in order, then add successful custom repositories.
        // Redirected aliases of an already listed source are not duplicated.
        let mut canonical = std::collections::BTreeSet::new();
        registry::SOURCES
            .iter()
            .map(|s| s.repo)
            .chain(self.metadata.keys().map(String::as_str))
            .filter_map(|repo| {
                let m = self.metadata.get(repo)?;
                canonical
                    .insert(m.repo.to_ascii_lowercase())
                    .then(|| repo.to_owned())
            })
            .collect()
    }

    pub(super) fn filtered_repos(&self) -> Vec<String> {
        if let Some((query, zip_only, repos)) = &self.catalog_cache.borrow().filtered {
            if query == &self.query && *zip_only == self.zip_only {
                return repos.clone();
            }
        }
        let repos = self.compute_filtered_repos();
        self.catalog_cache.borrow_mut().filtered = Some((self.query.clone(), self.zip_only, repos.clone()));
        repos
    }

    fn compute_filtered_repos(&self) -> Vec<String> {
        let terms: Vec<_> = self
            .query
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        self.verified_repos()
            .into_iter()
            .filter(|repo| {
                let m = &self.metadata[repo];
                if self.zip_only && m.assets.is_empty() {
                    return false;
                }
                if terms.is_empty() { return true; }
                let haystack = format!(
                    "{} {} {} {} {}",
                    registry::name(repo),
                    repo,
                    m.repo,
                    m.description,
                    m.latest.as_ref().map(|r| r.tag.as_str()).unwrap_or("")
                )
                .to_lowercase();
                terms.iter().all(|term| {
                    haystack.contains(term)
                        || m.assets.iter().any(|a| {
                            a.tag.to_lowercase().contains(term)
                                || a.name.to_lowercase().contains(term)
                        })
                })
            })
            .collect()
    }

    pub(super) fn forget_repo(&mut self, repo: &str) {
        self.metadata.remove(repo);
        self.invalidate_catalog_cache();
        self.lookup_errors.remove(repo);
        self.reconcile_selection();
    }

    pub(super) fn set_repo(&mut self, repo: String) {
        if self.repo != repo {
            self.repo = repo;
            self.asset = 0;
            self.checksum.clear();
        }
    }

    pub(super) fn reconcile_selection(&mut self) {
        let visible = self.verified_repos();
        if visible.iter().any(|repo| repo == &self.repo) {
            return;
        }
        // A moved repository may have another verified alias.
        let same = self.metadata.get(&self.repo).and_then(|current| {
            visible
                .iter()
                .find(|repo| {
                    self.metadata
                        .get(*repo)
                        .is_some_and(|m| m.repo.eq_ignore_ascii_case(&current.repo))
                })
                .cloned()
        });
        self.set_repo(
            same.or_else(|| visible.into_iter().next())
                .unwrap_or_default(),
        );
    }

    pub(super) fn normalize_repo(&self, repo: &str) -> String {
        registry::SOURCES
            .iter()
            .map(|s| s.repo)
            .chain(self.metadata.keys().map(String::as_str))
            .find(|key| key.eq_ignore_ascii_case(repo))
            .unwrap_or(repo)
            .to_owned()
    }

    pub(crate) fn received(
        &mut self,
        repo: String,
        result: Result<registry::Metadata, registry::LookupError>,
    ) -> Option<String> {
        let mut remember = None;
        self.pending = self.pending.saturating_sub(1);
        let explicit = self.requested_repo.as_deref() == Some(repo.as_str());
        if explicit {
            self.requested_repo = None;
        }
        match result {
            Ok(m) => {
                self.lookup_errors.remove(&repo);
                if explicit && !registry::is_builtin(&m.repo) {
                    remember = Some(repo.clone());
                }
                self.metadata.insert(repo.clone(), m);
                self.invalidate_catalog_cache();
                if explicit {
                    self.query.clear();
                    self.zip_only = false;
                    self.set_repo(repo.clone());
                    self.note.clear();
                }
                if self.repo == repo {
                    // A refreshed list may have different ordering/digests.
                    self.asset = 0;
                    self.checksum.clear();
                }
            }
            Err(error) => {
                if registry::excluded(&error) {
                    self.metadata.remove(&repo);
                    self.invalidate_catalog_cache();
                }
                if explicit {
                    self.note = format!("{}: {}", repo, error);
                }
                self.lookup_errors.insert(repo, error);
            }
        }
        self.reconcile_selection();
        remember
    }

    pub(super) fn scan_sources(&self, saved: &[String]) -> Vec<String> {
        let mut keys: Vec<String> = registry::SOURCES
            .iter()
            .map(|s| s.repo.to_owned())
            .collect();
        for key in saved
            .iter()
            .take(registry::MAX_CUSTOM_SOURCES)
            .chain(self.metadata.keys())
        {
            if let Ok(key) = manager::repository(key) {
                if !keys.iter().any(|s| s.eq_ignore_ascii_case(&key)) {
                    keys.push(key);
                }
            }
        }
        keys
    }
}

impl Launcher {
    pub(super) fn draw_engine_registry(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut PickerActions,
        height: f32,
    ) {
        use crate::i18n::catalog::tr;
        let lang = self.config.language;
        let picker = &mut self.engine_picker;
        let top = ui.next_widget_position().y;
        ui.horizontal(|ui| {
            let filter_width = 100.;
            let refresh_width = 122.;
            let search_width = (ui.available_width()
                - filter_width
                - refresh_width
                - 2. * ui.spacing().item_spacing.x)
                .max(24.);
            gta::input(
                ui,
                "registry-search",
                &mut picker.query,
                lang.tr(
                    "Search by engine, repository or version",
                    "Поиск по движку, репозиторию или версии",
                ),
                search_width,
            );
            if gta::button(
                ui,
                lang.tr("ZIP only", "Только ZIP"),
                gta::Tone::Tab(picker.zip_only),
                true,
                filter_width,
            )
            .clicked()
            {
                picker.zip_only = !picker.zip_only;
            }
            if gta::button(
                ui,
                lang.tr("Refresh all", "Обновить все"),
                gta::Tone::Secondary,
                picker.pending == 0,
                refresh_width,
            )
            .clicked()
            {
                actions.load_all = true;
            }
        });
        let verified_count = picker.verified_repos().len();
        let repos = picker.filtered_repos();
        ui.horizontal(|ui| {
            gta::muted(
                ui,
                format!(
                    "{}: {} / {}",
                    lang.tr("Matching verified sources", "Подтверждённые результаты"),
                    repos.len(),
                    verified_count
                ),
            );
            if picker.pending > 0 {
                ui.spinner();
                gta::muted(
                    ui,
                    format!("{} ({})", lang.tr("Updating", "Обновление"), picker.pending),
                );
            }
        });
        if !repos.contains(&picker.repo) {
            if let Some(repo) = repos.first() {
                picker.set_repo(repo.clone());
            }
        }
        let pane_height = (height - (ui.next_widget_position().y - top) - 4.).max(86.);
        let mut selected = picker.repo.clone();
        ui.columns(2, |cols| {
            egui::ScrollArea::vertical().id_salt("verified-repo-cards")
                .max_height(pane_height).auto_shrink([false,false]).show(&mut cols[0], |ui| {
                    ui.spacing_mut().item_spacing.y=6.;
                    if repos.is_empty() {
                        gta::muted(ui,if picker.pending>0 || !picker.catalog_started {
                            lang.tr("Checking repositories…","Проверка репозиториев…")
                        } else if verified_count>0 {
                            lang.tr("No matches. Clear the search or ZIP filter.","Нет совпадений. Очистите поиск или фильтр ZIP.")
                        } else {
                            lang.tr("No verified repositories. Try refreshing the registry.","Нет подтверждённых репозиториев. Обновите реестр.")
                        });
                    }
                    for repo in &repos {
                        let m=&picker.metadata[repo];
                        let stale=picker.lookup_errors.contains_key(repo);
                        let update=!stale && m.release_error.is_none() && !m.archived && m.assets.iter().any(|a| picker.asset_is_update(a));
                        let installed=m.assets.iter().any(|a| picker.installed_for_asset(a).is_some());
                        let (status,color)=if stale || m.release_error.is_some() {
                            ("Metadata unavailable",crate::theme::WARNING)
                        } else if update { ("Update available",crate::theme::WARNING) }
                        else if installed { ("Installed",crate::theme::SUCCESS) }
                        else if m.assets.is_empty() { ("Source only",gta::MUTED) }
                        else { ("Available",gta::CYAN) };
                        let version=m.latest.as_ref().map(|r| r.tag.as_str()).or(m.source_tag.as_deref()).unwrap_or("—");
                        let detail=format!("{} · {}",m.repo,version);
                        if engine_card(ui,repo,registry::name(repo),&detail,tr(status),color,true,selected==*repo) {
                            selected=repo.clone();
                        }
                    }
                    egui::CollapsingHeader::new(RichText::new(lang.tr("Other GitHub repository","Другой репозиторий GitHub")).color(gta::MUTED))
                        .id_salt("engine-custom-repo-section").default_open(false).show(ui,|ui|{
                            let response=gta::input(ui,"custom-engine-repo",&mut picker.custom_repo,"https://github.com/owner/repo",ui.available_width());
                            let enter=response.lost_focus() && ui.input(|i|i.key_pressed(egui::Key::Enter));
                            if gta::button(ui,lang.tr("Open","Открыть"),gta::Tone::Outline,picker.pending==0,ui.available_width()).clicked()
                                || (enter && picker.pending==0) {
                                match manager::repository(&picker.custom_repo) {
                                    Ok(repo)=>{
                                        let repo=picker.normalize_repo(&repo);
                                        picker.requested_repo=Some(repo.clone());
                                        actions.load=Some(repo);
                                    }
                                    Err(e)=>picker.note=e,
                                }
                            }
                        });
                    if picker.pending==0 && picker.lookup_errors.values().any(|e| !registry::excluded(e)) {
                        gta::muted(ui,lang.tr("Some repositories could not be checked. Refresh to retry.","Не все репозитории удалось проверить. Обновите реестр для повторной попытки."));
                    }
                });
            picker.set_repo(selected);
            let visible=repos.contains(&picker.repo);
            egui::ScrollArea::vertical().id_salt(("release-details",picker.repo.clone()))
                .max_height(pane_height).auto_shrink([false,false]).show(&mut cols[1], |ui| {
                    ui.spacing_mut().item_spacing.y=6.;
                    let Some(m)=picker.metadata.get(&picker.repo).filter(|_|visible) else {
                        gta::muted(ui,lang.tr("Select a verified repository.","Выберите подтверждённый репозиторий."));
                        return;
                    };
                    ui.add(egui::Label::new(RichText::new(registry::name(&picker.repo)).font(font(18.,"bold")).color(gta::TEXT)).truncate())
                        .on_hover_text(&m.repo);
                    gta::muted(ui,m.repo.clone());
                    let stale=picker.lookup_errors.contains_key(&picker.repo);
                    if stale {
                        ui.colored_label(crate::theme::WARNING,lang.tr("Showing last verified metadata; refresh failed.","Показаны последние подтверждённые метаданные; обновление не удалось."));
                    }
                    ui.horizontal(|ui| {
                        let w=(ui.available_width()-ui.spacing().item_spacing.x)/2.;
                        if gta::button(ui,tr("Open repo"),gta::Tone::Secondary,true,w).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://github.com/{}",m.repo)));
                        }
                        if gta::button(ui,lang.tr("Refresh metadata","Обновить метаданные"),gta::Tone::Secondary,picker.pending==0,w).clicked() {
                            actions.load=Some(picker.repo.clone());
                        }
                    });
                    if !m.assets.is_empty() {
                        gta::section(ui,lang.tr("RELEASE PACKAGE","ПАКЕТ РЕЛИЗА"));
                        let i=picker.asset.min(m.assets.len()-1);
                        picker.asset=i;
                        let label=m.assets[i].label();
                        gta::combo(ui,"engine-asset",&label,|ui|{
                            for (i,a) in m.assets.iter().enumerate() {
                                if gta::option(ui,picker.asset==i,&a.label()).clicked() { picker.asset=i; }
                            }
                        }).response.on_hover_text(&label);
                        if i!=picker.asset { picker.checksum.clear(); }
                        let a=&m.assets[picker.asset];
                        gta::muted(ui,format!("{} · {}{}",crate::game::human(a.size),a.published,if a.prerelease{" · prerelease"}else{""}));
                        if let Some(entry)=picker.installed_for_asset(a) {
                            ui.colored_label(crate::theme::SUCCESS,lang.tr("This exact package is installed.","Этот пакет уже установлен."));
                            if gta::button(ui,lang.tr("Select installed build","Выбрать установленную сборку"),gta::Tone::Primary,true,ui.available_width()).clicked() {
                                actions.select_installed=Some(entry.id.clone());
                            }
                        } else {
                            let update=picker.asset_is_update(a);
                            let published=a.digest.is_some() || a.sums.is_some();
                            if !published {
                                ui.colored_label(crate::theme::WARNING,lang.tr("No published SHA-256; provide a trusted checksum.","SHA-256 не опубликован; укажите доверенную контрольную сумму."));
                                gta::input(ui,"registry-sha",&mut picker.checksum,"SHA-256",ui.available_width());
                            }
                            if gta::button(ui,if update{tr("Install update")}else{lang.tr("Download and install ZIP","Скачать и установить ZIP")},
                                gta::Tone::Primary,picker.pending==0 && !stale && manager::checksum_ready(a,&picker.checksum),ui.available_width()).clicked() {
                                actions.install=Some((a.clone(),picker.checksum.clone()));
                            }
                            if published {
                                gta::muted(ui,lang.tr("Published SHA-256 will be verified.","Будет проверена опубликованная SHA-256."));
                                egui::CollapsingHeader::new(lang.tr("Checksum details","Контрольная сумма"))
                                    .id_salt("registry-checksum-details").default_open(!picker.checksum.is_empty())
                                    .show(ui,|ui|{
                                        if let Some(digest)=&a.digest {
                                            gta::muted(ui,digest.clone());
                                        }
                                        gta::input(ui,"registry-sha",&mut picker.checksum,lang.tr("SHA-256 (optional if published)","SHA-256 (необязательно, если опубликован)"),ui.available_width());
                                    });
                            }
                            if update {
                                gta::muted(ui,tr("Updates install beside the current engine; your selection stays unchanged."));
                            }
                        }
                    } else if m.release_error.is_none() {
                        gta::muted(ui,lang.tr("No downloadable ZIP assets.","Нет готовых ZIP-архивов."));
                    }
                    egui::CollapsingHeader::new(lang.tr("Release details","Сведения о релизе"))
                        .id_salt("registry-release-details").default_open(m.assets.is_empty()).show(ui,|ui|{
                            if !m.description.is_empty() { gta::muted(ui,m.description.clone()); }
                            gta::muted(ui,format!("{} · {} · {}{}",m.repo,m.branch,m.license,if m.archived{" · archived"}else{""}));
                            ui.label(format!("{}: {}",lang.tr("Last push","Последнее обновление"),m.pushed));
                            if let Some(release)=&m.latest {
                                ui.colored_label(gta::CYAN,format!("{}: {} · {}{}",lang.tr("Latest release","Последний релиз"),release.tag,release.published,if release.prerelease{" · prerelease"}else{""}));
                            } else if m.release_error.is_none() {
                                gta::muted(ui,lang.tr("No published releases. Source code is not an engine package.","Релизы не опубликованы. Исходники не являются готовым движком."));
                            }
                            if let Some(tag)=&m.source_tag {
                                gta::muted(ui,format!("{}: {tag}",lang.tr("Source tag (not a release)","Тег исходников (не релиз)")));
                            }
                            if let Some(sha)=&m.head_commit {
                                gta::muted(ui,format!("{}: {}",lang.tr("Latest commit","Последний коммит"),sha.get(..12).unwrap_or(sha)));
                            }
                            if let Some(e)=&m.release_error { ui.colored_label(crate::theme::WARNING,e); }
                            ui.hyperlink_to("Releases",format!("https://github.com/{}/releases",m.repo));
                        });
                    if self.config.engine_sources.iter().any(|s|s.eq_ignore_ascii_case(&picker.repo))
                        && gta::button(ui,lang.tr("Forget source (keep installed builds)","Убрать источник (сборки сохранятся)"),gta::Tone::Secondary,picker.pending==0,ui.available_width()).clicked() {
                        actions.forget_source=Some(picker.repo.clone());
                    }
                });
        });
    }
}
