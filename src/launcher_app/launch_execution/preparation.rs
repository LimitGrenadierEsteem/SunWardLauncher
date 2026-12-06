use super::*;

impl Launcher {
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
