//! Bounded, on-demand analysis of runtime interval logs. Window statistics are
//! deliberately not labelled as individual-frame percentiles.
use std::{io::{BufRead,BufReader,Read,Seek,SeekFrom},path::Path};
const LIMIT:u64=16*1024*1024;
const STAGES:[(&str,&str,&str);5]=[
 ("preparing:","CPU preparation","Подготовка CPU"),
 ("copies ","Resource copies","Копирование ресурсов"),
 ("textures ","Texture preparation","Подготовка текстур"),
 ("on the GPU","GPU execution / wait","GPU / ожидание"),
 ("copying back","GPU copy-back","GPU Copy-back"),
];
#[derive(Clone,Debug,Default)]
pub struct Summary{
    pub windows:usize,
    pub world_windows:usize,
    pub truncated:bool,
    pub fps:Option<f64>,
    pub frame_ms:Option<f64>,
    pub stages:Vec<(usize,usize,f64,f64)>,
}
fn before(s:&str,marker:&str)->Option<f64>{
    let at=s.find(marker)?;
    let n=s[..at].trim_end().rsplit(|c:char|!(c.is_ascii_digit()||c=='.')).next()?;
    n.parse::<f64>().ok().filter(|n|n.is_finite()&&*n>=0.)
}
fn after(s:&str,marker:&str)->Option<f64>{
    let at=s.find(marker)?;
    s[at+marker.len()..].split_whitespace().next()?.parse::<f64>().ok().filter(|n|n.is_finite()&&*n>=0.)
}
fn median(v:&mut [f64])->Option<f64>{
    v.sort_by(f64::total_cmp);
    if v.is_empty(){None}else{Some(v[v.len()/2]/2.+v[(v.len()-1)/2]/2.)}
}
pub fn analyze(lines:impl IntoIterator<Item=String>)->Summary{
    let mut s=Summary::default();
    let mut fps=Vec::new();let mut frame=Vec::new();
    let mut stages:[Vec<f64>;5]=std::array::from_fn(|_|Vec::new());
    for line in lines{
        let line=crate::perf::strip_ansi(&line);
        if !line.contains("scarlett_gpu::host"){continue;}
        let Some((f,ms,draws))=crate::perf::interval(&line) else{continue;};
        s.windows+=1;
        if !draws.is_some_and(|v|v>=crate::perf::WORLD_DRAWS){continue;}
        if !f.is_finite()||!ms.is_finite()||f<=0.||ms<=0.{continue;}
        s.world_windows+=1;fps.push(f as f64);frame.push(ms as f64);
        let part=line.split(" ms/frame (").nth(1).and_then(|v|v.split("),").next()).unwrap_or("");
        for (i,(marker,_,_)) in STAGES.iter().enumerate(){
            let value=if i==1||i==2{after(part,marker)}else{before(part,marker)};
            if let Some(v)=value{stages[i].push(v);}
        }
    }
    s.fps=median(&mut fps);s.frame_ms=median(&mut frame);
    for (i,v) in stages.iter_mut().enumerate(){
        if let Some(p50)=median(v){s.stages.push((i,v.len(),p50,*v.last().unwrap()));}
    }
    s.stages.sort_by(|a,b|b.2.total_cmp(&a.2));
    s
}
pub fn load(path:&Path)->std::io::Result<Summary>{
    let mut f=std::fs::File::open(path)?;
    let len=f.metadata()?.len();let start=len.saturating_sub(LIMIT);
    f.seek(SeekFrom::Start(start))?;
    let mut reader=BufReader::new(f.take(len-start));
    if start>0{let mut discard=Vec::new();reader.read_until(b'\n',&mut discard)?;}
    let mut lines=Vec::new();
    loop{
        let mut bytes=Vec::new();
        if reader.read_until(b'\n',&mut bytes)?==0{break;}
        if bytes.ends_with(b"\n"){lines.push(String::from_utf8_lossy(&bytes).into_owned());}
    }
    let mut s=analyze(lines);s.truncated=start>0;Ok(s)
}
#[derive(Clone,Default)]
struct State{summary:Option<Summary>,source:String,error:String}
pub fn ui(me:&crate::Launcher,ui:&mut eframe::egui::Ui){
    use eframe::egui;
    let lang=me.config.language;
    let id=ui.id().with("performance-profiler-state");
    let mut state=ui.ctx().data_mut(|d|d.get_temp::<State>(id).unwrap_or_default());
    crate::theme::vice_section(ui,"performance-profiler",lang.tr("Performance profiler","Профилировщик производительности"),"",false,false,true,|ui|{
        ui.label(lang.tr("Analyze the latest runtime log on demand. Only heavy-world windows (≥1000 draws/frame) are ranked. Overlapping stages are not additive.","Анализ последнего журнала по запросу. Ранжируются только окна тяжёлой сцены (≥1000 draw calls/кадр). Пересекающиеся стадии нельзя складывать."));
        if ui.button(lang.tr("Analyze latest log","Анализировать последний журнал")).clicked(){
            if let Some(path)=crate::perf::last_log(){
                state.source=path.display().to_string();
                match load(&path){Ok(s)=>{state.summary=Some(s);state.error.clear();},Err(e)=>{state.summary=None;state.error=e.to_string();}}
            }else{state.summary=None;state.source.clear();state.error=lang.tr("No logs available","Нет журналов").into();}
        }
        if !state.error.is_empty(){ui.colored_label(crate::theme::WARNING,&state.error);}
        if let Some(s)=&state.summary{
            ui.label(&state.source);
            ui.label(format!("{}: {} / {}",lang.tr("World windows","Окна тяжёлой сцены"),s.world_windows,s.windows));
            if s.truncated{ui.label(lang.tr("Last 16 MiB only","Только последние 16 МиБ"));}
            if let (Some(fps),Some(ms))=(s.fps,s.frame_ms){
                ui.label(format!("{}: {fps:.2} FPS · {ms:.2} ms",lang.tr("Window medians","Медианы окон")));
                let max=s.stages.first().map_or(1.,|x|x.2).max(0.001);
                for &(i,n,p50,peak) in &s.stages{
                    ui.label(format!("{}: {p50:.2} ms · {} {peak:.2} ms · n={n}",lang.tr(STAGES[i].1,STAGES[i].2),lang.tr("max window","макс. окно")));
                    ui.add(egui::ProgressBar::new((p50/max) as f32).desired_width(ui.available_width().min(420.)));
                }
            }else{ui.label(lang.tr("No heavy-world samples","Нет измерений тяжёлой сцены"));}
            ui.label(lang.tr("These are aggregate windows, not per-frame P95/P99. No new benchmark is started.","Это агрегированные окна, а не покадровые P95/P99. Новый бенчмарк не запускается."));
        }
    });
    ui.ctx().data_mut(|d|d.insert_temp(id,state));
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn world_only_and_stage_ranking(){
        let s=analyze([
            "INFO scarlett_gpu::host: 30.0 fps, 33.3 ms/frame (10.0 preparing: copies 5.0 ms), 20 draws/frame",
            "INFO scarlett_gpu::host: 4.8 fps, 208.8 ms/frame (114.9 preparing: copies 36.6 ms 92.6 MB, textures 7.8 ms 22.3 MB; 53.8 on the GPU; 80.8 copying back 27.8 MB), 4524 draws/frame",
            "INFO scarlett_gpu::host: 2.0 fps, 500.0 ms/frame (200.0 preparing: copies 100.0 ms, textures 8.0 ms; 60.0 on the GPU; 90.0 copying back 10 MB), 2000 draws/frame",
            "INFO unrelated: 999 fps, 1 ms/frame (0 preparing: copies 0 ms), 9999 draws/frame",
        ].map(str::to_owned));
        assert_eq!(s.windows,3);assert_eq!(s.world_windows,2);
        assert_eq!(s.stages.len(),5);assert_eq!(s.stages[0].0,0);
        assert!((s.stages[0].2-157.45).abs()<0.01);
        assert!((s.stages.iter().find(|x|x.0==4).unwrap().2-85.4).abs()<0.01);
        assert!(analyze(Vec::new()).fps.is_none());
    }
}
