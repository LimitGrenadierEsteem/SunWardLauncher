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
    auto_checked: Option<Instant>,
    frame_checked: Option<Instant>,
    frame_samples: Vec<f32>,
    catalog: Result<crate::benchmark_catalog::Catalog,String>,
    source_index: usize,
    world_confirmed_at: Option<Instant>,
    world_profile: bool,
    profile_begin: Option<u64>,
}

impl Benchmark {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut launcher = Launcher::new(cc);
        launcher.diagnostics.diagnostic_launch_pending = false;
        // Never auto-start a title from this frontend.
        launcher.play_after_build = false;
        launcher.fps = None;
        launcher.diagnostics.perf = None;
        let catalog=crate::benchmark_catalog::Catalog::load(std::path::Path::new(&launcher.config.game_path));
        Self { launcher, mode: 3, duration: 60, duration_edit: "60".into(), started: None, ended_elapsed: None, stopping: false, requested: false, confirm_boot: false, marker: None, report: String::new(), auto_start_wall: None, auto_checked: None, frame_checked: None, frame_samples: Vec::new(), catalog, source_index: 0, world_confirmed_at: None, world_profile: false, profile_begin: None }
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
        self.auto_checked = None;
        self.frame_checked = None;
        self.frame_samples.clear();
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

