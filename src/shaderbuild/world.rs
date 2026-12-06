use super::*;

pub(super) fn world(job: &Job) -> Result<String, String> {
    let path = state_path(&job.cache_dir, true);
    let mut st = State::load(&path, &job.hash);
    let phases = if engine::PRECOMPILED_GRAPHICS { 2 } else { 1 };
    let warm_share = if phases == 2 { 0.3 } else { 1.0 };
    let now = Instant::now();
    let mut p = Progress {
        phase: 1,
        phases,
        name: "Translating shaders",
        done: 0,
        total: engine::WARM_TOTAL,
        current: String::new(),
        current_since: now,
        last_output: now,
        overall: 0.,
        on_demand: st.on_demand.len() as u64 * engine::CHUNK,
        started: now,
        jobs: 1,
    };
    let base = |c: &mut Command| {
        c.current_dir(&job.runtime);
        for (k, v) in &job.env {
            crate::runtime::set_switch(c, k, v);
        }
    };
    if st.warm {
        log(&job.tx, "Shaders already translated for this engine build: skipping `scarlett warm`.");
    } else {
        p.jobs = engine::jobs(cores(), free_mb(), 512);
        let mut cmd = Command::new(&job.exe);
        base(&mut cmd);
        cmd.args(engine::warm_args(&job.game, p.jobs));
        log(&job.tx, format!("> scarlett warm \"{}\" --jobs {}  (phase 1 of {phases}: translate every shader, about 3 min; already translated ones are read from the cache)", job.game.display(), p.jobs));
        p.current = "Working, first progress report soon".into();
        send(job, &p);
        let mut tick = Instant::now();
        let dir = shader_dir(job);
        let mut counted = Instant::now();
        let out = run(cmd, job, None, |l| {
            if let Some(n) = engine::parse_warm(l) {
                p.done = p.done.max(n.min(p.total));
                p.current = "translating shaders".into();
                p.current_since = Instant::now();
            }
            if counted.elapsed() >= Duration::from_secs(3) {
                counted = Instant::now();
                let n = engine::count_cached_shaders(&dir).min(p.total);
                if n > p.done {
                    p.done = n;
                    p.last_output = Instant::now();
                }
            }
            if let Some((t, r)) = engine::parse_warm_end(l) {
                p.done = t + r;
                p.total = p.total.max(p.done);
            }
            if !l.is_empty() {
                p.last_output = Instant::now();
            }
            p.overall = warm_share * p.done as f32 / p.total.max(1) as f32;
            if !l.is_empty() || tick.elapsed() >= Duration::from_secs(1) {
                tick = Instant::now();
                send(job, &p);
            }
        })?;
        match out {
            Outcome::Exit(Some(0)) => {
                st.warm = true;
                st.save(&path);
            }
            Outcome::Exit(c) => return Err(format!("scarlett warm failed (exit code {c:?}); see Logs")),
            Outcome::Stopped | Outcome::Idle => return Err("Stopped. Press Build shaders again to resume.".into()),
        }
    }
    if phases == 2 {
        p.phase = 2;
        p.name = "Preparing shaders";
        p.total = st.total.unwrap_or(engine::GRAPHICS_TOTAL);
        p.jobs = engine::jobs(cores(), free_mb(), 1024);
        let idle = job.slow_secs.map(Duration::from_secs);
        while st.total.is_none_or(|t| st.next < t) {
            let skip = st.next;
            let mut cmd = Command::new(&job.exe);
            base(&mut cmd);
            cmd.args(engine::graphics_args(&job.game, p.jobs, skip, engine::CHUNK));
            log(&job.tx, format!("> scarlett precompile-graphics --jobs {} --skip {skip} --limit {}  (phase 2 of 2, prepare shaders: makes the graphics pipelines now, at low priority, so moving in the world does not stutter on first use; Stop resumes later)", p.jobs, engine::CHUNK));
            p.current = format!("pipeline records {}–{}", skip + 1, skip + engine::CHUNK);
            p.current_since = Instant::now();
            p.done = skip;
            send(job, &p);
            let mut records = None;
            let mut tick = Instant::now();
            let out = run(cmd, job, idle, |l| {
                if let Some(n) = engine::parse_graphics(l) {
                    p.done = skip + n;
                }
                if let Some(n) = engine::parse_graphics_end(l) {
                    records = Some(n);
                }
                if !l.is_empty() {
                    p.last_output = Instant::now();
                }
                p.overall = warm_share + (1. - warm_share) * p.done as f32 / p.total.max(1) as f32;
                if !l.is_empty() || tick.elapsed() >= Duration::from_secs(1) {
                    tick = Instant::now();
                    send(job, &p);
                }
            })?;
            match out {
                Outcome::Exit(Some(0)) => {
                    let n = records.unwrap_or(engine::CHUNK);
                    if n < engine::CHUNK {
                        st.total = Some(skip + n);
                        p.total = skip + n;
                    }
                    st.next = skip + n.max(1).min(engine::CHUNK);
                }
                Outcome::Idle => {
                    log(&job.tx, format!("Records {}–{} printed nothing for {} s: left to compile in game.", skip + 1, skip + engine::CHUNK, job.slow_secs.unwrap_or(0)));
                    st.on_demand.push(skip);
                    st.next = skip + engine::CHUNK;
                    p.on_demand += engine::CHUNK;
                }
                Outcome::Exit(c) => return Err(format!("scarlett precompile-graphics failed (exit code {c:?}); see Logs")),
                Outcome::Stopped => {
                    st.save(&path);
                    return Err("Stopped. Press Build shaders again to resume.".into());
                }
            }
            st.save(&path);
        }
    }
    finish(job, &mut p);
    Ok(if st.on_demand.is_empty() {
        format!("Shaders built in {}.", flow::duration(p.started.elapsed().as_secs()))
    } else {
        format!("Shaders built in {}; {} pipeline chunks compile in game.", flow::duration(p.started.elapsed().as_secs()), st.on_demand.len())
    })
}

