//! Static PE export preflight. Never executes the DLL.
use std::{collections::{BTreeMap,BTreeSet},path::Path};

#[derive(Debug, PartialEq, Eq)]
struct Export { names: BTreeSet<String>, kind: u8, forwarder: Option<String> }
#[derive(Debug)]
struct Table { machine:u16, slots:BTreeMap<u32,Export> }
fn parse(b:&[u8])->Result<Table,String> {
    fn read<const N:usize>(b:&[u8],o:usize)->Result<[u8;N],String>{
        b.get(o..o.checked_add(N).ok_or("offset overflow")?).ok_or("truncated PE")?.try_into().map_err(|_|"truncated PE".into())
    }
    let u=|o| read::<4>(b,o).map(u32::from_le_bytes);
    let h=|o| read::<2>(b,o).map(u16::from_le_bytes);
    if b.get(..2)!=Some(b"MZ"){return Err("invalid MZ".into());}
    let q=u(60)? as usize;
    if read::<4>(b,q)?!=*b"PE\0\0"{return Err("invalid PE".into());}
    let machine=h(q+4)?;
    let o=q+24;
    if h(o)?!=0x20b || machine!=0x8664{return Err("native backend requires AMD64 PE32+".into());}
    if h(q+20)?<120 || u(o+108)?<1{return Err("missing export directory".into());}
    let sec=o+h(q+20)? as usize;
    let mut sections=Vec::new();
    for i in 0..h(q+6)? as usize{
        let s=sec+40*i;
        sections.push((u(s+8)?,u(s+12)?,u(s+16)?,u(s+20)?,u(s+36)?));
    }
    let headers=u(o+60)?;
    let off=|r:u32|->Result<usize,String>{
        if r<headers{return Ok(r as usize);}
        for &(_,va,rs,ptr,_) in &sections{
            if let Some(d)=r.checked_sub(va).filter(|d|*d<rs){
                return Ok(ptr.checked_add(d).ok_or("RVA overflow")? as usize)
            }
        }
        Err(format!("unmapped RVA {r:x}"))
    };
    let st=|r:u32|->Result<String,String>{
        let tail=b.get(off(r)?..).ok_or("string RVA")?;
        let n=tail.iter().position(|&c|c==0).ok_or("unterminated export string")?;
        let s=std::str::from_utf8(&tail[..n]).map_err(|_|"invalid export name")?;
        if s.is_empty()||!s.is_ascii(){return Err("invalid export string".into());}
        Ok(s.to_owned())
    };
    let (rva,size)=(u(o+112)?,u(o+116)?);
    if rva==0||size<40{return Err("empty export directory".into());}
    let e=off(rva)?;
    let (base,nf,nn)=(u(e+16)?,u(e+20)? as usize,u(e+24)? as usize);
    if nf==0||nf>100000||nn>100000{return Err("invalid export count".into());}
    let f=off(u(e+28)?)?;
    let mut names:BTreeMap<usize,BTreeSet<String>>=BTreeMap::new();
    if nn!=0{
        let na=off(u(e+32)?)?;
        let ord=off(u(e+36)?)?;
        for i in 0..nn{
            let slot=h(ord+2*i)? as usize;
            if slot>=nf{return Err("invalid export ordinal".into());}
            names.entry(slot).or_default().insert(st(u(na+4*i)?)?);
        }
    }
    let mut slots=BTreeMap::new();
    for i in 0..nf{
        let r=u(f+4*i)?;
        let ns=names.remove(&i).unwrap_or_default();
        if r==0{if !ns.is_empty(){return Err("named null export".into());}continue;}
        let forwarder=if r>=rva && r-rva<size{Some(st(r)?)}else{None};
        let kind=if forwarder.is_some(){2}else if sections.iter().any(|&(vs,va,rs,_,flags)|r.checked_sub(va).is_some_and(|d|d<vs.max(rs)) && flags&0x20000000!=0){1}else{0};
        slots.insert(base.checked_add(i as u32).ok_or("ordinal overflow")?,Export{names:ns,kind,forwarder});
    }
    Ok(Table{machine,slots})
}
fn table(path:&Path)->Result<Table,String>{
    parse(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|format!("{}: {e}",path.display()))
}
pub fn bridge(path:&Path,id:&str)->Result<(),String>{
    let required:&[&str]=match id{
        "gpu-memory"=> &["NativeCreateUpload","NativeReleaseUpload"],
        "storage"=> &["NativeStorageOpen","NativeStorageClose","NativeStorageCreateReader","NativeStorageReleaseReader","NativeStorageRead"],
        // Optional extra libraries are validated by the runtime.
        _=>return Err(format!("unknown bridge ABI: {id}"))
    };
    let t=table(path)?;
    for name in required{
        if !t.slots.values().any(|e|e.kind==1 && e.names.contains(*name)){
            return Err(format!("{id}: required native code export absent: {name}"));
        }
    }
    Ok(())
}
pub fn direct(original:&Path,candidate:&Path)->Result<(),String>{
    let a=table(original)?;let b=table(candidate)?;
    if a.machine!=b.machine||a.slots!=b.slots{
        return Err("direct replacement export/ordinal/type/forwarder mismatch".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn malformed_pe_rejected(){for b in [vec![],vec![0;128],b"MZ".to_vec()]{assert!(parse(&b).is_err());}}
    #[test]fn real_contracts_if_installed(){
        let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join("libraries");
        if !root.is_dir(){return;}
        bridge(&root.join("NativeGpuMemory.dll"),"gpu-memory").unwrap();
        bridge(&root.join("NativeStorage.dll"),"storage").unwrap();
        let xbox_fidelityfx = root.join("xbox/amd_fidelityfx_loader_xbox.dll");
        let pc_fidelityfx = root.join("amd_fidelityfx_loader_dx12.dll");
        if xbox_fidelityfx.is_file() && pc_fidelityfx.is_file() {
            direct(&xbox_fidelityfx, &pc_fidelityfx).unwrap();
        } else {
            eprintln!("Skipping optional FidelityFX reference comparison: Xbox reference present={}, PC fixture present={}", xbox_fidelityfx.is_file(), pc_fidelityfx.is_file());
        }
        assert!(direct(&root.join("xbox/Bink2Scarlett.dll"),&root.join("BinkPcBridge.dll")).is_err());
    }
}
