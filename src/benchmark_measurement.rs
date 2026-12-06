//! Manual observation markers for actual runtime presents. This is not a
//! verified RAGE cinematic event stream or a matched-scene benchmark.
use std::{fs, path::Path};

#[derive(Debug, Clone, Copy)]
pub struct Frame { pub id: u64, pub wall_ms: f64, pub frame_ms: Option<f64>, pub draws: u64 }

const HEADER: &str = "frame,after_anchor,wall_ms,anchor_ms,frame_ms,drawn,saved,cut,probe_levels";
mod frame_cache;
pub use frame_cache::FrameCache;

pub fn read_frames(path:&Path)->std::io::Result<Vec<Frame>>{
    let data=fs::read_to_string(path)?;
    // Ignore a trailing partial row while the runtime is writing.
    let complete=data.rsplit_once('\n').map(|(s,_)|s).unwrap_or("");
    parse(complete)
}
fn parse(data:&str)->std::io::Result<Vec<Frame>>{
    let mut lines=data.lines();
    if lines.next()!=Some(HEADER){
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Unsupported runtime frame log schema"));
    }
    let mut frames=Vec::new();
    append_frames(&mut frames, lines);
    Ok(frames)
}
fn append_frames<'a>(frames:&mut Vec<Frame>, lines:impl Iterator<Item=&'a str>){
    for line in lines{
        let mut f=line.split(',');
        let Some(id)=f.next().and_then(|v|v.parse::<u64>().ok()) else {continue};
        let Some(wall)=f.nth(1).and_then(|v|v.parse::<f64>().ok()).filter(|v|v.is_finite()&&*v>=0.) else {continue};
        let ms=f.nth(1).and_then(|v|v.parse::<f64>().ok()).filter(|v|v.is_finite()&&*v>0.);
        if frames.last().is_some_and(|p:&Frame|p.id>=id||p.wall_ms>wall){continue;}
        let draws=f.next().and_then(|v|v.parse().ok()).unwrap_or(0);
        frames.push(Frame{id,wall_ms:wall,frame_ms:ms,draws});
    }
}

pub fn finish(path:&Path,start:u64)->Result<String,String>{
    finish_sample(path,start,None,false)
}

/// A bounded, explicitly unverified sample after the existing runtime boot detector.
pub fn finish_sample(path:&Path,start:u64,end:Option<u64>,automatic:bool)->Result<String,String>{
    let frames=read_frames(path).map_err(|e|e.to_string())?;
    // Only intervals between two presents strictly after the start marker.
    let range:Vec<_>=frames.iter().filter(|f|f.id>start&&end.is_none_or(|last|f.id<=last)).collect();
    if range.len()<2{return Err("Not enough native presents after the manual marker".into());}
    let mut ms:Vec<f64>=range.iter().skip(1).filter_map(|f|f.frame_ms).collect();
    if ms.is_empty(){return Err("No valid frame intervals".into());}
    ms.sort_by(f64::total_cmp);
    let elapsed=range.last().unwrap().wall_ms-range[0].wall_ms;
    if elapsed<=0.{return Err("Invalid elapsed frame time".into());}
    let fps=(range.len()-1) as f64*1000./elapsed;
    let pct=|p:f64|ms[((p*ms.len() as f64).ceil() as usize).saturating_sub(1).min(ms.len()-1)];
    let report=serde_json::json!({"schema":1,"kind":if automatic{"automatic_intro_probe_unverified"}else{"manual_original_title_observation"},"verified_cinematic":false,
        "start_marker_frame":start,"first_present":range[0].id,"last_present":range.last().unwrap().id,
        "present_intervals":range.len()-1,"valid_frame_intervals":ms.len(),"elapsed_ms":elapsed,
        "average_present_fps":fps,"p50_ms":pct(0.5),"p95_ms":pct(0.95),"p99_ms":pct(0.99),
        "source":path.display().to_string()});
    let out=path.with_file_name(if automatic {"auto-intro-probe.json"} else {"manual-scene-observation.json"});
    use std::io::Write;
    let mut file=fs::OpenOptions::new().create_new(true).write(true).open(&out).map_err(|e|e.to_string())?;
    file.write_all(&serde_json::to_vec_pretty(&report).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    Ok(format!("Observed {:.2} FPS / P95 {:.2} ms / P99 {:.2} ms / {}",fps,pct(0.95),pct(0.99),out.display()))
}

pub fn boot_event(line:&str)->Option<bool>{
    if let Some((_,tail))=line.split_once("fast boot: stopped without world after "){
        return (tail.contains("(time limit)")||tail.contains("(frame limit)")).then_some(false);
    }
    let tail=line.split_once("fast boot: in world after ")?.1;
    if tail.contains("(render targets)"){Some(true)}
    else if tail.contains("(time limit)")||tail.contains("(frame limit)"){Some(false)}
    else{None}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn detects_only_render_target_boot_event(){
        assert_eq!(boot_event("fast boot: in world after 20 frames, 4.0 s (render targets)"),Some(true));
        assert_eq!(boot_event("fast boot: in world after 20 frames, 4.0 s (time limit)"),Some(false));
        assert_eq!(boot_event("fast boot: stopped without world after 20 frames, 4.0 s (frame limit)"),Some(false));
        assert_eq!(boot_event("fast boot: stopped without world after 20 frames, 4.0 s (time limit)"),Some(false));
        assert_eq!(boot_event("fast boot: stopped without world after invalid"),None);
        assert_eq!(boot_event("fast boot: still booting"),None);
    }
    #[test] fn parses_real_schema_and_missing_first_interval(){
        let text="frame,after_anchor,wall_ms,anchor_ms,frame_ms,drawn,saved,cut,probe_levels\n1,,0,,,100,0,,\n2,,20,,20,100,0,,\n3,,40,,20,100,0,,";
        let f=parse(text).unwrap();
        assert_eq!(f.len(),3);assert_eq!(f[0].frame_ms,None);assert_eq!(f[2].frame_ms,Some(20.));assert_eq!(f[2].draws,100);
    }
}

