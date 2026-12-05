use super::*;

impl Launcher {
    /// Every PC preset uses the same native title launch contract.
    pub fn play_args(&self, game: &std::path::Path) -> Vec<String> {
        engine::world_args(game)
    }

    /// The World engine environment: the preset's, then Settings, Features, then the launcher's
    /// `scarlett.toml` (SCARLETT_CONFIG), written here.
    pub fn play_env(&self, game: &std::path::Path) -> Vec<(&'static str, String)> {
        let cache = self.scarlett_cache();
        let mut env = match presets::spec(&self.config.preset).mode {
            presets::PresetMode::Experimental => presets::experimental_env(game, &cache),
            presets::PresetMode::Look => presets::look_env(game, &cache),
            presets::PresetMode::Custom => {
                let mut e = engine::world_env(&self.config, game, &self.config.cache_dir);
                presets::set(&mut e, "SCARLETT_CACHE_DIR", cache.display().to_string());
                e
            }
            presets::PresetMode::Stable => presets::stable_env(game, &cache),
        };
        let t = &self.config.tuning;
        let fsr = tuning::fsr_available(&self.scarlett_dir(), game);
        for (k, v) in t.env(fsr) {
            presets::set(&mut env, k, v);
        }
        // World supports the native Present cap, independent of guest cadence.
        presets::set(&mut env, "SCARLETT_FPS_CAP", self.config.display.fps_cap.min(1000).to_string());
        for (k, v) in display::env(&self.config.display, 0).into_iter().filter(|(k, _)| *k == "XCL_WINDOW_MODE") {
            presets::set(&mut env, k, v);
        }
        // Every run logs the GPU host at info, so a report has enough to diagnose a black or slow
        // picture; the rest stays at the preset's level.
        let level = env.iter().find(|(k, _)| *k == "SCARLETT_LOG").map(|(_, v)| v.clone()).unwrap_or_else(|| "warn".into());
        if !level.contains("scarlett_gpu::host") {
            presets::set(&mut env, "SCARLETT_LOG", format!("{level},scarlett_gpu::host=info,scarlett_gpu::frame=info"));
        }
        if std::env::args().any(|a| a == "--launch-diagnostics" || a == "--launch-diagnostics-debug") {
            presets::set(&mut env, "SCARLETT_D3D12_DRED", "1".into());
            if std::env::args().any(|a| a == "--launch-diagnostics-debug") {
                presets::set(&mut env, "SCARLETT_D3D12_DEBUG", "1".into());
            }
        }
        let name = firstrun::clean_name(&self.config.player_name);
        if !name.is_empty() {
            presets::set(&mut env, firstrun::NAME_SWITCH, name);
        }
        let toml = runtime::data_dir().join("scarlett.toml");
        presets::set(&mut env, "SCARLETT_CONFIG", toml.display().to_string());
        env
    }

    /// Effective environment shared between launch and preview.
    pub fn effective_play_env(&self, game: &std::path::Path) -> Result<(Vec<(&'static str, String)>, bool), String> {
        let mut env = self.play_env(game);
            let full_profile = std::env::args().any(|a| a == "--profile-performance" || a == "--profile-gpu");
            if full_profile {
                let gpu = std::env::args().any(|a| a == "--profile-gpu");
                for (k,v) in [("SCARLETT_CPU_PROFILE","1"),("SCARLETT_GPU_PROFILE",if gpu {"1"} else {"0"}),
                    ("SCARLETT_CARD_SPANS",if gpu {"1"} else {"0"}),("SCARLETT_DESCRIPTOR_CACHE_STATS","1"),
                    ("SCARLETT_TEXTURE_PROFILE","1"),("SCARLETT_COPYBACK_PROFILE","1"),("SCARLETT_CAPTURE_LOG","1")] {
                    presets::set(&mut env,k,v.into());
                }
            }
            let cli = advanced_launch::cli_overrides(std::env::args().skip(1))?;
            advanced_launch::apply(&mut env,&self.config.advanced_launch,&cli)?;
            if std::env::args().any(|a| a == "--launch-diagnostics" || a == "--launch-diagnostics-debug") {
                advanced_launch::diagnostic_memory_overrides(&mut env, |key| std::env::var(key).ok());
                // A saved faults-only profile must not silently disable
                // breadcrumbs during an explicitly requested diagnostic run.
                if !cli.contains_key("SCARLETT_D3D12_DRED") {
                    let debug=std::env::args().any(|a|a=="--launch-diagnostics-debug");
                    presets::set(&mut env,"SCARLETT_D3D12_DRED",if debug {"1"} else {"light"}.into());
                }
            }

            advanced_launch::profile_log(&mut env);
            Ok((env, full_profile))
    }

    /// Called only for a real launch or shader build, never from a preview.
    pub(super) fn persist_play_config(&self, game: &std::path::Path) -> std::io::Result<()> {
        let fsr = tuning::fsr_available(&self.scarlett_dir(), game);
        tuning::write_toml(&runtime::data_dir().join("scarlett.toml"), &self.config.tuning.toml_keys(fsr))
    }
}
