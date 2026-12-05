//! Read-only tree projection of the active, validated presentation package.
//! Synthetic child identities are distinct from schema node identities.
use super::presentation::{Element,Node,PresentationProvider,Target};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum TreeKind { Root, Group, Screen, Layout, Editor, Action, Binding, Content, Native, Spacer }

#[derive(Clone,Debug)]
pub(crate) struct TreeNode{
    pub key:String,
    pub title:String,
    pub detail:String,
    pub kind:TreeKind,
    pub children:Vec<TreeNode>,
    pub default_open:bool,
}
impl TreeNode{
    fn new(key:String,title:String,detail:String,kind:TreeKind,children:Vec<Self>)->Self{
        Self{key,title,detail,kind,children,default_open:false}
    }
    pub fn count(&self)->usize{1+self.children.iter().map(Self::count).sum::<usize>()}
    pub fn walk(&self,visit:&mut impl FnMut(&Self)){
        visit(self);for child in &self.children{child.walk(visit);}
    }
}
fn pretty(value:impl std::fmt::Debug)->String{
    let name=format!("{value:?}");let mut out=String::new();
    for (i,c) in name.chars().enumerate(){if i>0&&c.is_ascii_uppercase(){out.push(' ');}out.push(c);}
    out
}
fn item(parent:&str,kind:TreeKind,value:impl std::fmt::Debug,detail:String)->TreeNode{
    TreeNode::new(format!("{parent}/item/{value:?}"),pretty(value),detail,kind,Vec::new())
}
fn node(target:Target,src:&Node)->TreeNode{
    use Element::*;use TreeKind as K;
    let key=format!("screen/{target:?}/node/{}",src.id);
    let (title,kind,detail,children)=match &src.element{
        Native{slot}=>("Native shell".into(),K::Native,pretty(slot),vec![]),
        Deck{placements}=>("Home deck".into(),K::Layout,format!("{} regions",placements.len()),placements.iter().map(|p|item(&key,K::Content,p.block,format!("Y: {:.0}",p.y))).collect()),
        Block{block}=>(pretty(block),K::Content,"Component".into(),vec![]),
        DisplayGrid{rows}=>("Display editors".into(),K::Editor,format!("{} fields",rows.len()),rows.iter().map(|r|item(&key,K::Editor,r,"Binding".into())).collect()),
        RuntimeSections{sections}=>("Runtime editors".into(),K::Editor,format!("{} groups",sections.len()),sections.iter().map(|r|item(&key,K::Editor,r,"Editor group".into())).collect()),
        FeatureSections{sections}=>("Feature editors".into(),K::Editor,format!("{} groups",sections.len()),sections.iter().map(|r|item(&key,K::Editor,r,"Editor group".into())).collect()),
        Column{gap,children}=>("Column".into(),K::Layout,format!("{:.0}px gap",gap),children.iter().map(|c|node(target,c)).collect()),
        Split{ratio,gap,left,right}=>("Split layout".into(),K::Layout,format!("{:.0}/{:.0} · {:.0}px",ratio*100.,(1.-ratio)*100.,gap),vec![node(target,left),node(target,right)]),
        Caption{source}=>(pretty(source),K::Binding,"Caption binding".into(),vec![]),
        Text{source,max_width}=>(pretty(source),K::Binding,format!("Text · {:.0}px",max_width),vec![]),
        Spacer{height}=>("Spacer".into(),K::Spacer,format!("{height:.0}px"),vec![]),
        Rule{}=>("Divider".into(),K::Spacer,"Decoration".into(),vec![]),
        Brand{}=>("Brand".into(),K::Content,"Asset".into(),vec![]),
        Actions{items}=>("Actions".into(),K::Action,format!("{} commands",items.len()),items.iter().map(|r|item(&key,K::Action,r,"Typed command".into())).collect()),
        Links{}=>("Project links".into(),K::Content,"Catalog".into(),vec![]),
        NewsHero{}=>("Featured news".into(),K::Content,"Catalog".into(),vec![]),
        NewsArchive{}=>("News archive".into(),K::Content,"Catalog".into(),vec![]),
        SessionRow{source}=>(pretty(source),K::Binding,"Session row".into(),vec![]),
        SessionPreset{}=>("Preset".into(),K::Editor,"Typed binding".into(),vec![]),
    };
    TreeNode::new(key,title,detail,kind,children)
}
pub(crate) fn project(provider:&dyn PresentationProvider)->TreeNode{
    use TreeKind as K;
    let mut pages=Vec::new();let mut settings=Vec::new();
    for target in Target::ALL{
        let schema=provider.tree(target);let name=pretty(target);
        let child=node(target,&schema);
        let entry=TreeNode::new(format!("screen/{target:?}"),name,format!("{} nodes",child.count()),K::Screen,vec![child]);
        if matches!(target,Target::GameSettings|Target::DisplaySettings|Target::OptionsSettings|Target::RuntimeSettings|Target::FeatureSettings|Target::About){settings.push(entry);}else{pages.push(entry);}
    }
    let groups=vec![
        TreeNode::new("pages".into(),"Screens".into(),format!("{} screens",pages.len()),K::Group,pages),
        TreeNode::new("settings".into(),"Settings".into(),format!("{} editors",settings.len()),K::Group,settings),
    ];
    let count=groups.iter().map(TreeNode::count).sum::<usize>();
    let mut root=TreeNode::new("root".into(),"Interface tree".into(),format!("{} items",count),K::Root,groups);
    root.default_open=true;root
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::providers::presentation::LocalPresentation;
    #[test]
    fn projection_contains_each_target_once_with_unique_stable_keys(){
        let p=LocalPresentation::new(None);
        let root=project(&p);
        assert_eq!(root.children.len(),2);
        assert_eq!(root.children.iter().map(|n|n.children.len()).sum::<usize>(),Target::ALL.len());
        let mut keys=std::collections::BTreeSet::new();
        root.walk(&mut |n|assert!(keys.insert(n.key.clone())));
        assert_eq!(keys.len(),root.count());
        assert!(root.children.iter().flat_map(|g|&g.children).any(|n|n.title=="Home"));
        let mut other=std::collections::BTreeSet::new();project(&p).walk(&mut |n|{other.insert(n.key.clone());});assert_eq!(keys,other);
    }
}
