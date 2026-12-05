//! Registry of native modal identities and blocking policy.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ModalId { Preparation, Engines, LaunchCheck, Crash }
#[derive(Clone,Copy)]
pub struct ModalSpec { pub id:ModalId,pub key:&'static str,pub blocks_navigation:bool }
pub const MODALS:[ModalSpec;4]=[
    ModalSpec{id:ModalId::Preparation,key:"precompile",blocks_navigation:true},
    ModalSpec{id:ModalId::Engines,key:"engine-picker",blocks_navigation:true},
    ModalSpec{id:ModalId::LaunchCheck,key:"launch-check",blocks_navigation:true},
    ModalSpec{id:ModalId::Crash,key:"crash-prompt",blocks_navigation:true},
];
pub fn spec(id:ModalId)->&'static ModalSpec {MODALS.iter().find(|m|m.id==id).unwrap()}
#[derive(Clone,Copy,Default,PartialEq,Eq)]
pub struct ModalState { pub preparation:bool,pub engines:bool,pub launch:bool,pub crash:bool }
impl ModalState{
    pub fn open(self,id:ModalId)->bool{match id{ModalId::Preparation=>self.preparation,ModalId::Engines=>self.engines,ModalId::LaunchCheck=>self.launch,ModalId::Crash=>self.crash}}
    pub fn blocks(self)->bool{MODALS.iter().any(|m|m.blocks_navigation&&self.open(m.id))}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn each_registered_modal_blocks_navigation_independently(){
        assert!(!ModalState::default().blocks());
        for (i,m) in MODALS.iter().enumerate(){
            assert!(!MODALS[..i].iter().any(|x|x.key==m.key||x.id==m.id));
            let mut s=ModalState::default();
            match m.id{ModalId::Preparation=>s.preparation=true,ModalId::Engines=>s.engines=true,ModalId::LaunchCheck=>s.launch=true,ModalId::Crash=>s.crash=true}
            assert!(s.blocks()&&s.open(m.id));
            assert_eq!(spec(m.id).key,m.key);
        }
    }
}
