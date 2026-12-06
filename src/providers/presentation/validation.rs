//! Structural and geometry validation for local presentation packages.
use super::*;

#[derive(Default)]
struct Validation<'a>{
    ids:BTreeSet<&'a str>,actions:BTreeSet<ActionId>,count:usize,links:usize,hero:usize,archive:usize,brand:usize,
    session_rows:BTreeSet<SessionRowKind>,session_preset:usize,blocks:BTreeSet<BlockId>,
}
fn bounded(value:f32,min:f32,max:f32)->bool{value.is_finite()&&(min..=max).contains(&value)}
fn permutation<T:Ord+Copy>(items:&[T],required:&[T])->bool{
    items.len()==required.len()&&items.iter().all(|item|required.contains(item))&&required.iter().all(|item|items.contains(item))
}
fn walk<'a>(node:&'a Node,target:Target,depth:usize,v:&mut Validation<'a>)->Result<(),String>{
    v.count+=1;
    if depth>MAX_DEPTH||v.count>MAX_NODES{return Err("Presentation tree exceeds depth or node limit.".into());}
    if node.id.is_empty()||node.id.len()>64||!node.id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-'||c==b'_')||!v.ids.insert(node.id.as_str()){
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
pub(super) fn validate(target:Target,root:&Node)->Result<(),String>{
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
pub(super) fn parse(bytes:&[u8],local:bool)->Result<Package,String>{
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