pub fn isolate_world_data(dir:&Path)->std::io::Result<std::path::PathBuf>{
    let dest=dir.join("world-data");
    fs::create_dir(&dest)?;
    let source=std::env::var_os("SCARLETT_DATA_DIR").filter(|s|!s.is_empty())
        .map(std::path::PathBuf::from).unwrap_or_else(||crate::runtime::data_dir().join("data"));
    if source.is_dir(){
        let mut bytes=0u64;
        for entry in fs::read_dir(source)?{
            let entry=entry?;
            if !entry.file_type()?.is_dir(){continue;}
            for rel in ["saves","storage/settings"]{
                let from=entry.path().join(rel);
                if from.is_dir(){copy_world_seed(&from,&dest.join(entry.file_name()).join(rel),&mut bytes,0)?;}
            }
        }
    }
    Ok(dest)
}
fn copy_world_seed(from:&Path,to:&Path,bytes:&mut u64,depth:u32)->std::io::Result<()>{
    if depth>16 || fs::symlink_metadata(from)?.file_type().is_symlink(){
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Unsupported save directory"));
    }
    fs::create_dir_all(to)?;
    for item in fs::read_dir(from)?{
        let item=item?;let kind=item.file_type()?;
        if kind.is_symlink(){continue;}
        let target=to.join(item.file_name());
        if kind.is_dir(){copy_world_seed(&item.path(),&target,bytes,depth+1)?;}
        else if kind.is_file(){
            *bytes=bytes.saturating_add(item.metadata()?.len());
            if *bytes>256*1024*1024{return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Save seed too large"));}
            fs::copy(item.path(),target)?;
        }
    }
    Ok(())
}
/// Real world observation; scene identity is user-confirmed, not engine-confirmed.
pub fn world_sample(path:&Path,start:u64,end:u64,requested_s:u32)->Result<String,String>{
    let frames=read_frames(path).map_err(|e|e.to_string())?;
    let range:Vec<_>=frames.iter().filter(|f|f.id>=start&&f.id<=end).collect();
    if range.len()<2||range[0].id!=start||range.last().unwrap().id!=end
        ||range.windows(2).any(|p|p[1].id!=p[0].id.saturating_add(1)){
        return Err("Missing native frame intervals; no world benchmark score".into());
    }
    let elapsed=range.last().unwrap().wall_ms-range[0].wall_ms;
    if elapsed<f64::from(requested_s)*1000. || !elapsed.is_finite(){return Err("Incomplete world sample".into());}
    let mut times:Vec<f64>=range.windows(2).map(|p|p[1].wall_ms-p[0].wall_ms).collect();
    if times.iter().any(|t|!t.is_finite()||*t<=0.){return Err("Invalid frame timestamps".into());}
    times.sort_by(f64::total_cmp);
    let pct=|p:f64|times[((p*times.len() as f64).ceil() as usize).saturating_sub(1).min(times.len()-1)];
    let slowest=(times.len().div_ceil(100)).max(1);
    let low=1000./(times.iter().rev().take(slowest).sum::<f64>()/slowest as f64);
    let fps=times.len() as f64*1000./elapsed;
    let draws=range.iter().skip(1).map(|f|f.draws as f64).sum::<f64>()/times.len() as f64;
    let report=serde_json::json!({"schema":1,"kind":"live_world_benchmark","scene_identity":"user_confirmed_visible_world","verified_cinematic":false,"engine_verified_city":false,
        "warmup_seconds":5,"requested_sample_seconds":requested_s,"first_present":start,"last_present":end,
        "present_intervals":times.len(),"elapsed_ms":elapsed,"average_present_fps":fps,"p50_ms":pct(0.5),"p95_ms":pct(0.95),"p99_ms":pct(0.99),
        "one_percent_low_fps":low,"mean_draws_per_present":draws,"source":path.display().to_string()});
    use std::io::Write;
    let out=path.with_file_name("live-world-benchmark.json");
    let mut file=fs::OpenOptions::new().create_new(true).write(true).open(&out).map_err(|e|e.to_string())?;
    file.write_all(&serde_json::to_vec_pretty(&report).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    Ok(format!("World: {:.2} FPS / 1% low {:.2} / P95 {:.2} ms / P99 {:.2} ms",fps,low,pct(0.95),pct(0.99)))
}

#[cfg(test)]
mod world_tests{
    use super::*;
    fn temp(label:&str)->std::path::PathBuf{
        let n=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let p=std::env::temp_dir().join(format!("sunward-world-{label}-{}-{n}",std::process::id()));
        fs::create_dir(&p).unwrap();p
    }
    fn csv(p:&Path,gap:bool){
        let mut s=String::from("frame,after_anchor,wall_ms,anchor_ms,frame_ms,drawn,saved,cut,probe_levels\n");
        for i in 1..=51{
            if gap&&i==26{continue;}
            s.push_str(&format!("{i},,{},,20,1500,0,,\n",(i-1)*20));
        }
        fs::write(p,s).unwrap();
    }
    #[test]fn world_report_actual_intervals(){
        let d=temp("report");let p=d.join("frames.csv");csv(&p,false);
        assert!(world_sample(&p,1,51,1).is_ok());
        let v:serde_json::Value=serde_json::from_slice(&fs::read(d.join("live-world-benchmark.json")).unwrap()).unwrap();
        assert_eq!(v["average_present_fps"],50.0);
        assert_eq!(v["one_percent_low_fps"],50.0);
        assert_eq!(v["p99_ms"],20.0);
        assert_eq!(v["engine_verified_city"],false);
        assert!(world_sample(&p,1,51,1).is_err());
        fs::remove_dir_all(d).unwrap();
    }
    #[test]fn refuses_incomplete_or_gapped_sample(){
        let d=temp("gap");let p=d.join("frames.csv");csv(&p,true);
        assert!(world_sample(&p,1,51,1).is_err());
        assert!(!d.join("live-world-benchmark.json").exists());
        csv(&p,false);assert!(world_sample(&p,1,51,2).is_err());
        fs::remove_dir_all(d).unwrap();
    }
    #[test]fn seed_copy_does_not_modify_source(){
        let d=temp("seed");let from=d.join("source");let to=d.join("copy");
        fs::create_dir(&from).unwrap();fs::write(from.join("save"),b"original").unwrap();
        let mut bytes=0;copy_world_seed(&from,&to,&mut bytes,0).unwrap();
        fs::write(to.join("save"),b"changed").unwrap();
        assert_eq!(fs::read(from.join("save")).unwrap(),b"original");
        assert_eq!(bytes,8);fs::remove_dir_all(d).unwrap();
    }
}

