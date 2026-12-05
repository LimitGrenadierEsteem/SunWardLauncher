//! Trusted local appearance packages. A fixed-size JSON descriptor may only
//! provide color/rounding values; it cannot refer to files, commands or URLs.
use eframe::egui::{self, Color32};
use serde::{Deserialize, Serialize};
use std::{io::Read,path::{Path,PathBuf},sync::Mutex,time::{Duration,Instant}};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeId { Midnight, Local, #[default] #[serde(other)] ViceCity }
impl ThemeId {
    pub const ALL: [Self; 3] = [Self::ViceCity, Self::Midnight,Self::Local];
    pub fn label(self) -> &'static str { match self { Self::ViceCity => "Vice City", Self::Midnight => "Midnight",Self::Local=>"Local" } }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemePalette {
    pub background: Color32, pub panel: Color32, pub field: Color32,
    pub hover:Color32, pub border: Color32, pub border_hover:Color32,
    pub accent:Color32, pub accent_end:Color32,
    pub primary_top:Color32,pub primary_mid:Color32,pub primary_bottom:Color32,
    pub primary_hover:Color32,pub plum:Color32,
    pub artwork: bool, pub radius:u8,
}
impl ThemeId {
    pub fn palette(self) -> ThemePalette {
        use super::design::*;
        let base=ThemePalette{background:BG_000,panel:BG_100,field:BG_200,hover:BG_300,border:LINE,border_hover:LINE_HOVER,
            accent:ACCENT,accent_end:ACCENT_END,primary_top:SUNSET_CREAM,primary_mid:SUNSET_PEACH,primary_bottom:SUNSET_ROSE,
            primary_hover:ACCENT_END_HOVER,plum:SUNSET_PLUM,artwork:true,radius:RADIUS_MD};
        match self {
            Self::ViceCity|Self::Local=>base,
            Self::Midnight=>ThemePalette {
                background:Color32::from_rgb(8,15,27),panel:Color32::from_rgb(13,26,43),field:Color32::from_rgb(23,40,61),
                hover:Color32::from_rgb(34,54,78),border:Color32::from_rgb(66,94,122),border_hover:Color32::from_rgb(88,126,155),
                plum:Color32::from_rgb(17,30,49),artwork:false,..base
            }
        }
    }
}
impl ThemePalette{
    pub fn small_radius(self)->u8{self.radius.saturating_sub(3)}
    pub fn large_radius(self)->u8{self.radius.saturating_add(5).min(18)}
    pub fn window_radius(self)->u8{self.radius.saturating_add(3).min(17)}
    /// Resolve legacy color aliases at the shared component boundary. Text and
    /// status colors stay fixed to preserve their accessibility semantics.
    pub fn color(self,color:Color32)->Color32{
        use super::design::*;
        if color==BG_000{self.background}
        else if color==BG_100{self.panel}
        else if color==BG_200{self.field}
        else if color==BG_300{self.hover}
        else if color==LINE{self.border}
        else if color==LINE_HOVER{self.border_hover}
        else if color==ACCENT{self.accent}
        else if color==ACCENT_END{self.accent_end}
        else if color==SUNSET_CREAM{self.primary_top}
        else if color==SUNSET_PEACH{self.primary_mid}
        else if color==SUNSET_ROSE{self.primary_bottom}
        else if color==ACCENT_END_HOVER{self.primary_hover}
        else if color==SUNSET_PLUM{self.plum}
        else if color==ACTIVE_TOP&&self!=ThemeId::ViceCity.palette(){self.hover}
        else if color==ACCENT_FILL_HOVER&&self!=ThemeId::ViceCity.palette(){crate::theme::mix(self.accent,Color32::WHITE,0.38)}
        else if color==ACCENT_FILL_PRESS&&self!=ThemeId::ViceCity.palette(){crate::theme::mix(self.accent,self.panel,0.30)}
        else{color}
    }
}
const MAX_PACKAGE:usize=16*1024;
#[derive(Clone,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct ThemePackage{
    pub schema:u32,pub background:[u8;3],pub panel:[u8;3],pub field:[u8;3],pub hover:[u8;3],
    pub border:[u8;3],pub accent:[u8;3],pub accent_end:[u8;3],
    pub primary_top:[u8;3],pub primary_bottom:[u8;3],
    pub artwork:bool,pub radius:u8,
}
fn rgb(v:[u8;3])->Color32{Color32::from_rgb(v[0],v[1],v[2])}
fn luminance(c:Color32)->f32{
    let lin=|v:u8|{let v=v as f32/255.;if v<=0.04045{v/12.92}else{((v+0.055)/1.055).powf(2.4)}};
    0.2126*lin(c.r())+0.7152*lin(c.g())+0.0722*lin(c.b())
}
fn contrast(a:Color32,b:Color32)->f32{
    let a=luminance(a);let b=luminance(b);(a.max(b)+0.05)/(a.min(b)+0.05)
}
impl ThemePackage{
    pub fn decode(bytes:&[u8])->Result<ThemePalette,&'static str>{
        if bytes.len()>MAX_PACKAGE{return Err("Theme package is too large.");}
        let p:Self=serde_json::from_slice(bytes).map_err(|_|"Invalid theme JSON.")?;
        p.validate()
    }
    pub fn validate(&self)->Result<ThemePalette,&'static str>{
        use super::design::*;
        if self.schema!=1||!(6..=14).contains(&self.radius){return Err("Unsupported theme schema or radius.");}
        let surfaces=[rgb(self.background),rgb(self.panel),rgb(self.field),rgb(self.hover)];
        let accents=[rgb(self.accent),rgb(self.accent_end)];
        let primary=[rgb(self.primary_top),rgb(self.primary_bottom)];
        // Fixed text colors remain readable; no light surfaces or invisible
        // controls. Validate gradient midpoint as well as endpoints.
        for surface in surfaces {
            if contrast(TEXT,surface)<7.||contrast(TEXT_MUTED,surface)<4.5||contrast(TEXT_FAINT,surface)<4.5{
                return Err("Theme surfaces have insufficient text contrast.");
            }
            if accents.iter().any(|a|contrast(*a,surface)<3.){return Err("Theme accents have insufficient contrast.");}
        }
        let mid=crate::theme::mix(primary[0],primary[1],0.5);
        if [primary[0],mid,primary[1]].iter().any(|c|contrast(*c,PRIMARY_INK)<4.5){
            return Err("Primary controls have insufficient text contrast.");
        }
        Ok(ThemePalette{
            background:surfaces[0],panel:surfaces[1],field:surfaces[2],hover:surfaces[3],
            border:rgb(self.border),border_hover:crate::theme::mix(rgb(self.border),accents[0],0.35),
            accent:accents[0],accent_end:accents[1],primary_top:primary[0],primary_mid:mid,primary_bottom:primary[1],
            primary_hover:crate::theme::mix(primary[1],Color32::WHITE,0.35),plum:surfaces[1],artwork:self.artwork,radius:self.radius,
        })
    }
}
pub fn package_path()->std::path::PathBuf{crate::runtime::data_dir().join("themes").join("local.json")}
const WATCH_INTERVAL:Duration=Duration::from_secs(1);
type PackageInput=Result<Vec<u8>,&'static str>;
fn read_input(path:&Path)->PackageInput{
    let file=std::fs::File::open(path).map_err(|_|"Local theme package is unavailable.")?;
    let mut bytes=Vec::new();
    file.take(MAX_PACKAGE as u64+1).read_to_end(&mut bytes).map_err(|_|"Unable to read local theme package.")?;
    if bytes.len()>MAX_PACKAGE{return Err("Theme package is too large.");}
    Ok(bytes)
}
#[derive(Default)]
struct WatchState{next:Option<Instant>,last:Option<PackageInput>}
impl WatchState{
    fn check(&mut self,path:&Path,now:Instant,force:bool)->Option<Result<ThemePalette,&'static str>>{
        if !force&&self.next.is_some_and(|next|now<next){return None;}
        self.next=Some(now+WATCH_INTERVAL);
        let input=read_input(path);
        if !force&&self.last.as_ref()==Some(&input){return None;}
        let result=match &input{Ok(bytes)=>ThemePackage::decode(bytes),Err(e)=>Err(*e)};
        self.last=Some(input);
        Some(result)
    }
}
const KEY:&str="sunward-local-theme";
#[derive(Clone,Copy,PartialEq,Eq)]
struct Applied {id:ThemeId,palette:ThemePalette,error:Option<&'static str>}
fn applied(ctx:&egui::Context)->Applied{
    ctx.data(|d|d.get_temp::<Applied>(egui::Id::new(KEY))).unwrap_or(Applied{id:ThemeId::ViceCity,palette:ThemeId::ViceCity.palette(),error:None})
}
pub fn current(ctx:&egui::Context)->ThemeId{applied(ctx).id}
pub fn palette(ctx:&egui::Context)->ThemePalette{applied(ctx).palette}
pub fn package_error(ctx:&egui::Context)->Option<&'static str>{applied(ctx).error}
pub fn visuals(theme:ThemeId)->egui::Visuals{visuals_from(theme.palette())}
pub fn visuals_for(ctx:&egui::Context)->egui::Visuals{visuals_from(palette(ctx))}
fn visuals_from(p:ThemePalette)->egui::Visuals{
    let mut v=crate::theme::vice_visuals();
    if p==ThemeId::ViceCity.palette(){return v;}
    v.panel_fill=p.background;v.window_fill=p.panel;
    v.extreme_bg_color=p.field;v.faint_bg_color=p.panel;
    v.window_stroke.color=p.border;v.hyperlink_color=p.accent;
    v.selection.bg_fill=p.hover;v.selection.stroke.color=p.accent;v.text_cursor.stroke.color=p.accent;
    for w in [&mut v.widgets.noninteractive,&mut v.widgets.inactive,&mut v.widgets.hovered,&mut v.widgets.active,&mut v.widgets.open]{
        w.bg_fill=p.color(w.bg_fill);w.weak_bg_fill=p.color(w.weak_bg_fill);w.bg_stroke.color=p.color(w.bg_stroke.color);
        w.corner_radius=p.radius.into();
    }
    v.menu_corner_radius=p.radius.into();v.window_corner_radius=p.window_radius().into();
    v
}
pub trait ThemeProvider:Send+Sync{
    fn apply(&self,ctx:&egui::Context,theme:ThemeId);
    fn tick(&self,_:&egui::Context,_:ThemeId)->bool{false}
}
pub struct NativeThemeProvider{path:PathBuf,watch:Mutex<WatchState>}
impl Default for NativeThemeProvider{
    fn default()->Self{Self::new(package_path())}
}
impl NativeThemeProvider{
    pub fn new(path:PathBuf)->Self{Self{path,watch:Mutex::new(WatchState::default())}}
    fn set(ctx:&egui::Context,next:Applied)->bool{
        let old=applied(ctx);
        let changed=ctx.data_mut(|d|{
            let key=egui::Id::new(KEY);let previous=d.get_temp::<Applied>(key);
            d.insert_temp(key,next);previous!=Some(next)
        });
        if changed{
            if old.palette!=next.palette||old.id!=next.id{
                ctx.all_styles_mut(|s|s.visuals=visuals_from(next.palette));
            }
            ctx.request_repaint();
        }
        changed
    }
    fn local_result(ctx:&egui::Context,result:Result<ThemePalette,&'static str>)->bool{
        let old=applied(ctx);
        let (palette,error)=match result{
            Ok(p)=>(p,None),
            Err(e)=>(if old.id==ThemeId::Local{old.palette}else{ThemeId::ViceCity.palette()},Some(e)),
        };
        Self::set(ctx,Applied{id:ThemeId::Local,palette,error})
    }
    fn poll_at(&self,ctx:&egui::Context,now:Instant)->bool{
        let result=self.watch.lock().unwrap_or_else(|e|e.into_inner()).check(&self.path,now,false);
        result.is_some_and(|r|Self::local_result(ctx,r))
    }
}
impl ThemeProvider for NativeThemeProvider{
    fn apply(&self,ctx:&egui::Context,theme:ThemeId){
        if theme==ThemeId::Local{
            let result=self.watch.lock().unwrap_or_else(|e|e.into_inner()).check(&self.path,Instant::now(),true).unwrap();
            Self::local_result(ctx,result);
        }else{
            *self.watch.lock().unwrap_or_else(|e|e.into_inner())=WatchState::default();
            Self::set(ctx,Applied{id:theme,palette:theme.palette(),error:None});
        }
    }
    fn tick(&self,ctx:&egui::Context,theme:ThemeId)->bool{
        if theme!=ThemeId::Local{return false;}
        let changed=self.poll_at(ctx,Instant::now());
        ctx.request_repaint_after(WATCH_INTERVAL);
        changed
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_package_is_bounded_and_data_only(){
        let bytes=include_bytes!("../../docs/theme-packages/local.example.json");
        let p=ThemePackage::decode(bytes).unwrap();
        assert_eq!(p.radius,12);
        assert!(!p.artwork);
        assert_eq!(p.color(super::super::design::ACCENT),p.accent);
        assert!(ThemePackage::decode(&vec![0;MAX_PACKAGE+1]).is_err());
        let mut v:serde_json::Value=serde_json::from_slice(bytes).unwrap();
        v["command"]=serde_json::json!("launch");
        assert!(ThemePackage::decode(&serde_json::to_vec(&v).unwrap()).is_err());
        v.as_object_mut().unwrap().remove("command");
        v["panel"]=serde_json::json!([255,255,255]);
        assert!(ThemePackage::decode(&serde_json::to_vec(&v).unwrap()).is_err());
    }
    #[test]
    fn hot_reload_retains_last_valid_theme_and_recovers_without_restart(){
        let path=std::env::temp_dir().join(format!("sunward-theme-watch-{}-{}.json",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let bytes=include_bytes!("../../docs/theme-packages/local.example.json");
        std::fs::write(&path,bytes).unwrap();
        let p=NativeThemeProvider::new(path.clone());let ctx=egui::Context::default();
        p.apply(&ctx,ThemeId::Local);let initial=palette(&ctx);
        assert!(package_error(&ctx).is_none());
        let now=Instant::now()+WATCH_INTERVAL*2;
        std::fs::write(&path,b"{").unwrap();
        assert!(!p.poll_at(&ctx,Instant::now()));
        assert!(p.poll_at(&ctx,now));
        assert_eq!(palette(&ctx),initial);assert!(package_error(&ctx).is_some());
        assert!(!p.poll_at(&ctx,now+WATCH_INTERVAL));
        let mut json:serde_json::Value=serde_json::from_slice(bytes).unwrap();
        json["radius"]=serde_json::json!(10);
        std::fs::write(&path,serde_json::to_vec(&json).unwrap()).unwrap();
        assert!(p.poll_at(&ctx,now+WATCH_INTERVAL*2));
        assert_eq!(palette(&ctx).radius,10);
        assert!(package_error(&ctx).is_none());
        assert!(!p.poll_at(&ctx,now+WATCH_INTERVAL*3));
        p.apply(&ctx,ThemeId::ViceCity);
        assert_eq!(palette(&ctx),ThemeId::ViceCity.palette());
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn theme_switch_is_live_and_preserves_motion_and_default_appearance() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        NativeThemeProvider::default().apply(&ctx, ThemeId::Midnight);
        assert_eq!(current(&ctx), ThemeId::Midnight);
        assert!(!palette(&ctx).artwork);
        assert_eq!(ctx.style().visuals.window_fill, ThemeId::Midnight.palette().panel);
        crate::motion::set_reduced(&ctx, true);
        NativeThemeProvider::default().apply(&ctx, ThemeId::ViceCity);
        assert!(palette(&ctx).artwork);
        assert_eq!(ctx.style().animation_time, 0.);
        assert_eq!(ctx.style().visuals.window_fill, super::super::design::BG_100);
        assert_eq!(serde_json::from_str::<ThemeId>("\"unknown\"").unwrap(), ThemeId::ViceCity);
    }
}
