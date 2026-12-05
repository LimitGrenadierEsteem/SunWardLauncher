//! Validated launch overrides for the rendering/memory performance pipeline.
//! Missing keys follow the selected preset or the runtime's own default.
use std::collections::BTreeMap;
use std::process::Command;

pub type Overrides = BTreeMap<String, String>;
pub struct OptionSpec {
    pub group: &'static str,
    pub key: &'static str,
    pub title: &'static str,
    pub values: &'static [&'static str],
}
const BOOL: &[&str] = &["0", "1"];
macro_rules! opt {
    ($g:expr,$k:expr,$t:expr) => { OptionSpec {group:$g,key:concat!("SCARLETT_",$k),title:$t,values:BOOL} };
    ($g:expr,$k:expr,$t:expr,$v:expr) => { OptionSpec {group:$g,key:concat!("SCARLETT_",$k),title:$t,values:$v} };
}
pub const OPTIONS: &[OptionSpec] = &[
    opt!("Submission / copy-back","COPYBACK_SCRATCH","Reusable copy-back and relay scratch"),
    opt!("Submission / copy-back","ADAPTIVE_SUBMIT","Adaptive submission and memory budgets"),
    opt!("Submission / copy-back","RELAY","Submission relay mode",&["0","1","2"]),
    opt!("Submission / copy-back","RELAY_COPY","Relay copy queue"),
    opt!("Submission / copy-back","CARD_AWAKE","Synthetic GPU clock keep-awake"),
    opt!("Submission / copy-back","WIDE_BACK","Wide GPU readback"),
    opt!("Submission / copy-back","CARD_REHASH_RUNS","GPU changed-block rehash"),
    opt!("Submission / copy-back","JOIN_COPIES","Join resource copies"),
    opt!("Submission / copy-back","JOIN_PARTS","Submission batch parts",&["1","2","4","8","16"]),
    opt!("Submission / copy-back","JOIN_LISTS","Submission batch lists",&["1","8","16","32","48","64"]),
    opt!("Submission / copy-back","LATE_WAIT","Late wait mode",&["0","1","2"]),
    opt!("Submission / copy-back","SCRATCH_POOL","Submission scratch pool"),
    opt!("Submission / copy-back","LAND_THREADS","Landing workers",&["1","2","3","4","6","8","12","16"]),
    opt!("Submission / copy-back","COPY_MODE","Copy implementation",&["0","plain"]),
    opt!("Textures / streaming","UPLOAD_AHEAD","Background texture upload"),
    opt!("Textures / streaming","TEXTURE_QUEUE_PARTITION","Bounded queue selection"),
    opt!("Textures / streaming","TEXTURE_PHYSICAL_RESERVE","Physical RAM reserve"),
    opt!("Textures / streaming","TEXTURE_ALIAS_REFRESH","Shared section refresh"),
    opt!("Textures / streaming","TEXTURE_SCRATCH_TRIM","Trim large CPU texture scratch"),
    opt!("Textures / streaming","TEXTURE_DIRTY_ROWS","Incremental linear rows"),
    opt!("Textures / streaming","TEXTURE_DIRTY_TILES","Incremental GFX10 tiles"),
    opt!("Textures / streaming","FINGERPRINT_ALIAS","Native alias fingerprint"),
    opt!("Textures / streaming","TEXTURE_NO_WAIT","Texture no-wait"),
    opt!("Textures / streaming","LEVELS_ON_DEMAND","On-demand mip residency"),
    opt!("Memory / lifetime","ORDERED_RETIREMENT","Ordered resource retirement"),
    opt!("Memory / lifetime","EXACT_IDLE_SWEEP","Fence-safe exact idle sweep"),
    opt!("Memory / lifetime","SHADOW_COVER_REUSE","Shadow coverage reuse"),
    opt!("Memory / lifetime","SNAPSHOT_RECYCLE_DROP","Recycle private CPU snapshots"),
    opt!("Memory / lifetime","STAGING_FENCE_REUSE","Staging fence reuse"),
    opt!("Memory / lifetime","AHEAD_FENCE_REUSE","Background staging fence reuse"),
    opt!("Memory / lifetime","WINDOW_KB","Shadow window (KiB)",&["64","128","256","512","1024","2048","4096"]),
    opt!("Memory / lifetime","SNAPSHOT_POOL","Snapshot pool entries",&["0","64","128","256","512","1024","2048"]),
    opt!("Memory / lifetime","KEEP_SNAPSHOTS_MB","Snapshot budget (MiB)",&["0","16","32","64","128","256","512"]),
    opt!("Memory / lifetime","KEEP_SNAPSHOTS","Retain snapshots"),
    opt!("Memory / lifetime","CARD_BUFFERS_MIN_KB","Card buffer threshold (KiB)",&["64","128","256","512","1024","4096"]),
    opt!("CPU / descriptors","ADAPTIVE_SLEEP0","Adaptive Sleep(0) backoff"),
    opt!("CPU / descriptors","SHAPE_CACHE","Descriptor shape cache"),
    opt!("CPU / descriptors","RESOURCE_VIEW_CACHE","Resource view cache",&["0","1","epoch"]),
    opt!("CPU / descriptors","QUICK_MIRROR","Quick descriptor mirror"),
    opt!("CPU / descriptors","WRITEWATCH_REFUSED_CACHE","WriteWatch refusal cache"),
    opt!("CPU / descriptors","WRITEWATCH_SINGLE_PASS","Submission-wide WriteWatch"),
    opt!("CPU / descriptors","SMALL_COPY","Small guarded copy threshold", &["0","256","512","1024","2048","4096"]),
    opt!("Diagnostics","CPU_PROFILE","CPU submission profiling"),
    opt!("Diagnostics","GPU_PROFILE","GPU timestamp profiling"),
    opt!("Diagnostics","CARD_SPANS","GPU command-list spans"),
    opt!("Diagnostics","DESCRIPTOR_CACHE_STATS","Descriptor cache counters"),
    opt!("Diagnostics","TEXTURE_PROFILE","Texture stage profiling"),
    opt!("Diagnostics","COPYBACK_PROFILE","Copy-back and relay profiling"),
    opt!("Diagnostics","CAPTURE_LOG","Frame CSV (no image capture)"),
    opt!("Submission / copy-back","WIDE_MERGE","Parallel readback merge"),
    opt!("Submission / copy-back","WIDE_REFRESH","Parallel resource refresh"),
    opt!("Submission / copy-back","REFRESH_AHEAD","Refresh ahead of writes"),
    opt!("Submission / copy-back","REFRESH_FRONT","Front-loaded refresh"),
    opt!("Submission / copy-back","SEND_CHANGED","Changed ranges only"),
    opt!("Submission / copy-back","COPY_ASK","Check destination commitment"),
    opt!("Submission / copy-back","SUBMIT_DEPTH","Submission queue depth",&["8","16","32","64","128"]),
    opt!("Submission / copy-back","SUBMIT_FRAMES","Queued present limit",&["0","1","2","3"]),
    opt!("Textures / streaming","WIDE_TEXTURES","Parallel texture refresh"),
    opt!("Textures / streaming","TEXTURE_POOL","Texture storage pool"),
    opt!("Textures / streaming","TEXTURE_STAGE_MB","Texture staging budget (MiB)",&["64","128","192","256","384","512"]),
    opt!("Textures / streaming","TEXTURE_STAGE_MS","Texture staging budget (ms)",&["16","33","50","100","250","500"]),
    opt!("Textures / streaming","MAPPED_BY_VIEWS","Mapped bytes from views"),
    opt!("Textures / streaming","MAPPED_BY_PAGE","Mapped bytes by page"),
    opt!("Textures / streaming","COMMITTED_QUERY","Committed memory query"),
    opt!("Memory / lifetime","MIXED_STAGING_FENCE_REUSE","Mixed staging fence reuse"),
    opt!("CPU / descriptors","HEAP_PASS_ASIDE","Background heap pass"),
    opt!("CPU / descriptors","HEAP_SYNC_ASIDE","Background heap sync"),
    opt!("CPU / descriptors","HEAP_SYNC_EARLY","Early heap sync (ms)",&["0","1","2","4","8","16"]),
    opt!("CPU / descriptors","PIPELINE_WORKERS","Pipeline compilation workers",&["1","2","4","8","12","16"]),
    opt!("CPU / descriptors","MAP_THREADS","Memory mapping workers",&["0","1","2","4","8","16","auto"]),
    opt!("Diagnostics","D3D12_DRED","D3D12 crash diagnostics",&["0","1","light","faults"]),
];
pub const GROUPS: &[&str] = &["Submission / copy-back","Textures / streaming","Memory / lifetime","CPU / descriptors","Diagnostics"];

