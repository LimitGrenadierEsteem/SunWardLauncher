//! Versioned, fail-closed launcher index for supported native backends.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Read, path::{Path, PathBuf}};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    #[serde(default = "v1")]
    schema_version: u32,
    #[serde(default)]
    libraries: BTreeMap<String, Entry>,
    #[serde(default)]
    title_args: Vec<String>,
    #[serde(default)]
    runtime_args: Option<Vec<String>>,
    // Inventory is descriptive; only libraries entries can select executable backends.
    #[serde(default, rename = "catalog")]
    _catalog: Option<serde_json::Value>,
    #[serde(default)]
    agility: Option<Agility>,
    #[serde(default)]
    direct_replacements: Vec<DirectReplacement>,
}
fn v1() -> u32 { 1 }

#[derive(Deserialize)]
#[serde(untagged)]
enum Entry { V1(String), V2(Library) }

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Library {
    path: String,
    version: String,
    sha256: String,
    replaces: Vec<String>,
    required: bool,
    fallback: Fallback,
    #[serde(default)]
    dependencies: Vec<Dependency>,
}
#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum Fallback { Legacy, Abort }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dependency { path: String, sha256: String }

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Agility { sdk_version: u32, files: Vec<Dependency> }

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DirectReplacement { original: Dependency, candidate: Dependency }

pub struct Selection {
    pub args: Vec<String>,
    pub warnings: Vec<String>,
    pub indexed: bool,
    pub runtime_args: Option<Vec<String>>,
}

fn dll_path(dir: &Path, raw: &str) -> Result<PathBuf, String> {
    let p = PathBuf::from(raw);
    let p = if p.is_absolute() { p } else { dir.join(p) };
    let p = p.canonicalize().map_err(|e| format!("{}: {e}", p.display()))?;
    if !p.is_file() || !p.extension().is_some_and(|s| s.eq_ignore_ascii_case("dll")) {
        return Err(format!("not a DLL file: {}", p.display()));
    }
    Ok(p)
}
fn verify_hash(path: &Path, expected: &str) -> Result<(), String> {
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid SHA-256".into());
    }
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut sha = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        sha.update(&buf[..n]);
    }
    let actual = format!("{:x}", sha.finalize());
    if !actual.eq_ignore_ascii_case(expected) {
        return Err(format!("SHA-256 mismatch: {}", path.display()));
    }
    Ok(())
}

