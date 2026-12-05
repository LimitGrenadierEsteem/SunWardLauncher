//! Validated local presentation trees. The schema contains no scripts,
//! paths, URLs, native commands or arbitrary callbacks. Critical screens
//! use one trusted native slot until their content is migrated.
use crate::{Page,providers::view_model::SessionRowKind};
use serde::{Deserialize,Serialize};
use std::{collections::{BTreeMap,BTreeSet},io::Read,path::{Path,PathBuf},sync::{Arc,Mutex},time::{Duration,Instant}};

const MAX_BYTES:usize=64*1024;
const MAX_NODES:usize=128;
const MAX_DEPTH:usize=8;
const BUILTIN:&str=include_str!("../../resources/presentation.json");

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Target {Home,Setup,Welcome,Settings,Session,Files,Saves,Logs,News,Links,About,GameSettings,DisplaySettings,OptionsSettings,RuntimeSettings,FeatureSettings}
impl Target{
    pub const ALL:[Self;16]=[Self::Home,Self::Setup,Self::Welcome,Self::Settings,Self::Session,Self::Files,Self::Saves,Self::Logs,Self::News,Self::Links,Self::About,Self::GameSettings,Self::DisplaySettings,Self::OptionsSettings,Self::RuntimeSettings,Self::FeatureSettings];
    pub fn from_page(page:Page)->Self{
        match page {Page::Play=>Self::Home,Page::Setup=>Self::Setup,Page::Welcome=>Self::Welcome,
            Page::Settings=>Self::Settings,Page::Session=>Self::Session,Page::Verify=>Self::Files,
            Page::Saves=>Self::Saves,Page::Logs=>Self::Logs,Page::News=>Self::News,Page::Links=>Self::Links}
    }
    pub fn settings(tab:usize)->Self{
        match tab{0=>Self::GameSettings,1=>Self::DisplaySettings,2=>Self::OptionsSettings,4=>Self::RuntimeSettings,5=>Self::FeatureSettings,_=>Self::About}
    }
    pub fn declarative(self)->bool{self!=Self::Settings}
    pub fn block_target(self)->bool{!self.required_blocks().is_empty()}
    pub fn required_blocks(self)->&'static [BlockId]{
        use BlockId::*;
        match self{
            Self::Home=>&[HomeReadiness,HomeSelectors,HomePrimary,HomeProgress,HomeSecondary,HomeStatus],
            Self::Setup=>&[SetupBanner,SetupCards,SetupPreparation],
            Self::Welcome=>&[WelcomeHeader,WelcomeStepper,WelcomeBody],
            Self::Files=>&[FilesToolbar,FilesReport],
            Self::Saves=>&[SavesToolbar,SavesReport],
            Self::Logs=>&[LogsToolbar,LogsText,LogsCrashes],
            Self::GameSettings=>&[GameFolder,GameEngine,GameSaves],
            Self::OptionsSettings=>&[OptionLanguage,OptionAccessibility,OptionTheme,OptionPlay,OptionCache,OptionIntegrations,PackageManager],
            _=>&[],
        }
    }
}
/// A component region is a trusted renderer, not a serializable command.
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum BlockId{
    HomeReadiness,HomeSelectors,HomePrimary,HomeProgress,HomeSecondary,HomeStatus,
    SetupBanner,SetupCards,SetupPreparation,WelcomeHeader,WelcomeStepper,WelcomeBody,
    FilesToolbar,FilesReport,SavesToolbar,SavesReport,LogsToolbar,LogsText,LogsCrashes,
    GameFolder,GameEngine,GameSaves,OptionLanguage,OptionAccessibility,OptionTheme,OptionPlay,OptionCache,OptionIntegrations,PackageManager,
}
impl BlockId{
    pub fn home_height(self)->Option<f32>{
        use BlockId::*;
        Some(match self{HomeReadiness=>165.,HomeSelectors=>61.,HomePrimary=>68.,HomeProgress=>4.,HomeSecondary=>50.,HomeStatus=>52.,_=>return None})
    }
    fn fills(self)->bool{matches!(self,Self::WelcomeBody|Self::FilesReport|Self::SavesReport|Self::LogsText|Self::LogsCrashes)}
    fn min_width(self)->f32{
        match self{Self::LogsText=>260.,Self::LogsCrashes=>220.,Self::HomeReadiness|Self::HomeSelectors|Self::HomePrimary|Self::HomeProgress|Self::HomeSecondary|Self::HomeStatus=>460.,_=>520.}
    }
    fn min_height(self)->f32{
        match self{
            Self::SetupBanner=>48.,Self::SetupCards=>104.,Self::SetupPreparation=>244.,
            Self::WelcomeHeader=>140.,Self::WelcomeStepper=>82.,Self::WelcomeBody=>220.,
            Self::FilesToolbar=>52.,Self::SavesToolbar=>76.,Self::LogsToolbar=>80.,
            Self::FilesReport|Self::SavesReport|Self::LogsText|Self::LogsCrashes=>200.,
            _=>0.,
        }
    }
}
#[derive(Clone,Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement{pub block:BlockId,pub y:f32}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum DisplayField{Mode,Resolution,FrameLimit,Vsync,Monitor}
impl DisplayField{pub const ALL:[Self;5]=[Self::Mode,Self::Resolution,Self::FrameLimit,Self::Vsync,Self::Monitor];pub fn index(self)->usize{self as usize}}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum RuntimeSection{Selection,Profiles,Performance,Advanced}
impl RuntimeSection{pub const ALL:[Self;4]=[Self::Selection,Self::Profiles,Self::Performance,Self::Advanced];}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum FeatureSection{Game,Upscaling,Launcher}
impl FeatureSection{
    pub const ALL:[Self;3]=[Self::Game,Self::Upscaling,Self::Launcher];
    pub fn group(self)->super::ui_schema::FeatureGroup{
        use super::ui_schema::FeatureGroup as G;match self{Self::Game=>G::Game,Self::Upscaling=>G::Upscaling,Self::Launcher=>G::Launcher}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum TextSource {NewsCount,Project,RuntimeNote,Privacy,Licensing,LicenseNotice,WebStatus}
impl TextSource{
    fn allowed(self,target:Target)->bool{
        match self{
            Self::NewsCount=>target==Target::News,Self::Project=>target==Target::Links,
            _=>target==Target::About,
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum ActionId {RelocateRuntime,CopyVersion,OpenRepository,CopyFontLicense}
#[derive(Clone,Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node{pub id:String,pub element:Element}
#[derive(Clone,Debug,Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum Element{
    Native{slot:Target},
    Deck{placements:Vec<Placement>},
    Block{block:BlockId},
    DisplayGrid{rows:Vec<DisplayField>},
    RuntimeSections{sections:Vec<RuntimeSection>},
    FeatureSections{sections:Vec<FeatureSection>},
    Column{gap:f32,children:Vec<Node>},
    Split{ratio:f32,gap:f32,left:Box<Node>,right:Box<Node>},
    Caption{source:TextSource},
    Text{source:TextSource,max_width:f32},
    Spacer{height:f32},
    Rule{},
    Brand{},
    Actions{items:Vec<ActionId>},
    Links{},
    NewsHero{},
    NewsArchive{},
    SessionRow{source:SessionRowKind},
    SessionPreset{},
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Package{schema:u32,#[serde(deserialize_with="unique_screens")] screens:BTreeMap<Target,Node>}
fn unique_screens<'de,D:serde::Deserializer<'de>>(d:D)->Result<BTreeMap<Target,Node>,D::Error>{
    struct Visitor;
    impl<'de> serde::de::Visitor<'de> for Visitor{
        type Value=BTreeMap<Target,Node>;
        fn expecting(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str("a map of unique screen targets")}
        fn visit_map<M:serde::de::MapAccess<'de>>(self,mut map:M)->Result<Self::Value,M::Error>{
            let mut out=BTreeMap::new();
            while let Some((target,node))=map.next_entry::<Target,Node>()?{
                if out.insert(target,node).is_some(){return Err(serde::de::Error::custom("Duplicate screen target."));}
                if out.len()>Target::ALL.len(){return Err(serde::de::Error::custom("Too many screens."));}
            }
            Ok(out)
        }
    }
    d.deserialize_map(Visitor)
}
#[derive(Default)]
struct Validation{
    ids:BTreeSet<String>,actions:BTreeSet<ActionId>,count:usize,links:usize,hero:usize,archive:usize,brand:usize,
    session_rows:BTreeSet<SessionRowKind>,session_preset:usize,blocks:BTreeSet<BlockId>,
}
fn bounded(value:f32,min:f32,max:f32)->bool{value.is_finite()&&(min..=max).contains(&value)}
fn permutation<T:Ord+Copy>(items:&[T],required:&[T])->bool{
    items.len()==required.len()&&items.iter().copied().collect::<BTreeSet<_>>()==required.iter().copied().collect()
}
fn walk(node:&Node,target:Target,depth:usize,v:&mut Validation)->Result<(),String>{
    v.count+=1;
    if depth>MAX_DEPTH||v.count>MAX_NODES{return Err("Presentation tree exceeds depth or node limit.".into());}
    if node.id.is_empty()||node.id.len()>64||!node.id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-'||c==b'_')||!v.ids.insert(node.id.clone()){
        return Err("Invalid or duplicate component ID.".into());
    }
    use Element::*;
    match &node.element{
        Native{slot}=>if depth!=0||target.declarative()||*slot!=target{return Err("Invalid native slot.".into());},
        Deck{placements}=>{
            if target!=Target::Home||depth!=0||placements.len()!=target.required_blocks().len(){return Err("Invalid home deck.".into());}
            let mut intervals=Vec::new();
            for p in placements{
                let Some(h)=p.block.home_height()else{return Err("Invalid home component.".into());};
                if !v.blocks.insert(p.block)||!bounded(p.y,0.,446.-h){return Err("Duplicate or out-of-range deck component.".into());}
                intervals.push((p.y,p.y+h));
            }
            intervals.sort_by(|a,b|a.0.total_cmp(&b.0));
            if intervals.windows(2).any(|p|p[0].1>p[1].0){return Err("Home components overlap.".into());}
        }
        Block{block}=>{
            if target==Target::Home||!target.required_blocks().contains(block)||!v.blocks.insert(*block){return Err("Invalid or duplicate component region.".into());}
        }
        DisplayGrid{rows}=>if target!=Target::DisplaySettings||depth!=0||!permutation(rows,&DisplayField::ALL){return Err("Invalid display editor rows.".into());},
        RuntimeSections{sections}=>if target!=Target::RuntimeSettings||depth!=0||!permutation(sections,&RuntimeSection::ALL){return Err("Invalid runtime editor groups.".into());},
        FeatureSections{sections}=>if target!=Target::FeatureSettings||depth!=0||!permutation(sections,&FeatureSection::ALL){return Err("Invalid feature editor groups.".into());},
        Column{gap,children}=>{
            if !bounded(*gap,0.,32.)||children.is_empty()||children.len()>16{return Err("Invalid column.".into());}
            // A fill component must be the last child, otherwise later
            // controls could be drawn beyond an independently clipped pane.
            for (i,c) in children.iter().enumerate(){
                if fills(c)&&i+1!=children.len(){return Err("Fill component must be last in its column.".into());}
                walk(c,target,depth+1,v)?;
            }
        }
        Split{ratio,gap,left,right}=>{
            if !bounded(*ratio,0.25,0.75)||!bounded(*gap,0.,24.){return Err("Invalid split geometry.".into());}
            walk(left,target,depth+1,v)?;walk(right,target,depth+1,v)?;
        }
        Caption{source}=>if !source.allowed(target){return Err("Unknown binding for this screen.".into());},
        Text{source,max_width}=>if !source.allowed(target)||!bounded(*max_width,120.,1080.){return Err("Invalid text binding or width.".into());},
        Spacer{height}=>if !bounded(*height,0.,64.){return Err("Invalid spacer height.".into());},
        Rule{}=>{},
        Brand{}=>{if target!=Target::About||v.brand!=0{return Err("Invalid brand component.".into());}v.brand+=1;}
        Actions{items}=>{
            if target!=Target::About||items.is_empty()||items.len()>2{return Err("Invalid action group.".into());}
            for a in items{if !v.actions.insert(*a){return Err("Duplicate action.".into());}}
        }
        Links{}=>{if target!=Target::Links||v.links!=0{return Err("Invalid links collection.".into());}v.links+=1;}
        NewsHero{}=>{if target!=Target::News||v.hero!=0{return Err("Invalid featured-news component.".into());}v.hero+=1;}
        NewsArchive{}=>{if target!=Target::News||v.archive!=0{return Err("Invalid news archive.".into());}v.archive+=1;}
        SessionRow{source}=>{if target!=Target::Session||!v.session_rows.insert(*source){return Err("Invalid or duplicate session row.".into());}}
        SessionPreset{}=>{if target!=Target::Session||v.session_preset!=0{return Err("Invalid session preset.".into());}v.session_preset+=1;}
    }
    Ok(())
}
fn fills(node:&Node)->bool{
    match &node.element{
        Element::NewsHero{}|Element::NewsArchive{}=>true,
        Element::Block{block}=>block.fills(),
        Element::Column{children,..}=>children.iter().any(fills),
        Element::Split{left,right,..}=>fills(left)||fills(right),
        _=>false,
    }
}
fn min_width(node:&Node)->f32{
    use Element::*;
    match &node.element{
        Column{children,..}=>children.iter().map(min_width).fold(0.,f32::max),
        Split{ratio,gap,left,right}=>*gap+(min_width(left)/ratio).max(min_width(right)/(1.-ratio)),
        Links{}=>350.,NewsHero{}|NewsArchive{}=>240.,Brand{}=>200.,
        SessionRow{..}|SessionPreset{}=>500.,Actions{..}=>180.,Text{..}|Caption{..}=>120.,Block{block}=>block.min_width(),_=>0.,
    }
}
fn news_min_height(node:&Node)->f32{
    use Element::*;
    match &node.element{
        Column{gap,children}=>children.iter().map(news_min_height).sum::<f32>()+gap*children.len().saturating_sub(1) as f32,
        Split{left,right,..}=>news_min_height(left).max(news_min_height(right)),
        NewsHero{}|NewsArchive{}=>240.,Caption{..}=>20.,Spacer{height}=>*height,Rule{}=>1.,Block{block}=>block.min_height(),_=>20.,
    }
}
fn validate(target:Target,root:&Node)->Result<(),String>{
    let mut v=Validation::default();walk(root,target,0,&mut v)?;
    if min_width(root)>620.||target==Target::News&&news_min_height(root)>420.
        ||matches!(target,Target::Files|Target::Saves|Target::Logs)&&news_min_height(root)>420.
        ||matches!(target,Target::Welcome|Target::Setup)&&news_min_height(root)>518.{
        return Err("Presentation does not fit the minimum viewport.".into());
    }
    if target.block_target()&&(v.blocks.len()!=target.required_blocks().len()||target.required_blocks().iter().any(|b|!v.blocks.contains(b))){
        return Err("A required component region is missing.".into());
    }
    match target{
        Target::Home if !matches!(root.element,Element::Deck{..})=>return Err("Home requires a bounded deck.".into()),
        Target::DisplaySettings if !matches!(root.element,Element::DisplayGrid{..})=>return Err("Display requires an editor grid.".into()),
        Target::RuntimeSettings if !matches!(root.element,Element::RuntimeSections{..})=>return Err("Runtime requires editor sections.".into()),
        Target::FeatureSettings if !matches!(root.element,Element::FeatureSections{..})=>return Err("Features requires editor sections.".into()),
        _=>{}
    }
    // Keep launch/verification/runtime guards and critical native controls
    // intact. Only migrated content targets are externally configurable.
    if !target.declarative()&&!matches!(root.element,Element::Native{slot} if slot==target){
        return Err("Critical screen must retain its native slot.".into());
    }
    match target{
        Target::Links if v.links!=1=>Err("Links collection is required.".into()),
        Target::News if v.hero!=1||v.archive!=1=>Err("Both news collections are required.".into()),
        Target::About if v.brand!=1||v.actions.len()!=4=>Err("About must preserve brand and local actions.".into()),
        Target::Session if v.session_rows.len()!=SessionRowKind::ALL.len()||v.session_preset!=1=>Err("Session must preserve all status rows and the preset control.".into()),
        _=>Ok(()),
    }
}
fn parse(bytes:&[u8],local:bool)->Result<Package,String>{
    if bytes.len()>MAX_BYTES{return Err("Presentation package exceeds 64 KiB.".into());}
    let p:Package=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    if p.schema!=1||p.screens.is_empty()||p.screens.len()>Target::ALL.len(){return Err("Unsupported presentation package.".into());}
    for (&target,root) in &p.screens{
        if local&&!target.declarative(){return Err("Local packages may only replace migrated screens.".into());}
        validate(target,root)?;
    }
    if !local&&Target::ALL.iter().any(|t|!p.screens.contains_key(t)){return Err("Bundled presentation is incomplete.".into());}
    Ok(p)
}
const RELOAD_INTERVAL:Duration=Duration::from_secs(1);
const MAX_PACKAGES:usize=32;
const EXAMPLE:&[u8]=include_bytes!("../../docs/presentation-packages/screens.example.json");
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum PackageSource{Bundled{},Local{},Named{id:String}}
impl PackageSource{
    pub fn label(&self)->&str{match self{Self::Bundled{}=>"Bundled",Self::Local{}=>"Local (screens.json)",Self::Named{id}=>id}}
    fn valid(&self)->bool{match self{Self::Named{id}=>valid_package_id(id),_=>true}}
}
fn valid_package_id(id:&str)->bool{
    !id.is_empty()&&id.len()<=48&&id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'||c==b'-')
        &&!matches!(id.to_ascii_lowercase().as_str(),"con"|"prn"|"aux"|"nul"|"com1"|"com2"|"com3"|"com4"|"com5"|"com6"|"com7"|"com8"|"com9"|"lpt1"|"lpt2"|"lpt3"|"lpt4"|"lpt5"|"lpt6"|"lpt7"|"lpt8"|"lpt9")
}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection{schema:u32,source:PackageSource}
#[derive(Clone,Debug)]
pub struct PackageStatus{
    pub source:PackageSource,pub revision:u64,pub overrides:usize,pub error:Option<String>,
    pub packages:Vec<String>,pub writable:bool,
}
fn read_bounded(path:&Path,limit:usize)->Result<Vec<u8>,String>{
    let metadata=std::fs::symlink_metadata(path).map_err(|e|if e.kind()==std::io::ErrorKind::NotFound{"Package file is unavailable.".to_owned()}else{"Cannot access package file.".to_owned()})?;
    if !metadata.file_type().is_file(){return Err("Package must be a regular local file.".into());}
    #[cfg(windows)]{
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes()&0x400!=0{return Err("Package reparse points are not supported.".into());}
    }
    if metadata.len()>limit as u64{return Err("Package exceeds its size limit.".into());}
    let file=std::fs::File::open(path).map_err(|_|"Cannot open package file.".to_owned())?;
    let mut bytes=Vec::new();file.take(limit as u64+1).read_to_end(&mut bytes).map_err(|_|"Cannot read package file.".to_owned())?;
    if bytes.len()>limit{return Err("Package exceeds its size limit.".into());}
    Ok(bytes)
}
type Trees=BTreeMap<Target,Arc<Node>>;
fn shared_trees(package:Package)->Trees{package.screens.into_iter().map(|(k,v)|(k,Arc::new(v))).collect()}
struct PackageState{
    trees:Trees,status:PackageStatus,next:Option<Instant>,last:Option<Result<Vec<u8>,String>>,
}
pub trait PresentationProvider:Send+Sync{
    fn tree(&self,target:Target)->Arc<Node>;
    fn status(&self)->PackageStatus;
    fn refresh(&self,force:bool)->bool;
    fn select(&self,source:PackageSource)->Result<(),String>;
    fn open_folder(&self)->Result<PathBuf,String>;
    fn create_example(&self)->Result<(),String>;
}
pub struct LocalPresentation{
    builtin:Trees,local:Option<PathBuf>,read_only:bool,state:Mutex<PackageState>,
}
impl LocalPresentation{
    #[cfg(test)]
    pub fn new(path:Option<&Path>)->Self{Self::managed(path,true)}
    pub fn managed(path:Option<&Path>,read_only:bool)->Self{
        let builtin=shared_trees(parse(BUILTIN.as_bytes(),false).expect("validated bundled presentation"));
        let local=path.map(Path::to_path_buf);
        let source=if local.is_some(){PackageSource::Local{}}else{PackageSource::Bundled{}};
        let provider=Self{state:Mutex::new(PackageState{
            trees:builtin.clone(),status:PackageStatus{source,revision:0,overrides:0,error:None,packages:Vec::new(),writable:local.is_some()&&!read_only},
            next:None,last:None,
        }),builtin,local,read_only};
        if let Some(path)=provider.selection_path(){
            if path.exists(){
                let selection=read_bounded(&path,1024).and_then(|b|serde_json::from_slice::<Selection>(&b).map_err(|_|"Invalid package selection.".to_owned()))
                    .and_then(|s|if s.schema==1&&s.source.valid(){Ok(s.source)}else{Err("Unsupported package selection.".into())});
                let mut state=provider.state.lock().unwrap_or_else(|e|e.into_inner());
                match selection{Ok(source)=>state.status.source=source,Err(e)=>state.status.error=Some(e)}
            }
        }
        provider.refresh(true);
        provider
    }
    fn root(&self)->Option<&Path>{self.local.as_deref().and_then(Path::parent)}
    fn selection_path(&self)->Option<PathBuf>{self.root().map(|p|p.join("active.json"))}
    fn packages_path(&self)->Option<PathBuf>{self.root().map(|p|p.join("packages"))}
    fn source_path(&self,source:&PackageSource)->Option<PathBuf>{
        match source{
            PackageSource::Bundled{}=>None,PackageSource::Local{}=>self.local.clone(),
            PackageSource::Named{id} if valid_package_id(id)=>self.packages_path().map(|p|p.join(format!("{id}.json"))),
            _=>None,
        }
    }
    fn scan(&self)->Vec<String>{
        let Some(dir)=self.packages_path()else{return Vec::new()};
        let Ok(entries)=std::fs::read_dir(dir)else{return Vec::new()};
        let mut names=BTreeMap::new();
        // Bound directory enumeration even if the user has many files.
        for entry in entries.take(256).flatten(){
            if !entry.file_type().is_ok_and(|t|t.is_file()){continue;}
            let path=entry.path();
            if path.extension().and_then(|e|e.to_str()).is_none_or(|e|!e.eq_ignore_ascii_case("json")){continue;}
            let Some(id)=path.file_stem().and_then(|s|s.to_str())else{continue};
            if valid_package_id(id){names.entry(id.to_ascii_lowercase()).or_insert_with(||id.to_owned());}
        }
        names.into_values().take(MAX_PACKAGES).collect()
    }
    fn candidate(&self,source:&PackageSource)->Result<(Trees,usize,Option<Vec<u8>>),String>{
        if !source.valid(){return Err("Invalid package identity.".into());}
        let mut trees=self.builtin.clone();
        if matches!(source,PackageSource::Bundled{}){return Ok((trees,0,None));}
        let path=self.source_path(source).ok_or("Package location is unavailable.")?;
        let bytes=read_bounded(&path,MAX_BYTES)?;
        let p=parse(&bytes,true)?;
        let count=p.screens.len();trees.extend(shared_trees(p));
        Ok((trees,count,Some(bytes)))
    }
    fn reload_at(&self,now:Instant,force:bool)->bool{
        let mut state=self.state.lock().unwrap_or_else(|e|e.into_inner());
        if !force&&state.next.is_some_and(|t|now<t){return false;}
        state.next=Some(now+RELOAD_INTERVAL);
        let mut changed=false;
        if force{
            let packages=self.scan();
            changed=packages!=state.status.packages;
            state.status.packages=packages;
        }
        let Some(path)=self.source_path(&state.status.source)else{
            if changed{state.status.revision=state.status.revision.saturating_add(1);}
            return changed;
        };
        let input=read_bounded(&path,MAX_BYTES);
        if !force&&state.last.as_ref()==Some(&input){return changed;}
        if state.last.as_ref()!=Some(&input){
            let parsed=match &input{Ok(bytes)=>parse(bytes,true),Err(e)=>Err(e.clone())};
            match parsed{
                Ok(package)=>{
                    state.status.overrides=package.screens.len();
                    let mut trees=self.builtin.clone();
                    trees.extend(shared_trees(package));
                    state.trees=trees;state.status.error=None;changed=true;
                }
                Err(error)=>{
                    // A missing file on first start simply leaves bundled
                    // screens active; a live failure never replaces a good tree.
                    let error=if state.status.overrides==0&&error=="Package file is unavailable."&&matches!(state.status.source,PackageSource::Local{}){
                        None
                    }else{Some(error)};
                    changed|=state.status.error!=error;state.status.error=error;
                }
            }
            state.last=Some(input);
        }
        if changed{state.status.revision=state.status.revision.saturating_add(1);}
        changed
    }
}
impl PresentationProvider for LocalPresentation{
    fn tree(&self,target:Target)->Arc<Node>{self.state.lock().unwrap_or_else(|e|e.into_inner()).trees.get(&target).expect("registered target").clone()}
    fn status(&self)->PackageStatus{self.state.lock().unwrap_or_else(|e|e.into_inner()).status.clone()}
    fn refresh(&self,force:bool)->bool{self.reload_at(Instant::now(),force)}
    fn select(&self,source:PackageSource)->Result<(),String>{
        if self.read_only{return Err("Presentation package selection is read-only.".into());}
        let path=self.selection_path().ok_or("No local presentation directory.")?;
        let mut state=self.state.lock().unwrap_or_else(|e|e.into_inner());
        let (trees,count,input)=self.candidate(&source)?;
        let bytes=serde_json::to_vec_pretty(&Selection{schema:1,source:source.clone()}).map_err(|e|e.to_string())?;
        std::fs::create_dir_all(path.parent().ok_or("No package parent directory.")?).map_err(|e|e.to_string())?;
        crate::config_store::save_snapshot(&path,&bytes,||Ok(())).map_err(|e|e.to_string())?;
        state.trees=trees;state.last=input.map(Ok);
        state.status.source=source;state.status.overrides=count;state.status.error=None;
        state.status.revision=state.status.revision.saturating_add(1);
        state.next=Some(Instant::now()+RELOAD_INTERVAL);
        Ok(())
    }
    fn open_folder(&self)->Result<PathBuf,String>{
        if self.read_only{return Err("Presentation packages are read-only.".into());}
        let path=self.packages_path().ok_or("No package directory.")?;
        std::fs::create_dir_all(&path).map_err(|e|e.to_string())?;Ok(path)
    }
    fn create_example(&self)->Result<(),String>{
        use std::io::Write;
        parse(EXAMPLE,true)?;
        let path=self.open_folder()?.join("example.json");
        // Never overwrite a user package; publish only a complete validated
        // sample, and remove an incomplete new file if writing fails.
        let mut file=std::fs::OpenOptions::new().create_new(true).write(true).open(&path).map_err(|_|"example.json already exists or could not be created.".to_owned())?;
        let result=file.write_all(EXAMPLE).and_then(|_|file.sync_all());drop(file);
        if let Err(e)=result{let _=std::fs::remove_file(path);return Err(e.to_string());}
        self.refresh(true);Ok(())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn deck_and_editor_groups_preserve_required_non_overlapping_controls(){
        let mut p:serde_json::Value=serde_json::from_str(BUILTIN).unwrap();
        p["screens"]["home"]["element"]["placements"][1]["y"]=serde_json::json!(10.);
        assert!(parse(&serde_json::to_vec(&p).unwrap(),false).is_err());
        let mut p:serde_json::Value=serde_json::from_str(BUILTIN).unwrap();
        p["screens"]["display_settings"]["element"]["rows"][1]=serde_json::json!("mode");
        assert!(parse(&serde_json::to_vec(&p).unwrap(),false).is_err());
        let mut p:serde_json::Value=serde_json::from_str(BUILTIN).unwrap();
        p["screens"]["options_settings"]["element"]["children"].as_array_mut().unwrap().pop();
        assert!(parse(&serde_json::to_vec(&p).unwrap(),false).is_err());
    }
    #[test]fn all_native_routes_have_one_valid_tree_and_arc_is_reused(){
        let p=LocalPresentation::new(None);
        for t in Target::ALL{let a=p.tree(t);validate(t,&a).unwrap();assert!(Arc::ptr_eq(&a,&p.tree(t)));}
    }
    #[test]fn local_trees_are_strict_and_cannot_replace_the_native_shell(){
        let example=include_bytes!("../../docs/presentation-packages/screens.example.json");
        assert!(parse(example,true).is_ok());
        let forbidden=br#"{"schema":1,"screens":{"settings":{"id":"root","element":{"kind":"native","slot":"settings"}}}}"#;
        assert!(parse(forbidden,true).is_err());
        let mut p:serde_json::Value=serde_json::from_slice(example).unwrap();
        p["screens"]["links"]["element"]["children"][1]["id"]=p["screens"]["links"]["element"]["children"][0]["id"].clone();
        assert!(parse(&serde_json::to_vec(&p).unwrap(),true).is_err());
        let invalid=br#"{"schema":1,"screens":{"links":{"id":"root","element":{"kind":"links","url":"file:///bad"}}}}"#;
        assert!(parse(invalid,true).is_err());
        let duplicate=br#"{"schema":1,"screens":{"links":{"id":"a","element":{"kind":"links"}},"links":{"id":"b","element":{"kind":"links"}}}}"#;
        assert!(parse(duplicate,true).is_err());
        assert!(parse(&vec![0;MAX_BYTES+1],true).is_err());
    }
    #[test]fn local_override_preserves_other_builtins_and_invalid_package_falls_back(){
        let path=std::env::temp_dir().join(format!("sunward-presentation-{}-{}.json",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let builtin=LocalPresentation::new(None);
        std::fs::write(&path,include_bytes!("../../docs/presentation-packages/screens.example.json")).unwrap();
        let local=LocalPresentation::new(Some(&path));
        assert_eq!(builtin.tree(Target::Home).id,local.tree(Target::Home).id);
        assert!(matches!(local.tree(Target::Links).element,Element::Column{gap,..} if gap==16.));
        assert!(matches!(builtin.tree(Target::Links).element,Element::Column{gap,..} if gap==8.));
        std::fs::write(&path,b"{").unwrap();
        let fallback=LocalPresentation::new(Some(&path));
        assert!(matches!(fallback.tree(Target::Links).element,Element::Column{gap,..} if gap==8.));
        std::fs::remove_file(path).unwrap();
    }
    #[test]fn live_reload_preserves_good_tree_on_failure_and_reuses_arcs(){
        let dir=std::env::temp_dir().join(format!("sunward-presentation-live-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        let path=dir.join("screens.json");std::fs::write(&path,EXAMPLE).unwrap();
        let p=LocalPresentation::managed(Some(&path),false);
        let good=p.tree(Target::Links);let home=p.tree(Target::Home);
        let now=Instant::now()+RELOAD_INTERVAL*2;
        assert!(!p.reload_at(now,false));assert!(Arc::ptr_eq(&good,&p.tree(Target::Links)));
        std::fs::write(&path,b"{").unwrap();
        assert!(p.reload_at(now+RELOAD_INTERVAL,false));assert!(p.status().error.is_some());
        assert!(Arc::ptr_eq(&good,&p.tree(Target::Links)));assert!(Arc::ptr_eq(&home,&p.tree(Target::Home)));
        let mut data:serde_json::Value=serde_json::from_slice(EXAMPLE).unwrap();
        data["screens"]["links"]["element"]["gap"]=serde_json::json!(12.);
        std::fs::write(&path,serde_json::to_vec(&data).unwrap()).unwrap();
        assert!(p.reload_at(now+RELOAD_INTERVAL*2,false));assert!(p.status().error.is_none());
        assert!(matches!(p.tree(Target::Links).element,Element::Column{gap,..}if gap==12.));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]fn package_manager_selection_is_validated_persisted_and_never_overwrites_sample(){
        let dir=std::env::temp_dir().join(format!("sunward-presentation-manager-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let path=dir.join("screens.json");let p=LocalPresentation::managed(Some(&path),false);
        assert!(p.select(PackageSource::Named{id:"../bad".into()}).is_err());
        assert!(!dir.exists());
        p.create_example().unwrap();assert!(p.create_example().is_err());
        assert!(p.status().packages.contains(&"example".to_owned()));
        let source=PackageSource::Named{id:"example".into()};
        p.select(source.clone()).unwrap();assert_eq!(p.status().source,source);
        assert_eq!(LocalPresentation::managed(Some(&path),true).status().source,source);
        p.select(PackageSource::Bundled{}).unwrap();assert_eq!(p.status().overrides,0);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]fn validation_rejects_bad_geometry_binding_and_fill_order(){
        let n=|id:&str,element:Element|Node{id:id.into(),element};
        let bad=n("root",Element::Split{ratio:1.5,gap:12.,left:Box::new(n("l",Element::NewsHero{})),right:Box::new(n("r",Element::NewsArchive{}))});
        assert!(validate(Target::News,&bad).is_err());
        let bad=n("root",Element::Column{gap:4.,children:vec![n("links",Element::Links{}),n("text",Element::Text{source:TextSource::RuntimeNote,max_width:400.})]});
        assert!(validate(Target::Links,&bad).is_err());
        let bad=n("root",Element::Column{gap:4.,children:vec![n("hero",Element::NewsHero{}),n("archive",Element::NewsArchive{})]});
        assert!(validate(Target::News,&bad).is_err());
    }
}