pub fn spec(key: &str) -> Option<&'static OptionSpec> {
    OPTIONS.iter().find(|s| s.key == key)
}

pub fn validate(key: &str, value: &str) -> Result<&'static str,String> {
    let s=spec(key).ok_or_else(||crate::i18n::catalog::message("advanced.unknown",&[("key",key)]))?;
    if !s.values.contains(&value) { return Err(crate::i18n::catalog::message("advanced.value",&[("key",key),("value",value),("allowed",&s.values.join(", "))])); }
    Ok(s.key)
}

// CLI overrides are session-only. Reject invalid values rather than silently
// falling back. Last explicitly supplied occurrence wins.
pub fn cli_overrides(args: impl IntoIterator<Item=String>) -> Result<Overrides,String> {
    let mut result=Overrides::new();
    for arg in args {
        if arg=="--scarlett-env" || arg=="--sunward-env" {return Err("Use --sunward-env=SCARLETT_KEY=VALUE".into());}
        if let Some(pair)=arg.strip_prefix("--sunward-env=").or_else(|| arg.strip_prefix("--scarlett-env=")) {
            let (key,value)=pair.split_once('=').ok_or("Expected --sunward-env=SCARLETT_KEY=VALUE")?;
            validate(key,value)?;
            result.insert(key.into(),value.into());
        }
    }
    Ok(result)
}