fn backend(id: &str) -> Result<(&'static str, &'static [&'static str]), String> {
    match id {
        "gpu-memory" => Ok(("NativeGpuMemory.dll", &[])),
        "storage" => Ok(("NativeStorage.dll", &["XCRDAPI.dll"])),
        // Optional extra libraries are not core backends.
        _ => Err(format!("unsupported native backend: {id}")),
    }
}

fn backend_filename_matches(_id: &str, name: &std::ffi::OsStr, expected: &str) -> bool {
    name.eq_ignore_ascii_case(expected)
}

fn select(dir: &Path, text: &str) -> Result<Selection, String> {
    let profile: Profile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if !matches!(profile.schema_version, 1 | 2) { return Err("unsupported native index schema".into()); }
    // A direct DLL substitution must never be treated as an ordinary backend.
    // No direct adapter is approved yet; even identical export tables cannot
    // establish semantic ABI compatibility.
    for replacement in &profile.direct_replacements {
        let original = dll_path(dir, &replacement.original.path)?;
        let candidate = dll_path(dir, &replacement.candidate.path)?;
        verify_hash(&original, &replacement.original.sha256)?;
        verify_hash(&candidate, &replacement.candidate.sha256)?;
        crate::abi_gate::direct(&original, &candidate)?;
        return Err(format!("{}: export parity passed, but no approved direct ABI adapter", candidate.display()));
    }
    let runtime_args = profile.runtime_args;
    if let Some(a) = &runtime_args {
        if profile.schema_version != 2 || a.len() < 3 || a[0] != "run" || a[1] != "${game_exe}" ||
            !a[2..].iter().any(|v| v == "--execute") ||
            a[2..].iter().any(|v| v.contains('\0') || v == "--" || v.starts_with("--native-") || v.starts_with("--d3d12-sdk")
                || v == "--console" || v.starts_with("--console=")) {
            return Err("runtime_args must start with run, ${game_exe}, include --execute and omit legacy console profiles, native options and --".into());
        }
    } else if profile.schema_version == 2 {
        return Err("schema 2 requires runtime_args".into());
    }
    let mut result = Selection { args: vec![], warnings: vec![], indexed: true, runtime_args };
    if let Some(sdk) = profile.agility {
        if profile.schema_version != 2 || sdk.sdk_version == 0 { return Err("invalid Agility SDK selection".into()); }
        let mut core = None;
        let mut layers = None;
        for entry in sdk.files {
            let path = dll_path(dir, &entry.path)?;
            verify_hash(&path, &entry.sha256)?;
            if path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("D3D12Core.dll")) {
                if core.replace(path.clone()).is_some() { return Err("duplicate D3D12Core.dll".into()); }
            }
            if path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("d3d12SDKLayers.dll")) {
                if layers.replace(path).is_some() { return Err("duplicate SDK layers".into()); }
            }
        }
        let core = core.ok_or("Agility SDK missing D3D12Core.dll")?;
        let layers = layers.ok_or("Agility SDK missing d3d12SDKLayers.dll")?;
        let parent = core.parent().ok_or("Agility SDK missing directory")?;
        if layers.parent() != Some(parent) { return Err("Agility DLLs must share a directory".into()); }
        result.args.push("--d3d12-sdk".into());
        result.args.push(format!("{}={}", sdk.sdk_version, parent.to_str().ok_or("SDK path is not Unicode")?));
    }
    for (id, entry) in profile.libraries {
        let (name, replaces) = backend(&id)?;
        let (raw, strict, metadata) = match entry {
            Entry::V1(raw) if profile.schema_version == 1 => (raw, false, None),
            Entry::V2(v) if profile.schema_version == 2 => {
                if v.version.trim().is_empty() { return Err(format!("{id}: version required")); }
                if v.replaces.len() != replaces.len() || !replaces.iter().all(|n| v.replaces.iter().any(|s| s.eq_ignore_ascii_case(n))) {
                    return Err(format!("{id}: incompatible replacement declaration"));
                }
                let strict = v.required || v.fallback == Fallback::Abort;
                (v.path.clone(), strict, Some(v))
            }
            _ => return Err(format!("{id}: entry does not match index schema")),
        };
        let checked = (|| {
            let path = dll_path(dir, &raw)?;
            if !path.file_name().is_some_and(|n| backend_filename_matches(&id, n, name)) {
                return Err(format!("{id}: expected {name}"));
            }
            if let Some(v) = &metadata {
                verify_hash(&path, &v.sha256)?;
                for dep in &v.dependencies {
                    let dependency = dll_path(dir, &dep.path)?;
                    verify_hash(&dependency, &dep.sha256)?;
                }
            }
            crate::abi_gate::bridge(&path, &id)?;
            Ok::<_, String>(path)
        })();
        let path = match checked {
            Ok(p) => p,
            Err(e) if !strict && metadata.is_some() => {
                result.warnings.push(format!("{id}: {e}; using legacy backend"));
                continue;
            }
            Err(e) => return Err(e),
        };
        result.args.push("--native-library".into());
        result.args.push(format!("{id}={}", path.to_str().ok_or("DLL path is not Unicode")?));
        // required/fallback govern launcher preflight, not operation-level runtime recovery.
    }
    if profile.title_args.iter().any(|a| a.contains('\0')) { return Err("title argument contains NUL".into()); }
    if !profile.title_args.is_empty() {
        result.args.push("--".into());
        result.args.extend(profile.title_args);
    }
    Ok(result)
}
pub fn load(exe: &Path, game_root: &Path) -> Result<Selection, String> {
    // The game root owns the launch policy; runtime-local V1/V2 is a legacy fallback.
    match std::fs::read_to_string(game_root.join("native-libraries.json")) {
        Ok(text) => return select(game_root, &text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
        Err(e) => return Err(e.to_string()),
    }
    let dir = exe.parent().ok_or("runtime has no parent directory")?;
    match std::fs::read_to_string(dir.join("native-libraries.json")) {
        Ok(text) => select(dir, &text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Selection { args: vec![], warnings: vec![], indexed: false, runtime_args: None }),
        Err(e) => Err(e.to_string()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn script_hook_is_not_a_core_backend() {
        assert!(backend("script-hook").is_err());
        let name = "ScriptHookVI.dll";
        assert_eq!(name, "ScriptHookVI.dll");
        assert!(backend_filename_matches("script-hook", std::ffi::OsStr::new("ScriptHookVI.dll"), name));
        assert!(!backend_filename_matches("script-hook", std::ffi::OsStr::new("SunwardScriptHook.dll"), name));
        assert!(!backend_filename_matches("script-hook", std::ffi::OsStr::new("other.dll"), name));
        assert!(!backend_filename_matches("storage", std::ffi::OsStr::new("SunwardScriptHook.dll"), "NativeStorage.dll"));
    }
    #[test]
    fn game_root_policy_precedes_runtime_local_policy() {
        let dir = std::env::temp_dir().join(format!("sunward-root-policy-{}", std::process::id()));
        let root = dir.join("game");
        let runtime = dir.join("runtime");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&runtime).unwrap();
        std::fs::write(root.join("native-libraries.json"), r#"{"title_args":["root"]}"#).unwrap();
        std::fs::write(runtime.join("native-libraries.json"), r#"{"title_args":["local"]}"#).unwrap();
        let exe = runtime.join("ScarlettPort-Runtime.exe");
        assert_eq!(load(&exe, &root).unwrap().args, ["--", "root"]);
        std::fs::write(root.join("native-libraries.json"), "{").unwrap();
        assert!(load(&exe, &root).is_err());
        std::fs::remove_file(root.join("native-libraries.json")).unwrap();
        assert_eq!(load(&exe, &root).unwrap().args, ["--", "local"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn matching_exports_do_not_authorize_direct_replacement() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let original = dir.join("libraries/xbox/amd_fidelityfx_loader_xbox.dll");
        let candidate = dir.join("libraries/amd_fidelityfx_loader_dx12.dll");
        if !original.is_file() || !candidate.is_file() { return; }
        let hash = |p: &Path| format!("{:x}", Sha256::digest(std::fs::read(p).unwrap()));
        let profile = serde_json::json!({"direct_replacements":[{
            "original":{"path":"libraries/xbox/amd_fidelityfx_loader_xbox.dll","sha256":hash(&original)},
            "candidate":{"path":"libraries/amd_fidelityfx_loader_dx12.dll","sha256":hash(&candidate)}
        }]});
        let error = select(&dir, &profile.to_string()).err().expect("unapproved direct replacement");
        assert!(error.contains("no approved direct ABI adapter"), "{error}");
    }
    #[test]
    fn unsupported_schema_and_backend() {
        let dir = Path::new(".");
        assert!(select(dir, r#"{"schema_version":3}"#).is_err());
        assert!(select(dir, r#"{"libraries":{"unknown":"x.dll"}}"#).is_err());
    }
    #[test]
    fn native_profile_cannot_request_a_console() {
        let dir = Path::new(".");
        for args in [
            serde_json::json!(["run", "${game_exe}", "--execute", "--console", "series-s"]),
            serde_json::json!(["run", "${game_exe}", "--execute", "--console=series-x"]),
        ] {
            let profile = serde_json::json!({"schema_version": 2, "runtime_args": args});
            let error = select(dir, &profile.to_string()).err().expect("legacy profile rejected");
            assert!(error.contains("legacy console profiles"), "{error}");
        }
    }

    #[test]
    fn optional_hash_failure_falls_back_but_required_does_not() {
        let dir = std::env::temp_dir().join(format!("sunward-index-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("NativeGpuMemory.dll"), b"test").unwrap();
        let mut v = serde_json::json!({"schema_version":2,"runtime_args":["run","${game_exe}","--execute"],"libraries":{"gpu-memory":{
            "path":"NativeGpuMemory.dll","version":"test","sha256":"0".repeat(64),
            "replaces":[],"required":false,"fallback":"legacy"
        }}});
        let a = select(&dir, &v.to_string()).unwrap();
        assert_eq!(a.warnings.len(), 1);
        assert!(a.args.is_empty());
        v["libraries"]["gpu-memory"]["required"] = true.into();
        assert!(select(&dir, &v.to_string()).is_err());
        v["libraries"]["gpu-memory"]["sha256"] = format!("{:x}", Sha256::digest(b"test")).into();
        v["title_args"] = serde_json::json!(["-test", "a b"]);
        // Correct hash alone must not approve a non-PE file.
        assert!(select(&dir, &v.to_string()).is_err());
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/NativeGpuMemory.dll");
        if source.is_file() {
            let bytes = std::fs::read(source).unwrap();
            std::fs::write(dir.join("NativeGpuMemory.dll"), &bytes).unwrap();
            v["libraries"]["gpu-memory"]["sha256"] = format!("{:x}", Sha256::digest(&bytes)).into();
            let a = select(&dir, &v.to_string()).unwrap();
            assert_eq!(a.args[2..], ["--","-test","a b"]);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
