use super::*;

impl Launcher {
    pub fn hardware_report(&mut self, ctx: &egui::Context) {
        let sys = self.providers.hardware.system();
        // A launcher opened after the run has no live log: the last run's log then (#170).
        let lines: Vec<String> = if let Some(crash) = &self.diagnostics.crash_log { crash.text.lines().map(str::to_owned).collect() } else if self.logs.is_empty() { self.last_log.clone() } else { self.logs.iter().map(|(t, _)| t.clone()).collect() };
        let tail = lines[lines.len().saturating_sub(200)..].join("\n");
        let folders = [(self.config.game_path.as_str(), "<game>"), (self.config.cache_dir.as_str(), "<cache>")];
        let hash = if self.world_selected() { self.effective_world_hash() } else { self.classic_hash() };
        let engine = format!("{}, {}", self.build_label(), hash.and_then(|h| h.get(..12)).unwrap_or("?"));
        let build = self.build.as_ref().map(|b| format!("\nLast shader build: {} in {}", b.name, flow::duration(b.started.elapsed().as_secs()))).unwrap_or_default();
        // Every field is scrubbed (fps lines can hold paths too), the log as well.
        let mut fields: Vec<(&str, String)> = vec![
            ("gpu", sys.gpu.clone()),
            ("driver", sys.driver.clone()),
            ("system", format!("{}; {} GB RAM; {}", sys.cpu, sys.ram_gb, sys.os)),
            ("runtime", format!("Launcher v{VERSION}; {engine}{build}; {} preset", presets::label(&self.config.preset))),
            ("fps", report::fps_summary_or(&lines, || perf::last_log().map(|p| perf::tail(&p, 200_000)).unwrap_or_default())),
        ];
        for f in &mut fields {
            f.1 = report::scrub(&f.1, &folders);
        }
        // The crash the last run left, and the newest entries of the crash list.
        let mut head = String::new();
        if let Some(crash) = &self.diagnostics.crash_log {
            head += &format!("Exit code: {}\n", crash.exit_label());
            if !crash.output_complete { head += "Output incomplete.\n"; }
        }
        if let Some(r) = self.diagnostics.crash_report.as_ref().and_then(|r| r.file_name()) {
            head += &format!("The last run crashed: {}\n", r.to_string_lossy());
        }
        if let Some(Ok(v)) = &self.crashes {
            head += "Crashes:\n";
            v.iter().rev().take(5).for_each(|l| head += &format!("  {l}\n"));
        }
        if !head.is_empty() {
            head.push('\n');
        }
        let head = report::scrub(&head, &folders);
        let scrubbed: Vec<String> = lines[lines.len().saturating_sub(200)..].iter().map(|l| report::scrub(l, &folders)).collect();
        let full = report::scrub(&format!("{head}Last {} log lines:\n```\n{tail}\n```", tail.lines().count()), &folders);
        // As many of the newest log lines as fit the URL; the rest is never silently lost.
        let notes = report::notes_that_fit(&fields, &head, &scrubbed);
        let trimmed = !notes.contains(&format!("Last {} log lines", scrubbed.len()));
        fields.push(("notes", notes));
        let url = report::issue_url(&fields);
        ctx.open_url(egui::OpenUrl::new_tab(&url));
        if !trimmed {
            self.diagnostics.report_note = "Opened a prefilled hardware report in your browser. Check it, add how far the game got, then submit.".into();
        } else {
            let mut all = fields.clone();
            if let Some(n) = all.last_mut() {
                n.1 = full;
            }
            ctx.copy_text(report::as_text(&all));
            self.diagnostics.report_note = "Opened a prefilled hardware report with the newest log lines; the full log is on your clipboard to paste if needed.".into();
        }
        self.log(self.diagnostics.report_note.clone(), LogKind::Info);
    }
}
