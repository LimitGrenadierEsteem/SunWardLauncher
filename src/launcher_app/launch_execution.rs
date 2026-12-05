use super::*;

impl Launcher {
    /// A one-shot authorization is reused only for automatic continuation
    /// of this launch after shader preparation, not for a later Play click.
    pub(super) fn authorized_play(&mut self, skip_preparation: bool, policy: ArchivePolicy) {
        if self.engine_selection_locked() || self.folder_busy || self.play_check.open() { return; }
        self.prep_skip = skip_preparation;
        self.start_impl(RunKind::Play, policy);
        self.prep_skip = false;
        if self.running.is_none() {
            self.play_archive_policy = None;
            self.launch_failed = !self.status.is_empty();
        }
    }

    pub(crate) fn selected_engine_unavailable_message(&self) -> String {
        format!("{}: {}. {}", self.config.language.tr("Selected engine unavailable", "Выбранный движок недоступен"),
            self.selected_engine_label(),
            self.config.language.tr("Choose an installed engine in the selector.", "Выберите установленный движок в списке."))
    }

    pub fn start(&mut self, kind: RunKind) {
        self.start_impl(kind, ArchivePolicy::Required);
        if self.running.is_none() && !self.status.is_empty() {
            self.launch_failed = true;
        }
    }

