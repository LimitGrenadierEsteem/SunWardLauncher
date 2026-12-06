use super::*;

/// Runs one engine process, streaming its lines to the log and to `on_line`.
pub(super) fn run(mut cmd: Command, job: &Job, idle: Option<Duration>, mut on_line: impl FnMut(&str)) -> Result<Outcome, String> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW (output is piped to the Logs page), BELOW_NORMAL_PRIORITY_CLASS
        cmd.creation_flags(0x0800_0000 | 0x0000_4000);
    }
    let mut child = cmd.spawn().map_err(|e| format!("could not start {}: {e}", job.exe.display()))?;
    let (ltx, lrx) = channel::<String>();
    for s in [child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>)]
        .into_iter()
        .flatten()
    {
        let ltx = ltx.clone();
        std::thread::spawn(move || crate::split_lines(s, |l| {
            let _ = ltx.send(l);
        }));
    }
    drop(ltx);
    let mut last = Instant::now();
    let mut exited: Option<Option<i32>> = None;
    let mut suspended = false;
    loop {
        match lrx.recv_timeout(Duration::from_millis(250)) {
            Ok(l) => {
                last = Instant::now();
                on_line(&l);
                let _ = job.tx.send(Message::Log(l, LogKind::Out));
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => {
                if let Some(code) = exited {
                    return Ok(Outcome::Exit(code));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        on_line("");
        let want = job.pause.load(Ordering::Relaxed);
        if want != suspended && exited.is_none() && crate::firstrun::set_suspended(&child, want) {
            suspended = want;
            log(&job.tx, if want { "Paused: the preparation is suspended." } else { "Resumed." });
        }
        if suspended {
            last = Instant::now();
        }
        if job.stop.load(Ordering::Relaxed) {
            if suspended {
                crate::firstrun::set_suspended(&child, false);
            }
            let _ = child.kill();
            let _ = child.wait();
            return Ok(Outcome::Stopped);
        }
        if idle.is_some_and(|d| last.elapsed() >= d) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(Outcome::Idle);
        }
        if exited.is_none() {
            if let Ok(Some(s)) = child.try_wait() {
                exited = Some(s.code());
            }
        }
    }
}