/// Runtime aggregate windows are not per-frame GPU latency.
pub fn pipeline_report(log:&Path,begin:u64,end:u64,output:&Path,instrumented:bool)->Result<String,String>{
    use std::io::{BufRead,BufReader,Read,Seek,SeekFrom,Write};
    let mut f=fs::File::open(log).map_err(|e|e.to_string())?;
    let len=f.metadata().map_err(|e|e.to_string())?.len();
    if begin>end||end>len{return Err("Invalid pipeline log boundaries".into());}
    let start=begin.max(end.saturating_sub(16*1024*1024));
    let partial=if start>0{
        f.seek(SeekFrom::Start(start-1)).map_err(|e|e.to_string())?;
        let mut b=[0];f.read_exact(&mut b).map_err(|e|e.to_string())?;
        b[0]!=b'\n'
    }else{false};
    f.seek(SeekFrom::Start(start)).map_err(|e|e.to_string())?;
    let mut r=BufReader::new(f.take(end-start));
    let mut lines=Vec::new();
    if partial{let mut b=Vec::new();r.read_until(b'\n',&mut b).map_err(|e|e.to_string())?;}
    loop{let mut b=Vec::new();if r.read_until(b'\n',&mut b).map_err(|e|e.to_string())?==0{break;}
        if b.ends_with(b"\n"){lines.push(crate::perf::strip_ansi(&String::from_utf8_lossy(&b)));}}
    let cpu=lines.iter().filter(|l|l.contains("thread_phase")&&l.contains("scarlett_gpu::perf_window")).count();
    let gpu=lines.iter().filter(|l|l.contains("GPU pipeline-only collection:")&&l.contains("scarlett_gpu::gpuprof")).count();
    let summary=crate::performance_profiler::analyze(lines);
    let names=["cpu_preparation","resource_copies","texture_preparation","gpu_execution_or_wait","copy_back"];
    let stages:Vec<_>=summary.stages.iter().map(|&(i,n,p50,peak)|serde_json::json!({"stage":names[i],"window_count":n,"median_ms":p50,"max_window_ms":peak})).collect();
    let report=serde_json::json!({"schema":1,"instrumented":instrumented,"source":log.display().to_string(),
        "log_start":start,"log_end":end,"truncated":start>begin,"window_alignment":"log arrival window; source events can originate earlier",
        "world_draw_threshold":crate::perf::WORLD_DRAWS,"total_windows":summary.windows,"heavy_world_windows":summary.world_windows,
        "window_median_fps":summary.fps,"window_median_frame_ms":summary.frame_ms,"stages":stages,
        "cpu_phase_records":cpu,"gpu_pipeline_collection_records":gpu,"per_frame_gpu_time_available":false,
        "warning":"Overlapping stages are not additive. GPU collection counts are not GPU frame latency."});
    let mut f=fs::OpenOptions::new().create_new(true).write(true).open(output).map_err(|e|e.to_string())?;
    f.write_all(&serde_json::to_vec_pretty(&report).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    Ok(format!("Pipeline: {} heavy windows / {} CPU phase records / {} GPU collections",summary.world_windows,cpu,gpu))
}

#[test]
fn bounded_pipeline_test(){
    let d=std::env::temp_dir().join(format!("sunward-pipeline-test-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&d).unwrap();
    let log=d.join("run.log");let out=d.join("world-pipeline.json");
    let startup="INFO scarlett_gpu::host: 30.0 fps, 33.3 ms/frame (10.0 preparing: copies 5.0 ms), 9999 draws/frame\n";
    let world="INFO scarlett_gpu::host: 4.8 fps, 208.8 ms/frame (114.9 preparing: copies 36.6 ms 92.6 MB, textures 7.8 ms 22.3 MB; 53.8 on the GPU; 80.8 copying back 27.8 MB), 4524 draws/frame\nINFO scarlett_gpu::perf_window: thread_phase\nINFO scarlett_gpu::gpuprof: GPU pipeline-only collection: \n";
    fs::write(&log,format!("{startup}{world}{startup_trim}",startup_trim=startup.trim_end())).unwrap();
    pipeline_report(&log,startup.len() as u64,fs::metadata(&log).unwrap().len(),&out,true).unwrap();
    let v:serde_json::Value=serde_json::from_slice(&fs::read(&out).unwrap()).unwrap();
    assert_eq!(v["heavy_world_windows"],1);assert_eq!(v["cpu_phase_records"],1);assert_eq!(v["gpu_pipeline_collection_records"],1);
    assert_eq!(v["per_frame_gpu_time_available"],false);
    fs::remove_dir_all(d).unwrap();
}
