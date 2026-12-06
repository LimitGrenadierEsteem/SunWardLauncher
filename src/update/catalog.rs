//! Shared REST release catalog validation.
use super::*;
use serde_json::Value;

pub(super) fn origin(endpoint: &str) -> Result<String,String> {
    let host=endpoint.strip_prefix("https://").and_then(|u|u.split('/').next()).ok_or("Invalid service origin")?;
    if host.contains(['@','?','#']) || !valid_remote_url(endpoint) { return Err("Invalid service origin".into()); }
    Ok(format!("https://{host}"))
}
pub(super) fn json(url:&str)->Result<Value,String> {
    let response=get(url)?;
    if !response.header("Content-Type").is_some_and(|v|v.split(';').next().is_some_and(|t|t.trim().eq_ignore_ascii_case("application/json"))) { return Err("Update API returned a non-JSON response".into()); }
    let mut bytes=Vec::new();
    response.into_reader().take(MAX_MANIFEST_BYTES+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len() as u64>MAX_MANIFEST_BYTES{return Err("Update response too large".into());}
    serde_json::from_slice(&bytes).map_err(|e|e.to_string())
}
pub(super) fn parse(m:&Value,endpoint:&str)->Result<Release,String> {
    let version=m["version"].as_str().ok_or("Missing version")?;
    let parts:Vec<_>=version.split('.').collect();
    if parts.len()!=3 || parts.iter().any(|p|p.is_empty() || (p.len()>1 && p.starts_with('0')) || !p.bytes().all(|b|b.is_ascii_digit()) || p.parse::<u64>().is_err()){return Err("Invalid release version".into());}
    let prefix=format!("{}/",origin(endpoint)?);
    let zip_name=format!("GTA6.pc-{version}.zip");
    let zip_url=m["package_url"].as_str().filter(|u|valid_remote_url(u) && u.starts_with(&prefix) && u.ends_with(&format!("/{version}/{zip_name}"))).ok_or("Invalid package URL")?;
    let expected=default_notes_url(zip_url).ok_or("Invalid notes URL")?;
    let notes_link=m["notes_url"].as_str().filter(|u|*u==expected).ok_or("Invalid notes URL")?;
    let digest=m["sha256"].as_str().filter(|h|valid_hash(h)).ok_or("Invalid SHA-256")?;
    let size=m["size"].as_u64().filter(|s|*s>0 && *s<=(2<<30)).ok_or("Invalid package size")?;
    Ok(Release{version:version.into(),zip_name,zip_url:zip_url.into(),digest:Some(digest.into()),sums_url:None,web_package:true,notes:String::new(),notes_url:Some(notes_link.into()),page:endpoint.into(),size:Some(size)})
}
pub fn release_notes(r:&Release)->Result<String,String>{fetch_notes(&r.zip_url,r.notes_url.as_deref()).map(|(text,_)|text)}
pub fn list()->Result<Vec<Release>,String>{
    let endpoint=update_url();let base=origin(&endpoint)?;
    let mut releases=Vec::new();let mut seen=std::collections::BTreeSet::new();let mut expected=None;
    const LIMIT:usize=100;
    for page in 1..=100{
        let m=json(&format!("{base}/api/v1/releases?channel=stable&platform=windows-x64&page={page}&limit={LIMIT}"))?;
        let items=m["items"].as_array().ok_or("Invalid release catalog")?;
        let total=m["pagination"]["total"].as_u64().filter(|t|*t<=10_000).ok_or("Invalid or oversized catalog")? as usize;
        if m["pagination"]["page"].as_u64()!=Some(page as u64)||m["pagination"]["limit"].as_u64()!=Some(LIMIT as u64)||expected.is_some_and(|n|n!=total)||items.len()!=total.saturating_sub((page-1)*LIMIT).min(LIMIT){return Err("Catalog changed; refresh to retry".into());}
        expected=Some(total);
        for item in items{let r=parse(item,&endpoint)?;if !seen.insert(r.version.clone()){return Err("Duplicate release; refresh to retry".into());}releases.push(r);}
        if releases.len()==total{releases.sort_by(|a,b|parse_version(&b.version).cmp(&parse_version(&a.version)));return Ok(releases);}
    }
    Err("Catalog exceeds supported size".into())
}