pub fn apply(env: &mut Vec<(&'static str,String)>, saved: &Overrides, cli: &Overrides) -> Result<(),String> {
    for values in [saved,cli] {
        for (k,v) in values {
            crate::presets::set(env,validate(k,v)?,v.clone());
        }
    }
    Ok(())
}

/// Explicit binary experiment switches take precedence over presets and
/// saved advanced settings in diagnostic launches only.
pub fn diagnostic_memory_overrides(
    env: &mut Vec<(&'static str,String)>,
    value: impl Fn(&str)->Option<String>,
) {
    for key in [
        "SCARLETT_UPLOAD_AHEAD",
        "SCARLETT_STAGING_FENCE_REUSE",
        "SCARLETT_ORDERED_RETIREMENT",
        "SCARLETT_AHEAD_FENCE_REUSE",
        "SCARLETT_MIXED_STAGING_FENCE_REUSE",
        "SCARLETT_COMPACT_INPUT_WINDOWS",
        "SCARLETT_ADAPTIVE_SUBMIT",
        "SCARLETT_RETIREMENT_DEDUP",
    ] {
        if let Some(v) = value(key).filter(|v| v=="0" || v=="1") {
            crate::presets::set(env,key,v);
        }
    }
}

#[cfg(test)]
#[test]
fn diagnostic_memory_switches_override_saved_settings() {
    let mut env=vec![("SCARLETT_AHEAD_FENCE_REUSE","0".into()),
        ("SCARLETT_UPLOAD_AHEAD","1".into()),
        ("SCARLETT_ORDERED_RETIREMENT","1".into())];
    diagnostic_memory_overrides(&mut env, |key| match key {
        "SCARLETT_AHEAD_FENCE_REUSE" | "SCARLETT_MIXED_STAGING_FENCE_REUSE" |
        "SCARLETT_ADAPTIVE_SUBMIT" | "SCARLETT_COMPACT_INPUT_WINDOWS"=>Some("1".into()),
        "SCARLETT_UPLOAD_AHEAD"=>Some("0".into()),
        "SCARLETT_ORDERED_RETIREMENT"=>Some("invalid".into()),
        _=>None,
    });
    for key in ["SCARLETT_AHEAD_FENCE_REUSE","SCARLETT_MIXED_STAGING_FENCE_REUSE",
        "SCARLETT_ADAPTIVE_SUBMIT","SCARLETT_COMPACT_INPUT_WINDOWS","SCARLETT_ORDERED_RETIREMENT"] {
        assert!(enabled(&env,key));
        assert_eq!(env.iter().filter(|(k,_)|*k==key).count(),1);
    }
    assert!(env.iter().any(|(k,v)|*k=="SCARLETT_UPLOAD_AHEAD" && v=="0"));
}

/// Raw copy is intentionally diagnostic-only; never describe it as a safe fast path.
pub fn unsafe_copy_mode(value: Option<&str>) -> bool {
    matches!(value,Some("plain" | "none"))
}
pub fn unsafe_copy_enabled(env:&[(&str,String)])->bool {
    unsafe_copy_mode(env.iter().rev().find(|(k,_)|*k=="SCARLETT_COPY_MODE").map(|(_,v)|v.as_str()))
}
#[cfg(test)]
#[test]
fn unsafe_copy_warning_follows_effective_value() {
    let saved=Overrides::from([("SCARLETT_COPY_MODE".into(),"plain".into())]);
    let mut env=vec![("SCARLETT_COPY_MODE","0".into())];
    apply(&mut env,&saved,&Overrides::new()).unwrap();
    assert!(unsafe_copy_enabled(&env));
    apply(&mut env,&saved,&Overrides::from([("SCARLETT_COPY_MODE".into(),"0".into())])).unwrap();
    assert!(!unsafe_copy_enabled(&env));
    assert!(!unsafe_copy_enabled(&[]));
    for lang in [crate::i18n::Language::En,crate::i18n::Language::Ru] {
        for key in ["title","body","active","inactive","log"] {
            assert!(crate::i18n::catalog::lookup(lang,&format!("advanced.COPY_MODE.warning.{key}")).is_some());
        }
    }
}

pub fn enabled(env: &[(&str,String)], key: &str) -> bool {
    env.iter().any(|(k,v)|*k==key && v=="1")
}

pub fn profile_log(env: &mut Vec<(&'static str,String)>) {
    let mut level=env.iter().find(|(k,_)|*k=="SCARLETT_LOG").map(|(_,v)|v.clone()).unwrap_or_else(||"warn".into());
    for (key,targets) in [
        ("SCARLETT_CPU_PROFILE", &["scarlett_gpu::perf_window","scarlett_gpu::frametl"][..]),
        ("SCARLETT_GPU_PROFILE", &["scarlett_gpu::gpuprof"][..]),
        ("SCARLETT_CARD_SPANS", &["scarlett_gpu::host::spans"][..]),
        ("SCARLETT_DESCRIPTOR_CACHE_STATS", &["scarlett_gpu::copystat"][..]),
        ("SCARLETT_TEXTURE_PROFILE", &["scarlett_gpu::texture_profile"][..]),
        ("SCARLETT_COPYBACK_PROFILE", &["scarlett_gpu::shadow"][..]),
        ("SCARLETT_ADAPTIVE_SLEEP0", &["scarlett_hle::modules::waitlog"][..]),
    ] {
        if enabled(env,key) {
            for target in targets {
                // Replace an existing directive so an explicit warn cannot
                // override the profiling requested by the user.
                let prefix=format!("{target}=");
                let mut parts:Vec<_>=level.split(',').filter(|p|!p.starts_with(&prefix)).map(str::to_string).collect();
                parts.push(format!("{target}=info"));
                level=parts.join(",");
            }
        }
    }
    crate::presets::set(env,"SCARLETT_LOG",level);
}

/// Render Windows CRT argument boundaries for diagnostics, not shell execution.
fn quote_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.chars().any(|c| c.is_whitespace() || c == '"') { return arg.to_owned(); }
    let mut result = String::from("\"");
    let mut slashes = 0;
    for c in arg.chars() {
        if c == '\\' { slashes += 1; continue; }
        for _ in 0..(if c == '"' { slashes * 2 + 1 } else { slashes }) { result.push('\\'); }
        slashes = 0;
        result.push(c);
    }
    for _ in 0..slashes*2 { result.push('\\'); }
    result.push('"');
    result
}
pub fn command_line(cmd: &Command) -> String {
    std::iter::once(cmd.get_program()).chain(cmd.get_args()).map(|a| quote_arg(&a.to_string_lossy())).collect::<Vec<_>>().join(" ")
}

/// A reproducible process description; only explicit child environment
/// changes, not unrelated inherited credentials or environment variables.
pub fn manifest(cmd: &Command) -> serde_json::Value {
    let env:BTreeMap<String,Option<String>>=cmd.get_envs().map(|(k,v)|
        (k.to_string_lossy().into_owned(),v.map(|x|x.to_string_lossy().into_owned()))).collect();
    serde_json::json!({
        "schema":1,
        "command_line":command_line(cmd),
        "executable":cmd.get_program().to_string_lossy(),
        "arguments":cmd.get_args().map(|a|a.to_string_lossy().into_owned()).collect::<Vec<_>>(),
        "working_directory":cmd.get_current_dir().map(|p|p.to_string_lossy().into_owned()),
        "environment_overrides":env
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn catalog_unique_and_valid() {
        let mut keys=std::collections::BTreeSet::new();
        for s in OPTIONS { assert!(keys.insert(s.key)); assert!(!s.values.is_empty()); for v in s.values { assert_eq!(validate(s.key,v).unwrap(),s.key); } }
    }
    #[test] fn cli_wins_saved_and_preset() {
        let mut env=vec![("SCARLETT_COPYBACK_SCRATCH","0".into()),("SCARLETT_RELAY","2".into())];
        let saved=Overrides::from([("SCARLETT_COPYBACK_SCRATCH".into(),"1".into())]);
        let cli=cli_overrides(["--scarlett-env=SCARLETT_COPYBACK_SCRATCH=0".into(),"--scarlett-env=SCARLETT_RELAY=1".into()]).unwrap();
        apply(&mut env,&saved,&cli).unwrap();
        assert_eq!(env,vec![("SCARLETT_COPYBACK_SCRATCH","0".into()),("SCARLETT_RELAY","1".into())]);
    }
    #[test] fn rejects_unsafe_or_unknown() {
        for arg in ["--scarlett-env","--scarlett-env=PATH=x","--scarlett-env=SCARLETT_COPYBACK_SCRATCH=yes","--scarlett-env=SCARLETT_COPY_MODE=none","--scarlett-env=SCARLETT_RELAY=3"] {
            assert!(cli_overrides([arg.into()]).is_err(),"{arg}");
        }
    }
    #[test] fn profiling_and_manifest_include_real_values() {
        let mut env=vec![("SCARLETT_LOG","warn,scarlett_gpu::shadow=warn".into()),("SCARLETT_COPYBACK_PROFILE","1".into())];
        profile_log(&mut env);
        let mut cmd=Command::new("scarlett.exe");
        cmd.arg("run").arg("game with spaces.exe").env_remove("SCARLETT_FPS_CONTROL_FILE");
        for (k,v) in &env {crate::runtime::set_switch(&mut cmd,k,v);}
        let m=manifest(&cmd);
        assert_eq!(m["arguments"][1],"game with spaces.exe");
        assert_eq!(m["environment_overrides"]["SCARLETT_COPYBACK_PROFILE"],"1");
        assert_eq!(m["environment_overrides"]["VICTORY_COPYBACK_PROFILE"],"1");
        assert_eq!(m["environment_overrides"]["SCARLETT_LOG"],"warn,scarlett_gpu::shadow=info");
        assert!(m["environment_overrides"]["SCARLETT_FPS_CONTROL_FILE"].is_null());
    }
    #[test] fn runtime_recognizes_catalog() {
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/crates");
        if !root.is_dir() {
            eprintln!("Skipping engine-source catalog cross-check: no sibling engine checkout");
            return;
        }
        fn scan(p:&std::path::Path,s:&mut String) {
            for e in std::fs::read_dir(p).unwrap().flatten() {
                let p=e.path();
                if p.is_dir() {scan(&p,s);} else if p.extension().is_some_and(|x|x=="rs") {s.push_str(&std::fs::read_to_string(p).unwrap_or_default());}
            }
        }
        let mut sources=String::new();scan(&root,&mut sources);
        for x in OPTIONS {assert!(sources.contains(x.key),"missing {}",x.key);}
    }
}

#[cfg(test)]
#[test]
fn command_line_quotes_and_new_brand_alias() {
    let mut cmd=Command::new(r"C:\Program Files\Sunward\scarlett.exe");
    cmd.args(["run",r"C:\Game Files\game.exe","",r"C:\with space\",r#"a"b"#]);
    assert_eq!(command_line(&cmd),r#""C:\Program Files\Sunward\scarlett.exe" run "C:\Game Files\game.exe" "" "C:\with space\\" "a\"b""#);
    let args = ["--scarlett-env=SCARLETT_RELAY=1".into(),"--sunward-env=SCARLETT_RELAY=2".into()];
    assert_eq!(cli_overrides(args).unwrap()["SCARLETT_RELAY"],"2");
    assert!(cli_overrides(["--sunward-env".into()]).is_err());
}