    fn start_impl(&mut self, kind: RunKind, policy: ArchivePolicy) {
        if ui_profile::enabled() || self.play_check.open() { return; }
        if self.engine_selection_locked() || self.verify_busy || self.folder_busy {
            return;
        }
        self.launch_failed = false;
        self.status.clear();
        self.refresh_game_checks();
        if !self.engine_ready() {
            self.status = self.selected_engine_unavailable_message();
            self.log(self.status.clone(), LogKind::Warning);
            return;
        }
        // A missing executable cannot be launched. A deliberately unchecked
        // Play may attempt to run with incomplete data; never pretend the
        // files were verified or bypass the actual native runtime setup.
        if !self.game_ok || (!self.game_complete() && !policy.permits_incomplete_data()) {
            self.status = if self.game_ok {
                i18n::catalog::message("game.missing_details", &[("files", &game::missing(&self.game_checks).join(", "))])
            } else {
                format!("Pick a game folder containing {GAME_EXE} first.")
            };
            self.log(self.status.clone(), LogKind::Warning);
            return;
        }
        if !self.game_complete() {
            self.log(format!("Unchecked launch: missing files: {}", game::missing(&self.game_checks).join(", ")), LogKind::Warning);
        }
        if policy.check_archives() {
            let archive_failures = self.providers.files.archive_preflight(std::path::Path::new(&self.config.game_path));
            if !archive_failures.is_empty() {
                self.status = format!("{}: {}", self.config.language.tr(
                    "Game archive preflight failed", "Ошибка предварительной проверки архивов"),
                    archive_failures.len());
                self.log(self.status.clone(), LogKind::Error);
                for finding in archive_failures.iter().take(12) {
                    self.log(format!("{}: {}", finding.title, finding.detail), LogKind::Error);
                }
                return;
            }
        }
        // The engine and its shader tools crash at once without the Agility SDK beside them:
        // stop here with the fix instead (#390).
        let external = self.managed_entry().is_some_and(|e|
            !engine_registry::native_engine_source(&e.source));
        let mut native_selection = None;
        if self.world_selected() {
            let profile = if external {
                Ok(native_index::Selection { args: Vec::new(), warnings: Vec::new(), indexed: false, runtime_args: None })
            } else {
                native_index::load(&self.scarlett_path(), std::path::Path::new(&self.config.game_path))
            };
            if let Err(e) = profile.and_then(|profile| {
                if !profile.args.iter().any(|a| a == "--d3d12-sdk") {
                    firstrun::ensure_d3d12(&self.scarlett_dir(), &runtime::runtime_dir())?;
                }
                native_selection = Some(profile);
                Ok(())
            }) {
                self.status = e.clone();
                self.log(e, LogKind::Error);
                return;
            }
        }
        let game = PathBuf::from(&self.config.game_path);
        // The runtime's own folders under the cache too: a missing one stopped Prepare (#252).
        if let Err(e) = std::fs::create_dir_all(self.config.cache_dir.trim()).and_then(|_| std::fs::create_dir_all(self.scarlett_cache())) {
            self.status = format!("Cannot create the cache folder {}: {e}. Check that its drive is connected, or pick another cache folder in Settings.", self.config.cache_dir.trim());
            let status = self.status.clone();
            self.log(status, LogKind::Error);
            return;
        }
        if game::is_network_path(self.config.cache_dir.trim()) {
            self.log(format!("The cache folder {} is on a network share. Windows will not run the game image from there, so it is loaded from a local temporary copy; a cache folder on a local disk (Settings) is faster and safer.", self.config.cache_dir.trim()), LogKind::Info);
        }
        if kind == RunKind::Precompile {
            return self.start_build(game);
        }
        if kind == RunKind::Play && self.world_selected() && !std::mem::take(&mut self.prep_skip) && !self.prepared() && !(prep::awaiting_inventory(&self.scarlett_cache(), &self.prep_stamp()) && !prep::inventory_available(&self.scarlett_cache())) {
            // One-time preparation for this engine, driver and preset; the game starts after it.
            self.log("The shader cache is not prepared for this engine, driver and preset: preparing it once before the game starts.", LogKind::Info);
            self.play_after_build = true;
            self.play_archive_policy = Some(PendingPlay::Authorized(policy));
            return self.start_build(game);
        }
        if kind == RunKind::Play {
            self.save_note = self.backup_saves().unwrap_or_default();
            self.play_since = Some(std::time::SystemTime::now());
            self.diagnostics.crash_report = None;
            self.diagnostics.crash_log = None;
            self.diagnostics.crash_prompt = false;
            self.diagnostics.stop_reason = None;
            self.diagnostics.run_tod = None;
            self.diagnostics.perf = None;
            self.run_log = None;
            self.play_output = None;
        }
        let rt = self.classic_dir();
        if self.world_selected() {
            if kind != RunKind::Play {
                return;
            }
            let exe = self.scarlett_path();
            let mut cmd = Command::new(&exe);
            let mut args = self.play_args(&game);
            match native_selection.ok_or_else(|| "Native profile unavailable".to_string()) {
                Ok(native) => {
                    if native.indexed {
                        for k in ["SCARLETT_NATIVE_GPU_MEMORY", "SCARLETT_NATIVE_GPU_MEMORY_DLL",
                                  "SCARLETT_NATIVE_STORAGE", "SCARLETT_NATIVE_STORAGE_DLL",
                                  "SCARLETT_NATIVE_STORAGE_REQUIRED", "SUNWARD_SCRIPT_HOOK", "SUNWARD_SCRIPT_HOOK_DLL"] {
                            cmd.env_remove(k);
                        }
                    }
                    for warning in native.warnings { self.log(warning, LogKind::Info); }
                    if let Some(base) = native.runtime_args {
                        args = base.into_iter().map(|arg| if arg == "${game_exe}" {
                            game.join(GAME_EXE).display().to_string()
                        } else { arg }).collect();
                    }
                    args.extend(native.args);
                },
                Err(error) => {
                    self.status = i18n::catalog::message("launch.native_profile",&[("error",&error.to_string())]);
                    self.log(self.status.clone(), LogKind::Error);
                    return;
                }
            }
            if !external {
            let extras = crate::extra_libraries::scan(&game);
            for warning in extras.warnings { self.log(warning, LogKind::Info); }
            for path in extras.paths {
                match path.to_str() {
                    Some(value) => {
                        args.push("--extra-library".to_string());
                        args.push(value.to_string());
                    }
                    None => self.log(format!("Cannot pass optional extra library with a non-Unicode path: {}", path.display()), LogKind::Info),
                }
            }
            }
            cmd.current_dir(self.scarlett_dir()).args(&args);
            for k in presets::CLEARED {
                runtime::clear_switch(&mut cmd, k);
            }
            let (env, full_profile) = match self.effective_play_env(&game) {
                Ok(value) => value,
                Err(error) => { self.status = error.clone(); self.log(error, LogKind::Error); return; }
            };
            if advanced_launch::unsafe_copy_enabled(&env) {
                self.log(i18n::catalog::tr("advanced.COPY_MODE.warning.log"),LogKind::Warning);
            }
            if let Err(error) = self.persist_play_config(&game) {
                self.status = format!("Cannot save runtime configuration: {error}");
                self.log(self.status.clone(), LogKind::Error);
                return;
            }
            for option in advanced_launch::OPTIONS { runtime::clear_switch(&mut cmd,option.key); }
            for (k, v) in &env { runtime::set_switch(&mut cmd, k, v); }
            if !prep::inventory_available(&self.scarlett_cache()) {
                runtime::set_switch(&mut cmd, "SCARLETT_PIPELINE_BOOK", "1");
                self.log("Pipeline inventory is missing; recording pipelines in the selected preset cache during this run.", LogKind::Info);
            }
            self.fps = None;
            self.diagnostics.perf = None;
            self.status = "Running".into();
            self.tuning_at_start = Some(self.config.tuning.clone());
            self.diagnostics.run_tod = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| (d.as_secs_f64()).rem_euclid(86400.));
            let path = perf::new_log();
            let file = match std::fs::File::create(&path) {
                Ok(file) => { self.run_log = Some(path); Some(file) }
                Err(error) => {
                    self.run_log = None;
                    self.log(i18n::catalog::message("launch.log_error",&[("error",&error.to_string())]), LogKind::Error);
                    None
                }
            };
            for k in ["SCARLETT_CAPTURE","SCARLETT_CAPTURE_LOG_ONLY","SCARLETT_WAIT_CSV"] {
                runtime::clear_switch(&mut cmd,k);
            }
            if full_profile || advanced_launch::enabled(&env,"SCARLETT_CAPTURE_LOG") {
                if let Some(dir) = self.run_log.as_ref().map(|p| p.with_extension("profile")) {
                    match std::fs::create_dir_all(&dir) {
                        Ok(()) => {
                            if advanced_launch::enabled(&env,"SCARLETT_CAPTURE_LOG") {
                                runtime::set_switch(&mut cmd,"SCARLETT_CAPTURE",&dir.to_string_lossy());
                                runtime::set_switch(&mut cmd,"SCARLETT_CAPTURE_LOG_ONLY","1");
                            }
                            if full_profile {
                                runtime::set_switch(&mut cmd,"SCARLETT_WAIT_CSV",&dir.join("wait-sites.csv").to_string_lossy());
                            }
                            self.log(i18n::catalog::message("launch.profile_path",&[("path",&dir.to_string_lossy())]),LogKind::Info);
                        }
                        Err(e)=>self.log(i18n::catalog::message("launch.profile_error",&[("error",&e.to_string())]),LogKind::Error),
                    }
                }
            }
            // Benchmark executable only: do not skip cinematics. The explicitly
            // selected experimental intro probe may traverse the startup UI.
            // Its render-target detector does not establish scene identity.
            if benchmark_ui::selected() {
                for key in ["SCARLETT_FAST_BOOT", "SCARLETT_SKIP_CUTSCENES", "SCARLETT_AUTO_INPUT"] {
                    runtime::set_switch(&mut cmd, key, "0");
                }
                if self.benchmark_auto_intro {
                    runtime::set_switch(&mut cmd,"SCARLETT_FAST_BOOT","1");
                    runtime::set_switch(&mut cmd,"SCARLETT_FAST_BOOT_ESC","0");
                    runtime::set_switch(&mut cmd,"SCARLETT_FAST_BOOT_SUSTAIN","1");
                    runtime::set_switch(&mut cmd,"SCARLETT_FAST_BOOT_GAP","1");
                    runtime::set_switch(&mut cmd,"SCARLETT_FAST_BOOT_MAX_S","180");
                    runtime::set_switch(&mut cmd,"SCARLETT_FAST_BOOT_MAX_FRAMES","3000");
                }
                for key in ["SCARLETT_KEYS", "SCARLETT_PRESS_FILE", "SCARLETT_KEYS_FROM_WORLD", "XCL_PRESS_AT"] {
                    runtime::clear_switch(&mut cmd,key);
                }
                if let Some(dir)=self.run_log.as_ref().map(|p|p.with_extension("intro-frames")) {
                    match std::fs::create_dir_all(&dir) {
                        Ok(()) => {
                            if self.benchmark_live_world {
                                for key in ["SCARLETT_CPU_PROFILE","SCARLETT_GPU_PROFILE","SCARLETT_CARD_SPANS"] {
                                    runtime::set_switch(&mut cmd,key,if self.benchmark_world_profile{"1"}else{"0"});
                                }
                                if self.benchmark_world_profile {
                                    runtime::set_switch(&mut cmd,"SCARLETT_LOG","warn,scarlett_gpu::host=info,scarlett_gpu::frame=info,scarlett_gpu::frametl=info,scarlett_gpu::gpuprof=info,scarlett_gpu::perf_window=info");
                                }
                                match benchmark_measurement::isolate_world_data(&dir) {
                                    Ok(data)=>{
                                        runtime::set_switch(&mut cmd,"SCARLETT_DATA_DIR",&data.to_string_lossy());
                                        cmd.env("XCL_DATA_ROOT",&data);
                                        self.log(format!("Isolated world data: {}",data.display()),LogKind::Info);
                                    }
                                    Err(e)=>{self.status=format!("Cannot isolate world data: {e}");self.log(self.status.clone(),LogKind::Error);return;}
                                }
                            }
                            runtime::set_switch(&mut cmd,"SCARLETT_CAPTURE",&dir.to_string_lossy());
                            runtime::set_switch(&mut cmd,"SCARLETT_CAPTURE_LOG","1");
                            runtime::set_switch(&mut cmd,"SCARLETT_CAPTURE_LOG_ONLY","1");
                            self.log(format!("Native frame telemetry: {}",dir.join("frames.csv").display()),LogKind::Info);
                        }
                        Err(e)=>{ self.status=format!("Cannot create native frame telemetry: {e}"); self.log(self.status.clone(),LogKind::Error); return; }
                    }
                } else {
                    self.status="Cannot record native frame telemetry: no session log".into();
                    return;
                }
            }
            self.fps_control_file = None;
            runtime::clear_switch(&mut cmd, "SCARLETT_FPS_CONTROL_FILE");
            if let Some(path) = self.run_log.as_ref().map(|p| {
                let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
                p.with_extension(format!("{}-{nonce}.fps-control", std::process::id()))
            }) {
                match display::write_fps_control(&path, self.config.display.fps_cap) {
                    Ok(()) => {
                        runtime::set_switch(&mut cmd, "SCARLETT_FPS_CONTROL_FILE", &path.to_string_lossy());
                        self.fps_control_file = Some(path);
                    }
                    Err(e) => self.log(format!("FPS live control unavailable: {e}"), LogKind::Error),
                }
            }
            self.play_output = Some(Arc::new(play_output::Output::new(file, MAX_LOG, MAX_LOG_BYTES)));
            self.log(format!("> {}  [{} preset, {}]", advanced_launch::command_line(&cmd), presets::label(&self.config.preset), self.build_label()), LogKind::Info);
            self.log(format!("  env: {}", env.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ")), LogKind::Info);
            if let Some(path)=self.run_log.as_ref().map(|p|p.with_extension("launch.json")) {
                match serde_json::to_vec_pretty(&advanced_launch::manifest(&cmd))
                    .map_err(std::io::Error::other).and_then(|v|std::fs::write(&path,v)) {
                    Ok(())=>self.log(i18n::catalog::message("launch.manifest_path",&[("path",&path.to_string_lossy())]),LogKind::Info),
                    Err(e)=>self.log(i18n::catalog::message("launch.manifest_error",&[("error",&e.to_string())]),LogKind::Error),
                }
            }
            return self.spawn(cmd, kind);
        }
        let cache = self.engine_cache_root().display().to_string();
        let _ = std::fs::create_dir_all(game::dxil_dir(&cache));
        let mut cmd = Command::new(self.classic_path());
        cmd.current_dir(&rt)
            .env("XCL_NO_WATCHDOG", "1")
            .env("XCL_DXC_DIR", &rt)
            .env("XCL_DXIL_CACHE", game::dxil_dir(&cache));
        match kind {
            RunKind::Play => {
                cmd.env("XCL_DXC_THREADS", "4").env("XCL_PSO_PRELOAD", "0").arg("run").arg(&game);
                for (k, v) in display::env(&self.config.display, self.monitors.len()) {
                    cmd.env(k, v);
                }
                if self.config.auto_menu {
                    let at: Vec<String> = (22..=70).step_by(6).map(|s| format!("{s}:A")).collect();
                    cmd.env("XCL_PRESS_AT", at.join(","));
                }
                self.fps = None;
                self.status = "Starting…".into();
                self.log(format!("> {} [{}] run \"{}\"", self.classic_path().display(), self.build_label(), game.display()), LogKind::Info);
            }
            RunKind::Pipelines => {
                cmd.arg("pipelines").arg(&game).args(["--threads", "2"]);
                self.world_progress = None;
                self.status = "Building world pipelines…".into();
                self.log(format!("> xcl.exe pipelines \"{}\" --threads 2", game.display()), LogKind::Info);
            }
            RunKind::Precompile => return,
        }
        self.spawn(cmd, kind);
    }

    /// Starts the shader build of the selected engine on its own thread (`shaderbuild`).
    pub(super) fn start_build(&mut self, game: PathBuf) {
        let world = self.world_selected();
        // World: keyed on the translator, so an engine update that keeps it resumes the build.
        let hash = if world { Some(self.shader_key()) } else { self.classic_hash().map(str::to_owned) }.unwrap_or_default();
        // Each preset has its own cache folder, so what was built is kept per folder too.
        let hash = if world { shaderbuild::state_key(&hash, &self.scarlett_cache()) } else { hash };
        let stop = Arc::new(AtomicBool::new(false));
        let env = if world {
            if let Err(error) = self.persist_play_config(&game) {
                self.play_after_build = false;
                self.play_archive_policy = None;
                self.status = format!("Cannot save runtime configuration: {error}");
                self.log(self.status.clone(), LogKind::Error);
                return;
            }
            self.play_env(&game)
        } else { Vec::new() };
        let job = shaderbuild::Job {
            world,
            exe: if world { self.scarlett_path() } else { self.classic_path() },
            runtime: if world { self.scarlett_dir() } else { self.classic_dir() },
            game,
            cache_dir: self.engine_cache_root().display().to_string(),
            hash,
            env,
            slow_secs: self.config.skip_slow.then_some(self.config.slow_secs.max(10)),
            stop: stop.clone(),
            pause: self.pause.clone(),
            tx: self.tx.clone(),
        };
        self.stop = Some(stop);
        self.pause.store(false, Ordering::Relaxed);
        self.running = Some(RunKind::Precompile);
        self.build = None;
        self.shader = None;
        self.pipelines = None;
        self.status = "Building shaders…".into();
        let provider = self.providers.runtime.clone();
        std::thread::spawn(move || provider.build_shaders(job));
    }
}
