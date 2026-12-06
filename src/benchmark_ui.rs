//! Benchmark frontend shares the actual launcher theme and launch path.
use crate::{Launcher, RunKind, theme, i18n};
use eframe::egui::{self, RichText, Vec2, Sense};
use std::time::{Duration, Instant};

pub fn selected() -> bool { env!("CARGO_BIN_NAME") == "SunwardBenchmark" }

pub struct Benchmark {
    launcher: Launcher,
    mode: usize,
    duration: u32,
    duration_edit: String,
    started: Option<Instant>,
    ended_elapsed: Option<Duration>,
    stopping: bool,
    requested: bool,
    confirm_boot: bool,
    marker: Option<u64>,
    report: String,
    auto_start_wall: Option<f64>,
    frame_checked: Option<Instant>,
    frame_samples: Vec<f32>,
    frame_cache: crate::benchmark_measurement::FrameCache,
    report_paths: report_paths::ReportPaths,
    catalog: Result<crate::benchmark_catalog::Catalog,String>,
    source_index: usize,
    world_confirmed_at: Option<Instant>,
    world_profile: bool,
    profile_begin: Option<u64>,
}

mod render;
mod report_paths;

impl Benchmark {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut launcher = Launcher::new(cc);
        launcher.diagnostics.diagnostic_launch_pending = false;
        // Never auto-start a title from this frontend.
        launcher.play_after_build = false;
        launcher.fps = None;
        launcher.diagnostics.perf = None;
        let catalog=crate::benchmark_catalog::Catalog::load(std::path::Path::new(&launcher.config.game_path));
        Self { launcher, mode: 3, duration: 60, duration_edit: "60".into(), started: None, ended_elapsed: None, stopping: false, requested: false, confirm_boot: false, marker: None, report: String::new(), auto_start_wall: None, frame_checked: None, frame_samples: Vec::with_capacity(120), frame_cache: Default::default(), report_paths: Default::default(), catalog, source_index: 0, world_confirmed_at: None, world_profile: false, profile_begin: None }
    }

    fn stop(&mut self) {
        self.launcher.play_after_build = false;
        self.launcher.stop_run();
        self.stopping = true;
    }

    fn begin(&mut self) {
        if self.mode == 0 || !self.confirm_boot || !self.duration_valid() || self.launcher.running.is_some()
            || !self.launcher.world_selected() || !self.launcher.engine_ready() || !self.launcher.game_ok {
            return;
        }
        self.started = None;
        self.ended_elapsed = None;
        self.marker = None;
        self.auto_start_wall = None;
        self.frame_checked = None;
        self.frame_samples.clear();
        self.frame_cache.clear();
        self.launcher.benchmark_auto_intro = self.mode == 2;
        self.launcher.benchmark_live_world = self.mode == 3;
        self.world_confirmed_at = None;
        self.launcher.benchmark_world_profile = self.world_profile;
        self.profile_begin = None;
        self.report.clear();
        self.stopping = false;
        self.requested = true;
        self.launcher.fps = None;
        self.launcher.diagnostics.perf = None;
        self.launcher.logs.clear();
        self.launcher.start(RunKind::Play);
        if self.launcher.running.is_none() && !self.launcher.play_after_build { if self.requested { self.ended_elapsed=self.started.map(|s|s.elapsed()); } self.requested = false; }
    }

    fn frame_path(&self) -> Option<std::path::PathBuf> {
        self.launcher.run_log.as_ref().map(|p|p.with_extension("intro-frames").join("frames.csv"))
    }

    fn mark_scene(&mut self) {
        if self.launcher.running!=Some(RunKind::Play) || self.stopping {return;}
        let result=self.frame_path().ok_or_else(||"No native session log".to_string())
            .and_then(|p|crate::benchmark_measurement::read_frames(&p).map_err(|e|e.to_string()))
            .and_then(|v|v.last().map(|f|f.id).ok_or_else(||"Waiting for native presents".into()));
        match result {Ok(id)=>{self.marker=Some(id);self.report=format!("Manual observation started after frame {id}");},Err(e)=>self.report=e}
    }

    fn finish_scene(&mut self) {
        if let (Some(start),Some(path))=(self.marker,self.frame_path()){
            match crate::benchmark_measurement::finish(&path,start){
                Ok(result)=>{self.report=result;self.marker=None;self.stop();}
                Err(e)=>self.report=e,
            }
        }
    }

    fn poll_auto(&mut self, started: Instant, frames: &[crate::benchmark_measurement::Frame]) {
        if self.stopping{return;}
        if self.marker.is_none() {
            if started.elapsed()>=Duration::from_secs(180){
                self.report="Startup deadline exceeded; no verified scene and no benchmark score.".into();
                self.stop();return;
            }
            if let Some(ok)=self.launcher.logs.iter().rev().find_map(|(line,_)|crate::benchmark_measurement::boot_event(line)){
                if !ok{self.report="Runtime boot detector timed out; no sample.".into();self.stop();return;}
                if let Some(f)=frames.last().copied(){
                    self.marker=Some(f.id);self.auto_start_wall=Some(f.wall_ms);
                    self.report="3D candidate detected. Measuring unverified original-title workload.".into();
                }
            }
        } else if let (Some(marker),Some(wall),Some(path))=(self.marker,self.auto_start_wall,self.frame_path()){
            {
                if let Some(end)=frames.iter().find(|f|f.id>marker&&f.wall_ms-wall>=f64::from(self.duration)*1000.){
                    match crate::benchmark_measurement::finish_sample(&path,marker,Some(end.id),true){
                        Ok(report)=>{self.report=report;self.marker=None;self.stop();}
                        Err(error)=>{self.report=error;self.marker=None;self.stop();}
                    }
                    return;
                }
            }
            if started.elapsed()>=Duration::from_secs(180+u64::from(self.duration)+30){
                self.report="Sample deadline exceeded; raw frames retained.".into();self.marker=None;self.stop();
            }
        }
    }

    fn confirm_world(&mut self){
        if self.stopping||self.launcher.running!=Some(RunKind::Play)||self.world_confirmed_at.is_some(){return;}
        if let Some(frame)=self.frame_path().and_then(|p|crate::benchmark_measurement::read_frames(&p).ok()).and_then(|v|v.last().copied()){
            self.world_confirmed_at=Some(Instant::now());
            self.auto_start_wall=Some(frame.wall_ms);
            self.report="World confirmed. Return to the game window: 5-second warmup.".into();
        }else{self.report="Waiting for native Presents".into();}
    }
    fn poll_world(&mut self,started:Instant,frames:&[crate::benchmark_measurement::Frame]){
        if self.stopping{return;}
        if self.world_confirmed_at.is_none(){
            if started.elapsed()>=Duration::from_secs(600){self.report="World confirmation deadline exceeded; no score.".into();self.stop();}
            return;
        }
        let Some(wall)=self.auto_start_wall else{return};
        if let Some(path)=self.frame_path(){
            {
                if self.marker.is_none(){
                    if let Some(f)=frames.iter().find(|f|f.wall_ms>=wall+5000.){
                        self.marker=Some(f.id);self.auto_start_wall=Some(f.wall_ms);
                        self.profile_begin=self.launcher.run_log.as_ref().and_then(|p|std::fs::metadata(p).ok()).map(|m|m.len());
                        self.report="Measuring live world simulation. Keep game focused; do not enter menus.".into();
                    }
                }else if let Some(end)=frames.iter().find(|f|f.wall_ms-wall>=f64::from(self.duration)*1000.){
                    self.report=match crate::benchmark_measurement::world_sample(&path,self.marker.unwrap(),end.id,self.duration){
                        Ok(r)=>r,Err(e)=>format!("World sample rejected: {e}")};
                    if let (Some(log),Some(begin))=(&self.launcher.run_log,self.profile_begin){
                        if let Ok(meta)=std::fs::metadata(log){
                            match crate::benchmark_measurement::pipeline_report(log,begin,meta.len(),&path.with_file_name("world-pipeline.json"),self.world_profile){
                                Ok(r)=>{self.report.push_str(" / ");self.report.push_str(&r);}
                                Err(e)=>{self.report.push_str(" / Pipeline report unavailable: ");self.report.push_str(&e);}
                            }
                        }
                    }
                    self.marker=None;self.stop();return;
                }
            }
        }
        if self.world_confirmed_at.is_some_and(|t|t.elapsed()>=Duration::from_secs(120+u64::from(self.duration))){
            self.report="World sample deadline exceeded; no score.".into();self.marker=None;self.stop();
        }
    }


}
impl eframe::App for Benchmark {
    fn update(&mut self, ctx:&egui::Context, _frame:&mut eframe::Frame) {
        if i18n::catalog::language() != i18n::Language::En { i18n::catalog::set_language(i18n::Language::En); }
        self.launcher.pump(ctx);
        if self.requested && self.launcher.running==Some(RunKind::Play) {
            let started = *self.started.get_or_insert_with(Instant::now);
            let now=Instant::now();
            let due=self.frame_checked.is_none_or(|t|now.saturating_duration_since(t)>=Duration::from_secs(1));
            if due {
                self.frame_checked=Some(now);
                // One snapshot serves the graph and the automatic state machine.
                let mut cache=std::mem::take(&mut self.frame_cache);
                let frames=self.frame_path().and_then(|p|cache.refresh(&p).ok());
                if let Some(frames)=&frames {
                    self.frame_samples.clear();
                    self.frame_samples.extend(frames.iter().rev().filter_map(|f|f.frame_ms.map(|v|v as f32)).filter(|ms|ms.is_finite()&&*ms>0.).take(120));
                    self.frame_samples.reverse();
                }
                let frames=frames.unwrap_or(&[]);
                if self.mode==3 { self.poll_world(started,frames); }
                else if self.mode==2 { self.poll_auto(started,frames); }
                self.frame_cache=cache;
            }
            if self.mode!=2 && self.mode!=3 && !self.stopping && started.elapsed()>=Duration::from_secs(u64::from(self.duration)) { self.stop(); }
        }
        if self.launcher.running.is_none() && !self.launcher.play_after_build { self.requested = false; if self.marker.take().is_some() {self.report="Observation ended before a manual finish; raw frame log retained.".into();} }
        if !self.requested { self.frame_cache.clear(); }
        let frame_path = self.frame_path();
        self.report_paths.refresh(frame_path, Instant::now());
        self.draw(ctx);
        self.launcher.screenshot(ctx);
        ctx.request_repaint_after(Duration::from_millis(if self.requested {250} else {500}));
    }
    fn on_exit(&mut self, _gl:Option<&eframe::glow::Context>) {
        self.stop();
        drop(self.launcher.tray.take());
        std::thread::sleep(Duration::from_millis(250));
    }
}

pub fn run() -> eframe::Result {
    let size=if std::env::args().any(|a|a=="--ui-smoke-min") && std::env::args().any(|a|a.starts_with("--screenshot=")){[1000.,700.]}else{[1280.,850.]};
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(size)
            .with_min_inner_size([1000.,700.]).with_icon(crate::icon()).with_decorations(false),
        centered:true, persist_window:false,..Default::default()
    };
    eframe::run_native("Sunward Benchmark",options,Box::new(|cc|Ok(Box::new(Benchmark::new(cc)))))
}