    fn poll_auto(&mut self, started: Instant) {
        if self.stopping{return;}
        if self.auto_checked.is_some_and(|t|t.elapsed()<Duration::from_secs(1)){return;}
        self.auto_checked=Some(Instant::now());
        if self.marker.is_none() {
            if started.elapsed()>=Duration::from_secs(180){
                self.report="Startup deadline exceeded; no verified scene and no benchmark score.".into();
                self.stop();return;
            }
            if let Some(ok)=self.launcher.logs.iter().rev().find_map(|(line,_)|crate::benchmark_measurement::boot_event(line)){
                if !ok{self.report="Runtime boot detector timed out; no sample.".into();self.stop();return;}
                if let Some(f)=self.frame_path().and_then(|p|crate::benchmark_measurement::read_frames(&p).ok()).and_then(|v|v.last().copied()){
                    self.marker=Some(f.id);self.auto_start_wall=Some(f.wall_ms);
                    self.report="3D candidate detected. Measuring unverified original-title workload.".into();
                }
            }
        } else if let (Some(marker),Some(wall),Some(path))=(self.marker,self.auto_start_wall,self.frame_path()){
            if let Ok(frames)=crate::benchmark_measurement::read_frames(&path){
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
    fn poll_world(&mut self,started:Instant){
        if self.stopping{return;}
        if self.world_confirmed_at.is_none(){
            if started.elapsed()>=Duration::from_secs(600){self.report="World confirmation deadline exceeded; no score.".into();self.stop();}
            return;
        }
        if self.auto_checked.is_some_and(|t|t.elapsed()<Duration::from_secs(1)){return;}
        self.auto_checked=Some(Instant::now());
        let Some(wall)=self.auto_start_wall else{return};
        if let Some(path)=self.frame_path(){
            if let Ok(frames)=crate::benchmark_measurement::read_frames(&path){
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

    fn metric(ui: &mut egui::Ui, name: &str, value: &str) {
        egui::Frame::new().fill(theme::BG_200).corner_radius(theme::RADIUS_MD).inner_margin(12).show(ui, |ui| {
            ui.set_min_width((ui.available_width()-2.).max(1.));
            ui.label(RichText::new(name).color(theme::TEXT_MUTED).font(theme::font(11., "semibold")));
            ui.label(RichText::new(value).color(theme::ACCENT).font(theme::font(26., "bold")));
        });
    }

    fn draw(&mut self, ctx: &egui::Context) {
        let running = self.launcher.running.is_some() || self.launcher.play_after_build;
        let actual = self.launcher.running == Some(RunKind::Play);
        let ready = self.launcher.engine_ready() && self.launcher.game_ok && self.launcher.world_selected();
        let cinematic = self.mode == 0;
        let can_start = !running && ready && !cinematic && self.confirm_boot && self.duration_valid();
        let (state, state_color) = if self.stopping && running { ("STOPPING",theme::WARNING) }
            else if actual && self.mode==3 && self.marker.is_some() { ("MEASURING",theme::SUCCESS) }
            else if actual && self.mode==3 && self.world_confirmed_at.is_some() { ("WARMUP",theme::ACCENT) }
            else if actual { ("RUNTIME ACTIVE",theme::SUCCESS) }
            else if running { ("PREPARING",theme::WARNING) }
            else if !self.report.is_empty() { ("SESSION ENDED",theme::TEXT_MUTED) }
            else if cinematic { ("UNAVAILABLE",theme::WARNING) }
            else if ready { ("READY",theme::SUCCESS) } else { ("NOT READY",theme::WARNING) };

        egui::TopBottomPanel::top("benchmark-header").exact_height(60.)
            .frame(egui::Frame::new().fill(theme::BG_100).inner_margin(egui::Margin::symmetric(20,8)))
            .show(ctx,|ui|{
                let (bounds,_)=ui.allocate_exact_size(Vec2::new(ui.available_width(),44.),Sense::hover());
                let min=egui::Rect::from_center_size(egui::pos2(bounds.right()-62.,bounds.center().y),Vec2::new(36.,36.));
                let close=egui::Rect::from_center_size(egui::pos2(bounds.right()-18.,bounds.center().y),Vec2::new(36.,36.));
                let drag=egui::Rect::from_min_max(bounds.min,egui::pos2(min.left()-8.,bounds.bottom()));
                let press=ui.input(|i|if i.pointer.button_pressed(egui::PointerButton::Primary){i.pointer.interact_pos()}else{None});
                if press.is_some_and(|at|drag.contains(at)){ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);}
                let p=ui.painter();
                p.text(egui::pos2(bounds.left(),bounds.center().y-1.),egui::Align2::LEFT_CENTER,"SUNWARD",theme::font(29.,"title"),theme::TEXT);
                p.text(egui::pos2(bounds.left()+166.,bounds.center().y-6.),egui::Align2::LEFT_CENTER,"GRAPHICS BENCHMARK",theme::font(12.,"semibold"),theme::ACCENT);
                p.text(egui::pos2(bounds.left()+166.,bounds.center().y+10.),egui::Align2::LEFT_CENTER,"V2.7  /  NATIVE RUNTIME",theme::font(10.,"regular"),theme::TEXT_FAINT);
                p.circle_filled(egui::pos2(min.left()-155.,bounds.center().y),4.,state_color);
                p.text(egui::pos2(min.left()-145.,bounds.center().y),egui::Align2::LEFT_CENTER,state,theme::font(11.,"semibold"),state_color);
                if theme::icon_button(ui,min,"benchmark-min",theme::Icon::Minimize,false,"Minimize"){ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));}
                if theme::icon_button(ui,close,"benchmark-close",theme::Icon::Close,true,"Close"){if running{self.stop();}ctx.send_viewport_cmd(egui::ViewportCommand::Close);}
            });

        // Sticky command bar: never scroll the launch/stop actions out of reach.
        egui::TopBottomPanel::bottom("benchmark-actions").exact_height(76.)
            .frame(egui::Frame::new().fill(theme::BG_100).inner_margin(egui::Margin::symmetric(20,12)))
            .show(ctx,|ui|{
                ui.horizontal(|ui|{
                    ui.vertical(|ui|{
                        ui.label(RichText::new(if ready{"NATIVE RUNTIME READY"}else{"RUNTIME OR GAME NOT READY"}).color(if ready{theme::SUCCESS}else{theme::WARNING}).font(theme::font(11.,"semibold")));
                        ui.label(RichText::new(if cinematic{"Original cinematic entry unavailable".into()}else if !self.duration_valid(){"Enter a duration between 15 and 300 seconds".into()}else if !self.confirm_boot && !running{"Confirm session safety to unlock Run".into()}else{format!("{}  /  {} s",Self::mode_name(self.mode),self.duration)}).color(theme::TEXT_MUTED).size(12.));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                        if running {
                            ui.add_enabled_ui(!self.stopping,|ui|{
                                if theme::vice_action(ui,"stop",if self.stopping{"Stopping..."}else{"Stop session"},theme::Kind::Secondary,180.,Some(theme::Icon::Stop)){self.stop();}
                            });
                        }else{
                            ui.add_enabled_ui(can_start,|ui|{
                                let label=match self.mode{0=>"Run cinematic",1=>"Launch original game",2=>"Run intro probe",_=>"Run World Benchmark"};
                                let rect=ui.allocate_exact_size(Vec2::new(238.,46.),Sense::hover()).0;
                                if theme::button(ui,rect,"start",label,theme::Kind::Primary,can_start,Some(theme::Icon::Play)){self.begin();}
                            });
                        }
                    });
                });
            });

        let sidebar=(ctx.screen_rect().width()*0.32).clamp(312.,365.);
        egui::SidePanel::left("benchmark-settings").exact_width(sidebar).resizable(false)
            .frame(egui::Frame::new().fill(theme::BG_100).inner_margin(16))
            .show(ctx,|ui|{
                ui.label(RichText::new("Test setup").font(theme::font(24.,"bold")).color(theme::TEXT));
                ui.label(RichText::new("Configure the original-title workload.").size(12.).color(theme::TEXT_MUTED));
                ui.add_space(10.);
                egui::ScrollArea::vertical().id_salt("settings-scroll").auto_shrink([false,false]).show(ui,|ui|{
                    ui.spacing_mut().item_spacing=Vec2::new(8.,8.);
                    Self::heading(ui,"01  /  WORKLOAD");
                    let modes=["Live World Benchmark","GTA VI Cinematic (unavailable)","Manual observation","Automatic intro probe"];
                    let order=[3,0,1,2];
                    let selected=order.iter().position(|v|*v==self.mode).unwrap_or(0);
                    ui.add_enabled_ui(!running,|ui|{
                        if let Some(i)=theme::vice_select(ui,"workload",&modes.map(str::to_owned),selected){
                            self.mode=order[i];self.confirm_boot=false;
                        }
                    });
                    Self::hint(ui,match self.mode{
                        0=>"Original scene entry is not verified.",
                        1=>"Manually mark and finish a live observation.",
                        2=>"Experimental startup input; not a verified scene.",
                        _=>"Original game world. Confirm the city before measuring."
                    });
                    if self.mode==0 {
                        self.draw_catalog(ui,running);
                    }else{
                        Self::section_rule(ui);
                        Self::heading(ui,"02  /  MEASUREMENT");
                        ui.add_enabled_ui(!running,|ui|{
                            ui.horizontal(|ui|{
                                ui.label(RichText::new(if self.mode==1{"Time limit"}else{"Sample duration"}).color(theme::TEXT));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                                    ui.label(RichText::new(format!("{} s",self.duration)).font(theme::font(16.,"bold")).color(theme::ACCENT));
                                });
                            });
                            let values=[30,60,120,180];
                            let selected=values.iter().position(|&n|n==self.duration).unwrap_or(usize::MAX);
                            if let Some(i)=theme::vice_segments(ui,"duration-presets",&values.map(|n|format!("{n}s")),selected){self.set_duration(values[i]);}
                            ui.horizontal(|ui|{
                                let width=(ui.available_width()-96.).max(80.);
                                let rect=ui.allocate_exact_size(Vec2::new(40.,48.),Sense::hover()).0;
                                if theme::button(ui,rect,"duration-minus","-",theme::Kind::Secondary,ui.is_enabled()&&self.duration>15,None){self.set_duration(self.duration.saturating_sub(5).max(15));}
                                let rect=ui.allocate_exact_size(Vec2::new(width,48.),Sense::hover()).0;
                                let enabled=ui.is_enabled();
                                if theme::text_field(ui,rect,"duration-field",&mut self.duration_edit,"Seconds",None,enabled).changed(){
                                    if let Ok(value)=self.duration_edit.trim().parse::<u32>(){
                                        if (15..=300).contains(&value){self.duration=value;}
                                    }
                                }
                                let rect=ui.allocate_exact_size(Vec2::new(40.,48.),Sense::hover()).0;
                                if theme::button(ui,rect,"duration-plus","+",theme::Kind::Secondary,ui.is_enabled()&&self.duration<300,None){self.set_duration((self.duration+5).min(300));}
                            });
                            if !self.duration_valid(){ui.label(RichText::new("Enter 15-300 seconds.").color(theme::WARNING).size(11.));}
                            if self.mode==3{
                                ui.add_space(5.);
                                ui.label(RichText::new("Measurement profile").color(theme::TEXT));
                                if let Some(i)=theme::vice_segments(ui,"profile",&["Baseline".into(),"Diagnostics".into()],usize::from(self.world_profile)){self.world_profile=i==1;}
                                Self::hint(ui,if self.world_profile{"CPU and GPU tracing enabled. Not comparable to baseline FPS."}else{"Frame telemetry only; CPU/GPU tracing disabled."});
                            }
                        });
                        Self::section_rule(ui);
                        Self::heading(ui,"03  /  SESSION SAFETY");
                        ui.add_enabled_ui(!running,|ui|{
                            ui.horizontal(|ui|{
                                let r=ui.allocate_exact_size(Vec2::new(44.,26.),Sense::hover()).0;
                                theme::switch(ui,r,"confirm-boot",&mut self.confirm_boot);
                                ui.label(RichText::new(match self.mode{2=>"Allow startup input",3=>"Use isolated save copy",_=>"Allow original title startup"}).color(theme::TEXT));
                            });
                        });
                        Self::hint(ui,match self.mode{3=>"Copies saves/settings into the session directory. Five-second warmup.",2=>"May enter menus or gameplay. Not a city identity check.",_=>"No automatic input or cinematic skipping."});
                        if !self.confirm_boot && !running {
                            Self::hint(ui,"Enable this option to unlock Run.");
                        }
                    }
                    Self::section_rule(ui);
                    Self::heading(ui,"RUNTIME");
                    theme::vice_section(ui,"runtime-details","Runtime details","Adapter, preset and paths",false,false,false,|ui|{
                        Self::field(ui,"Graphics adapter",&self.launcher.runtime.gpu_name);
                        Self::field(ui,"Launch preset",&self.launcher.config.preset);
                        Self::field(ui,"Runtime",&self.launcher.scarlett_path().display().to_string());
                        Self::field(ui,"Game directory",&self.launcher.config.game_path);
                    });
                    ui.add_space(8.);
                });
            });

        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BG_000).inner_margin(20)).show(ctx,|ui|{
            ui.spacing_mut().item_spacing=Vec2::new(10.,10.);
            egui::ScrollArea::vertical().id_salt("main-scroll").auto_shrink([false,false]).show(ui,|ui|{
                ui.horizontal(|ui|{
                    ui.label(RichText::new("Performance overview").font(theme::font(25.,"bold")).color(theme::TEXT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                        ui.label(RichText::new("RAGE  /  D3D12").color(theme::ACCENT).size(11.));
                    });
                });
                let hero_h=156.;
                let (rect,_)=ui.allocate_exact_size(Vec2::new(ui.available_width(),hero_h),Sense::hover());
                let p=ui.painter();
                p.rect_filled(rect,theme::RADIUS_LG,theme::BG_100);
                // Sunset gradient accent, no fabricated game viewport.
                let band=egui::Rect::from_min_max(rect.min,egui::pos2(rect.right(),rect.top()+5.));
                let mut mesh=egui::Mesh::default();
                for (pos,color) in [(band.left_top(),theme::ACCENT_FILL),(band.right_top(),theme::ACCENT_END),(band.right_bottom(),theme::ACCENT_END),(band.left_bottom(),theme::ACCENT_FILL)]{
                    mesh.colored_vertex(pos,color);
                }
                mesh.add_triangle(0,1,2);mesh.add_triangle(0,2,3);
                p.add(egui::Shape::mesh(mesh));
                p.rect_stroke(rect,theme::RADIUS_LG,egui::Stroke::new(1_f32,theme::LINE),egui::StrokeKind::Inside);
                let x=rect.left()+20.;
                p.text(egui::pos2(x,rect.top()+23.),egui::Align2::LEFT_TOP,"LIVE SESSION",theme::font(11.,"semibold"),theme::ACCENT);
                let title=if cinematic{"Cinematic unavailable"}else if actual && self.mode==3 && self.marker.is_some(){"Measuring live world"}else if actual && self.mode==3 && self.world_confirmed_at.is_some(){"Warming up"}else if actual{"Native runtime active"}else if running{"Preparing runtime"}else if !self.report.is_empty(){"Session ended"}else{"Ready to benchmark"};
                p.text(egui::pos2(x,rect.top()+46.),egui::Align2::LEFT_TOP,title,theme::font(28.,"bold"),theme::TEXT);
                let detail=if cinematic{"Original RAGE scene entry has not been verified."}else if actual{"Rendering is displayed in the original game window."}else{"Run the original title through the Sunward pipeline."};
                let galley=p.layout(detail.into(),theme::font(13.,"regular"),theme::TEXT_MUTED,(rect.width()-40.).max(1.));
                p.galley(egui::pos2(x,rect.top()+86.),galley,theme::TEXT_MUTED);
                p.circle_filled(egui::pos2(x+4.,rect.bottom()-19.),4.,state_color);
                p.text(egui::pos2(x+16.,rect.bottom()-19.),egui::Align2::LEFT_CENTER,state,theme::font(11.,"semibold"),state_color);

                if self.mode==3 && actual && self.world_confirmed_at.is_none(){
                    egui::Frame::new().fill(theme::BG_200).corner_radius(theme::RADIUS_MD).inner_margin(12).show(ui,|ui|{
                        ui.label(RichText::new("Confirm the visible city").font(theme::font(15.,"bold")).color(theme::TEXT));
                        Self::hint(ui,"Return to the game after confirmation. The five-second warmup excludes the initial transition.");
                        ui.add_enabled_ui(!self.stopping,|ui|{
                            if theme::vice_action(ui,"confirm-world","City visible - start measurement",theme::Kind::Primary,ui.available_width(),Some(theme::Icon::Play)){self.confirm_world();}
                        });
                    });
                }else if self.mode==1 && actual {
                    Self::hint(ui,"Mark only a visible original 3D scene; finish before returning to menus.");
                    ui.horizontal_wrapped(|ui|{
                        ui.add_enabled_ui(!self.stopping && self.marker.is_none(),|ui|{
                            if theme::vice_action(ui,"mark-scene","Mark scene start",theme::Kind::Primary,164.,None){self.mark_scene();}
                        });
                        ui.add_enabled_ui(!self.stopping && self.marker.is_some(),|ui|{
                            if theme::vice_action(ui,"finish-scene","Finish observation",theme::Kind::Secondary,180.,None){self.finish_scene();}
                        });
                    });
                }
                if !self.report.is_empty(){
                    egui::Frame::new().fill(theme::BG_200).corner_radius(theme::RADIUS_MD).inner_margin(12).show(ui,|ui|{
                        Self::heading(ui,"SESSION RESULT / STATUS");
                        ui.add(egui::Label::new(RichText::new(&self.report).color(theme::TEXT).size(13.)).wrap());
                    });
                }
                Self::heading(ui,"LIVE TELEMETRY");
                let interval=if actual{self.launcher.logs.iter().rev().find_map(|(line,_)|crate::perf::interval(line))}else{None};
                let elapsed=self.started.map(|s|format!("{:.1} s",self.ended_elapsed.unwrap_or_else(||s.elapsed()).as_secs_f32())).unwrap_or_else(||"--".into());
                ui.columns(3,|cols|{
                    Self::metric(&mut cols[0],"PRESENT FPS",&self.launcher.fps.filter(|_|actual).map(|v|format!("{v:.1}")).unwrap_or_else(||"--".into()));
                    Self::metric(&mut cols[1],"FRAME TIME (MS)",&interval.map(|(_,ms,_)|format!("{ms:.2}")).unwrap_or_else(||"--".into()));
                    Self::metric(&mut cols[2],"SESSION TIME",&elapsed);
                });
                Self::heading(ui,"FRAME TIME HISTORY");
                Self::frame_history(ui,&self.frame_samples);
                theme::vice_section(ui,"session-details","Session diagnostics","Runtime output and report paths",false,false,false,|ui|{
                    ui.label(RichText::new(&self.launcher.status).color(theme::TEXT));
                    if let Some(path)=&self.launcher.run_log{
                        Self::field(ui,"Runtime log",&path.display().to_string());
                    }
                    if let Some(path)=self.frame_path(){
                        Self::field(ui,"Frame CSV",&path.display().to_string());
                        for name in ["live-world-benchmark.json","world-pipeline.json"]{
                            let report=path.with_file_name(name);
                            if report.is_file(){Self::field(ui,name,&report.display().to_string());}
                        }
                    }
                    egui::ScrollArea::vertical().id_salt("runtime-log").max_height(180.).stick_to_bottom(true).show(ui,|ui|{
                        for (line,_) in self.launcher.logs.iter().rev().take(80).collect::<Vec<_>>().into_iter().rev(){
                            ui.add(egui::Label::new(RichText::new(line).monospace().size(11.).color(theme::TEXT_MUTED)).wrap());
                        }
                    });
                });
            });
        });
    }

    fn set_duration(&mut self,value:u32){
        self.duration=value.clamp(15,300);
        self.duration_edit=self.duration.to_string();
    }
    fn duration_valid(&self)->bool{
        self.duration_edit.trim().parse::<u32>().is_ok_and(|v|(15..=300).contains(&v)&&v==self.duration)
    }
    fn mode_name(mode:usize)->&'static str{
        match mode{0=>"GTA VI Cinematic",1=>"Manual observation",2=>"Automatic intro probe",_=>"Live World Benchmark"}
    }
    fn hint(ui:&mut egui::Ui,text:&str){
        ui.add(egui::Label::new(RichText::new(text).size(11.).color(theme::TEXT_MUTED)).wrap());
    }
    fn section_rule(ui:&mut egui::Ui){
        ui.add_space(5.);
        ui.separator();
        ui.add_space(5.);
    }
    fn draw_catalog(&mut self,ui:&mut egui::Ui,running:bool){
        theme::vice_section(ui,"scene-inventory","Resource inventory","No verified playable scenes",true,false,false,|ui|{
            if let Ok(c)=&self.catalog{
                Self::hint(ui,&format!("{} archives / {} full scans / {} unverified matches",c.archives.len(),c.full_count(),c.match_count()));
                let labels:Vec<String>=c.archives.iter().map(|a|a.archive.clone()).collect();
                if let Some(i)=theme::vice_select(ui,"archive-source",&labels,self.source_index){self.source_index=i;}
                if let Some(a)=c.archives.get(self.source_index){
                    Self::hint(ui,&format!("{} bytes / {} RPF9 headers",a.size,a.aligned_header_count));
                    Self::hint(ui,&format!("{} / {} text matches",a.coverage,a.plaintext_match_count));
                    Self::hint(ui,if a.decoded_catalog{"Catalog decoded"}else{"Internal catalog unavailable"});
                    if let Some(e)=&a.error{Self::hint(ui,e);}
                }
            }else if let Err(e)=&self.catalog{Self::hint(ui,e);}
            ui.add_enabled_ui(!running,|ui|{
                if theme::vice_action(ui,"reload-catalog","Reload inventory",theme::Kind::Secondary,ui.available_width(),None){
                    self.catalog=crate::benchmark_catalog::Catalog::load(std::path::Path::new(&self.launcher.config.game_path));
                    self.source_index=0;
                }
            });
        });
    }

    fn frame_history(ui:&mut egui::Ui,samples:&[f32]){
        let (r,_)=ui.allocate_exact_size(Vec2::new(ui.available_width(),158.),Sense::hover());
        let p=ui.painter();
        p.rect_filled(r,theme::RADIUS_MD,theme::BG_100);
        if samples.is_empty(){
            p.text(r.center(),egui::Align2::CENTER_CENTER,"Waiting for native frame samples",theme::font(12.,"regular"),theme::TEXT_MUTED);
            return;
        }
        let max=samples.iter().copied().fold(0_f32,f32::max).max(16.67);
        let plot=r.shrink2(Vec2::new(12.,20.));
        for fraction in [0_f32,0.5,1.] {
            let y=plot.bottom()-plot.height()*fraction;
            p.line_segment([egui::pos2(plot.left(),y),egui::pos2(plot.right(),y)],egui::Stroke::new(1_f32,theme::LINE));
        }
        let points=samples.iter().enumerate().map(|(i,ms)|egui::pos2(plot.left()+plot.width()*i as f32/(samples.len().saturating_sub(1).max(1) as f32),plot.bottom()-plot.height()*(*ms/max))).collect::<Vec<_>>();
        if points.len()==1{p.circle_filled(points[0],3.,theme::ACCENT);}else{p.add(egui::Shape::line(points,egui::Stroke::new(1.7_f32,theme::ACCENT)));}
        p.text(r.left_top()+Vec2::new(10.,4.),egui::Align2::LEFT_TOP,format!("{max:.1} ms"),theme::font(10.,"regular"),theme::TEXT_MUTED);
        p.text(r.right_bottom()-Vec2::new(10.,3.),egui::Align2::RIGHT_BOTTOM,"Last 120 native Present intervals",theme::font(10.,"regular"),theme::TEXT_MUTED);
    }

    fn heading(ui:&mut egui::Ui,text:&str){ui.label(RichText::new(text).font(theme::font(13.,"semibold")).color(theme::ACCENT));}
    fn field(ui:&mut egui::Ui,name:&str,value:&str){
        egui::Frame::new().fill(theme::BG_200).corner_radius(theme::RADIUS_SM).inner_margin(8).show(ui,|ui|{
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(name).color(theme::TEXT_MUTED).size(11.));
            ui.add(egui::Label::new(RichText::new(value).color(theme::TEXT).size(12.)).wrap());
        });
    }

}
impl eframe::App for Benchmark {
    fn update(&mut self, ctx:&egui::Context, _frame:&mut eframe::Frame) {
        i18n::catalog::set_language(i18n::Language::En);
        self.launcher.pump(ctx);
        if self.requested && self.launcher.running==Some(RunKind::Play) && self.frame_checked.is_none_or(|t|t.elapsed()>=Duration::from_secs(1)){
            self.frame_checked=Some(Instant::now());
            if let Some(frames)=self.frame_path().and_then(|p|crate::benchmark_measurement::read_frames(&p).ok()){
                self.frame_samples=frames.iter().rev().filter_map(|f|f.frame_ms.map(|v|v as f32)).filter(|ms|ms.is_finite()&&*ms>0.).take(120).collect::<Vec<_>>().into_iter().rev().collect();
            }
        }
        if self.requested && self.launcher.running==Some(RunKind::Play) {
            let started = *self.started.get_or_insert_with(Instant::now);
            if self.mode==3{self.poll_world(started);}else if self.mode==2{self.poll_auto(started);}else if !self.stopping && started.elapsed() >= Duration::from_secs(u64::from(self.duration)) { self.stop(); }
        }
        if self.launcher.running.is_none() && !self.launcher.play_after_build { self.requested = false; if self.marker.take().is_some() {self.report="Observation ended before a manual finish; raw frame log retained.".into();} }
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
