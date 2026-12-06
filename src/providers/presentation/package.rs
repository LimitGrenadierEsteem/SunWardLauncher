use super::*;

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="snake_case",deny_unknown_fields)]
pub enum PackageSource{Bundled{},Local{},Named{id:String}}
impl PackageSource{
    pub fn label(&self)->&str{match self{Self::Bundled{}=>"Bundled",Self::Local{}=>"Local (screens.json)",Self::Named{id}=>id}}
    pub(super) fn valid(&self)->bool{match self{Self::Named{id}=>valid_package_id(id),_=>true}}
}
pub(super) fn valid_package_id(id:&str)->bool{
    !id.is_empty()&&id.len()<=48&&id.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'||c==b'-')
        &&!matches!(id.to_ascii_lowercase().as_str(),"con"|"prn"|"aux"|"nul"|"com1"|"com2"|"com3"|"com4"|"com5"|"com6"|"com7"|"com8"|"com9"|"lpt1"|"lpt2"|"lpt3"|"lpt4"|"lpt5"|"lpt6"|"lpt7"|"lpt8"|"lpt9")
}
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Selection{pub(super) schema:u32,pub(super) source:PackageSource}
#[derive(Clone,Debug)]
pub struct PackageStatus{
    pub source:PackageSource,pub revision:u64,pub overrides:usize,pub error:Option<String>,
    pub packages:Vec<String>,pub writable:bool,
}
pub(super) fn read_bounded(path:&Path,limit:usize)->Result<Vec<u8>,String>{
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
