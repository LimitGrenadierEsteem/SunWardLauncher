use super::*;

impl Launcher {


    pub(crate) fn invalidate_save_listing(&mut self) {
        self.save_listing_generation = self.save_listing_generation.wrapping_add(1);
        self.saves = None;
        self.backups = None;
        self.saves_msg.clear();
    }

    pub fn refresh_saves(&mut self) {
        if self.saves_busy {
            return;
        }
        self.saves_busy = true;
        let (exe, env, tx) = (self.scarlett_path(), self.tool_env(), self.tx.clone());
        let provider = self.providers.runtime.clone();
        std::thread::spawn(move || {
            let r = provider.run_cli(&exe, &["saves".into(), "list".into()], &env).map(|t| cli::parse_saves(&t)).map_err(|e| {
                if cli::unknown_command(&e) { "This runtime build has no `saves` command; the launcher still backs up the save files before every Play.".to_string() } else { e }
            });
            let _ = tx.send(Message::Saves(r));
        });
    }


    pub fn list_backups(&mut self, slot: &str) {
        let (exe, env, tx, slot) = (self.scarlett_path(), self.tool_env(), self.tx.clone(), slot.to_string());
        let generation = self.save_listing_generation;
        let provider = self.providers.runtime.clone();
        std::thread::spawn(move || {
            let r = provider.run_cli(&exe, &["saves".into(), "restore".into(), slot.clone()], &env).map(|t| cli::parse_backups(&t));
            let _ = tx.send(Message::Backups(generation, slot, r));
        });
    }

    pub fn saves_command(&mut self, args: Vec<String>) {
        if self.saves_busy {
            return;
        }
        self.saves_busy = true;
        self.saves_msg = format!("Running scarlett saves {}…", args.join(" "));
        let (exe, env, tx) = (self.scarlett_path(), self.tool_env(), self.tx.clone());
        let provider = self.providers.runtime.clone();
        std::thread::spawn(move || {
            let mut a = vec!["saves".to_string()];
            a.extend(args);
            let _ = tx.send(Message::SavesDone(provider.run_cli(&exe, &a, &env)));
        });
    }


    pub fn refresh_crashes(&mut self) {
        if self.crashes_busy {
            return;
        }
        self.crashes_busy = true;
        let (exe, env, tx) = (self.scarlett_path(), self.tool_env(), self.tx.clone());
        let provider = self.providers.runtime.clone();
        std::thread::spawn(move || {
            let r = match provider.run_cli(&exe, &["crashes".into(), "list".into()], &env) {
                Ok(t) => Ok(t.lines().filter(|l| !l.trim().is_empty()).map(str::to_string).collect()),
                Err(e) if cli::unknown_command(&e) => {
                    // builds before fx-stable: read the crash folders and the old reports directly
                    let mut v = cli::crashes_from_folder(&cli::crash_dir());
                    if let Ok(rd) = std::fs::read_dir(saves::reports_dir()) {
                        let mut z: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".zip")).collect();
                        z.sort();
                        v.extend(z.into_iter().map(|n| format!("{n}  (crash report)")));
                    }
                    if v.is_empty() { Err("This runtime build has no `crashes` command and no crash folders were found.".into()) } else { Ok(v) }
                }
                Err(e) => Err(e),
            };
            let _ = tx.send(Message::Crashes(r));
        });
    }

    pub fn crash_report_text(&self) -> String {
        let mut t = format!("Sunward PC launcher v{VERSION}\nPreset: {}\nRuntime: {}\nGPU: {}\n", presets::label(&self.config.preset), self.build_label(), self.runtime.gpu_name);
        if let Some(v) = &self.verify {
            t += &format!("Game files: {} problem(s){}\n", v.problems(), if v.pack_problem { ", pack\\ incomplete or split" } else { "" });
        }
        if let Some(p) = self.diagnostics.perf.as_ref().and_then(perf::Perf::line) {
            t += &format!("Last run: {p}\n");
        }
        t += "\nCrashes:\n";
        match &self.crashes {
            Some(Ok(v)) => v.iter().for_each(|l| t += &format!("  {l}\n")),
            Some(Err(e)) => t += &format!("  {e}\n"),
            None => t += "  (not listed)\n",
        }
        t += "\nLog (last 150 lines):\n";
        let lines: Vec<String> = if let Some(crash) = &self.diagnostics.crash_log { crash.text.lines().map(str::to_owned).collect() } else if self.logs.is_empty() { self.last_log.clone() } else { self.logs.iter().map(|(l, _)| l.clone()).collect() };
        for l in &lines[lines.len().saturating_sub(150)..] {
            t += l;
            t.push('\n');
        }
        report::scrub(&t, &[(self.config.game_path.as_str(), "<game>"), (self.config.cache_dir.as_str(), "<cache>")])
    }
}
