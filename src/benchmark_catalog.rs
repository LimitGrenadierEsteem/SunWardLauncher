//! Discovery inventory only: resource metadata is not launch authorization.
use serde::Deserialize;
use std::{fs,io::{Read,BufReader},path::Path};
use sha2::{Digest,Sha256};
#[derive(Debug,Deserialize)]
pub struct Archive {
    pub archive:String,
    #[serde(default)] pub size:u64,
    #[serde(default)] pub coverage:String,
    #[serde(default)] pub aligned_header_count:u64,
    #[serde(default)] pub plaintext_match_count:u64,
    #[serde(default)] pub decoded_catalog:bool,
    #[serde(default)] pub error:Option<String>,
}
#[derive(Debug,Deserialize)]
pub struct Catalog {
    schema:u32,
    pub game_sha256:String,
    pub archives:Vec<Archive>,
    verified_scenes:Vec<serde_json::Value>,
    selectable_scenes:Vec<serde_json::Value>,
}
impl Catalog{
    pub fn parse(json:&[u8])->Result<Self,String>{
        let c:Self=serde_json::from_slice(json).map_err(|e|e.to_string())?;
        if c.schema!=2{return Err("Unsupported scene catalog schema".into());}
        if c.game_sha256.len()!=64||!c.game_sha256.bytes().all(|b|b.is_ascii_hexdigit()){
            return Err("Invalid title SHA-256".into());
        }
        if !c.verified_scenes.is_empty()||!c.selectable_scenes.is_empty(){
            return Err("Native scene execution contract is not supported by this build".into());
        }
        if c.archives.len()>1024{return Err("Scene inventory exceeds supported limits".into());}
        Ok(c)
    }
    pub fn load(root:&Path)->Result<Self,String>{
        let path=root.join("work/native-scene-catalog-v2/catalog.json");
        let mut bytes=Vec::new();
        fs::File::open(&path).map_err(|e|format!("Scene catalog unavailable: {e}"))?
            .take(8*1024*1024+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
        if bytes.len()>8*1024*1024{return Err("Scene inventory too large".into());}
        let c=Self::parse(&bytes)?;
        let mut title=BufReader::new(fs::File::open(root.join(crate::GAME_EXE)).map_err(|e|e.to_string())?);
        let mut hash=Sha256::new();
        let mut buf=vec![0;1024*1024];
        loop{let n=title.read(&mut buf).map_err(|e|e.to_string())?;if n==0{break;}hash.update(&buf[..n]);}
        if !format!("{:x}",hash.finalize()).eq_ignore_ascii_case(&c.game_sha256){
            return Err("Scene catalog belongs to a different game executable".into());
        }
        Ok(c)
    }
    pub fn full_count(&self)->usize{
        self.archives.iter().filter(|a|a.coverage=="full_plaintext_scan").count()
    }
    pub fn match_count(&self)->u64{
        self.archives.iter().map(|a|a.plaintext_match_count).fold(0,u64::saturating_add)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn report()->serde_json::Value{
        serde_json::json!({"schema":2,"game_sha256":"a".repeat(64),"archives":[{"archive":"script.rpf","size":100,"coverage":"full_plaintext_scan","plaintext_match_count":0}],"verified_scenes":[],"selectable_scenes":[]})
    }
    #[test]fn accepts_inventory_not_scene(){
        let c=Catalog::parse(&serde_json::to_vec(&report()).unwrap()).unwrap();
        assert_eq!(c.full_count(),1);assert_eq!(c.match_count(),0);
    }
    #[test]fn rejects_invented_scene(){
        let mut v=report();v["selectable_scenes"]=serde_json::json!(["invented"]);
        assert!(Catalog::parse(&serde_json::to_vec(&v).unwrap()).is_err());
    }
    #[test]fn rejects_incompatible_report(){
        let mut v=report();v["schema"]=serde_json::json!(1);
        assert!(Catalog::parse(&serde_json::to_vec(&v).unwrap()).is_err());
    }
}