/// The 0.4.6 runtime: `scarlett shaders <game>` translates every shader into the cache, then
/// `scarlett warm` makes the host pipelines of those earlier runs recorded. Both skip what is
/// already done, so a stop resumes; `warm` prints only every 1,000 pipelines, so the slow-step
/// stop does not apply to it.
pub(super) fn world_split(job: &Job) -> Result<BuildCompletion, String> {
    let path = state_path(&job.cache_dir, true);
    let mut st = State::load(&path, &job.hash);
    let share = 0.8;
    let now = Instant::now();
    let mut p = Progress {
        phase: 1,
        phases: 2,
        name: "Translating shaders",
        done: 0,
        total: engine::SHADERS_TOTAL,
        current: String::new(),
        current_since: now,
        last_output: now,
        overall: 0.,
        on_demand: 0,
        started: now,
        jobs: 1,
    };
    let base = |c: &mut Command| {
        c.current_dir(&job.runtime);
        for (k, v) in &job.env {
            crate::runtime::set_switch(c, k, v);
        }
    };
    let mut untranslated = 0;
    if !st.warm {
        let dir = shader_dir(job);
        if let Some((translator, cached)) = matching_cli_shader_cache(&dir, &job.hash) {
            log(&job.tx, format!("Reusing {cached} existing cached shaders for matching translator ({translator}); skipping `scarlett shaders`."));
            st.warm = true;
            st.save(&path);
        }
    }
    if st.warm {
        log(&job.tx, "Shaders already translated for this engine build: skipping `scarlett shaders`.");
    } else {
        p.jobs = engine::jobs(cores(), free_mb(), 512);
        let mut cmd = Command::new(&job.exe);
        base(&mut cmd);
        cmd.args(engine::shaders_args(&job.game, p.jobs));
        log(&job.tx, format!("> scarlett shaders \"{}\" --jobs {}  (phase 1 of 2: translate every shader, a few minutes; already translated ones are skipped)", job.game.display(), p.jobs));
        // The engine reads the game files first and prints its first count only after that.
        p.name = "Scanning game files";
        p.current = "Working, first progress report soon".into();
        send(job, &p);
        let mut tick = Instant::now();
        let dir = shader_dir(job);
        let mut counted = Instant::now();
        let out = run(cmd, job, None, |l| {
            let reported = engine::parse_shaders(l).or_else(|| engine::parse_prepare_named(l).filter(|(n, _, _)| *n == "shaders").map(|(_, d, t)| {
                if t > 0 {
                    p.total = t;
                }
                d
            }));
            if let Some(n) = reported {
                p.name = "Translating shaders";
                p.done = p.done.max(n);
                p.total = p.total.max(p.done);
                p.current = "translating shaders".into();
                p.current_since = Instant::now();
            }
            // Between progress lines: count the translations landing in the cache folder.
            if counted.elapsed() >= Duration::from_secs(3) {
                counted = Instant::now();
                let n = engine::count_cached_shaders(&dir);
                if n > p.done {
                    p.name = "Translating shaders";
                    p.done = n.min(p.total);
                    p.current = "translating shaders".into();
                    p.last_output = Instant::now();
                }
            }
            if let Some(f) = engine::parse_shaders_failed(l) {
                untranslated = f;
            }
            if !l.is_empty() {
                p.last_output = Instant::now();
            }
            p.overall = share * p.done as f32 / p.total.max(1) as f32;
            if !l.is_empty() || tick.elapsed() >= Duration::from_secs(1) {
                tick = Instant::now();
                send(job, &p);
            }
        })?;
        match out {
            Outcome::Exit(Some(0)) if engine::too_few_shaders(p.done) => {
                return Err(format!(
                    "Preparation translated only {} shaders (about {} expected) from {}: wrong game folder, or the engine cannot read it. Nothing was marked as prepared; see Logs.",
                    p.done,
                    engine::SHADERS_TOTAL,
                    job.game.display()
                ));
            }
            Outcome::Exit(Some(0)) => {
                st.warm = true;
                st.save(&path);
            }
            Outcome::Exit(c) => return Err(format!("scarlett shaders failed (exit code {c:?}){}; see Logs", agility_note(&job.exe))),
            Outcome::Stopped | Outcome::Idle => return Err("Stopped. Press Build shaders again to resume.".into()),
        }
    }
    let shader_total = p.total;
    p.phase = 2;
    p.name = "Preparing pipelines";
    p.done = 0;
    p.total = 0;
    p.jobs = engine::jobs(cores(), free_mb(), 1024);
    p.current = "reading the pipelines earlier runs recorded".into();
    p.current_since = Instant::now();
    p.overall = share;
    // The most complete pipeline step this engine offers; `warm` when there is nothing better.
    let cmds = help(job).map(|h| crate::prep::commands(&h)).unwrap_or_default();
    let step = crate::prep::pipeline_command(&cmds).unwrap_or("warm");
    let mut planned = None;
    let mut empty_inventory = false;
    let out = pipelines(job, &base, &mut p, share, step, &mut planned, &mut empty_inventory)?;
    // Both modern commands require the same recorded book. Retrying warm cannot create it.
    // Other failures must remain failures, not silently produce a prepared stamp.
    match out {
        Outcome::Exit(Some(0)) => {}
        Outcome::Exit(Some(c)) if c != 0 && empty_inventory => {
            p.name = "Awaiting pipeline recording";
            p.current = "Shaders translated; record pipelines during gameplay".into();
            send(job, &p);
            let mut note = "Shader translation finished; no recorded pipelines yet. Play to record them, then prepare again.".to_string();
            if untranslated != 0 {
                note.push_str(&format!(" {untranslated} shaders could not be translated; see Logs."));
            }
            return Ok(BuildCompletion::AwaitingInventory(note));
        }
        Outcome::Exit(c) => return Err(format!("scarlett {step} failed (exit code {c:?}); see Logs")),
        Outcome::Stopped | Outcome::Idle => return Err("Stopped. Press Build shaders again to resume.".into()),
    }
    let took = flow::duration(p.started.elapsed().as_secs());
    if p.total == 0 {
        p.total = shader_total;
    }
    finish(job, &mut p);
    Ok(BuildCompletion::Prepared(done_note(&took, untranslated, shader_total)))
}
