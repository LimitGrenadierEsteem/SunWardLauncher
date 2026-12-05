//! Runtime features added on 2026-11-24/25 (full textures, HDR, PlayStation pads, rumble, keyboard
//! hints, frame cap, upscaler and frame generation): the launcher's settings for them, the
//! environment variables they set and the `scarlett.toml` keys they write. A setting at its
//! default sets only explicit panel visibility and input-profile values so saved choices win.
use serde::{Deserialize, Serialize};
use std::path::Path;

/// A saved device choice. Old settings without a choice use the PC profile.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum InputProfile {
    #[default]
    Pc,
    Xbox,
    Playstation,
    #[serde(other)]
    Auto,
}

impl InputProfile {
    pub const ALL: [Self; 4] = [Self::Pc, Self::Xbox, Self::Playstation, Self::Auto];

    pub fn value(self) -> &'static str {
        match self {
            Self::Pc => "pc",
            Self::Xbox => "xbox",
            Self::Playstation => "playstation",
            Self::Auto => "auto",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Tuning {
    pub input_profile: InputProfile,
    pub full_textures: bool,
    pub hdr: bool,
    pub pad_ps: bool,
    pub rumble: bool,
    pub rumble_strength: f32,
    /// "off", "auto" or "always".
    pub kbm_hints: String,
    /// 0 = no cap (the runtime's own pacing), else 30 or 60.
    pub frame_cap: u32,
    /// "" = the runtime's default, else "title", "stretch" or "fsr".
    pub upscaler: String,
    /// native | quality | balanced | performance | ultra
    pub quality: String,
    pub sharpness: f32,
    pub framegen: bool,
    /// Adds `scarlett_gpu::host=info` to the log level so the run log has frame times
    /// (the performance readout). Off keeps the log at play.ps1's `warn`.
    pub perf_log: bool,
    /// the title's own ray-traced indirect light (SCARLETT_BVH_BUILDER=1). Lit
    /// interiors, about a third slower.
    pub ray_tracing: bool,
    /// Top-right World-engine stats (SCARLETT_PANEL=1); F1 shows and hides the panel.
    pub overlay: bool,
    /// PC uses F2 to capture/release mouse-look; controller profiles retain click capture
    /// (SCARLETT_MOUSE_LOOK: 0 is off, else the sensitivity; the engine's default is 1).
    pub mouse_look: bool,
    pub mouse_sensitivity: f32,
    /// The game runs below normal priority so the desktop stays responsive while it plays.
    pub friendly: bool,
    /// Leaves two logical cores to the desktop while the game plays (PCs with 6 or more).
    pub free_cores: bool,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            input_profile: InputProfile::Pc,
            full_textures: false,
            hdr: false,
            pad_ps: false,
            rumble: true,
            rumble_strength: 1.0,
            kbm_hints: "auto".into(),
            frame_cap: 0,
            upscaler: String::new(),
            quality: "quality".into(),
            sharpness: 0.2,
            framegen: false,
            perf_log: false,
            ray_tracing: false,
            overlay: true,
            mouse_look: true,
            mouse_sensitivity: 1.0,
            friendly: true,
            free_cores: true,
        }
    }
}

pub const HINTS: [&str; 3] = ["off", "auto", "always"];
pub const UPSCALERS: [&str; 4] = ["", "title", "stretch", "fsr"];
pub const QUALITIES: [&str; 5] = ["native", "quality", "balanced", "performance", "ultra"];
pub const CAPS: [u32; 3] = [0, 30, 60];

/// Every key the launcher owns in `scarlett.toml`, including the ones it writes only in some
/// states. [`merge_toml`] drops the managed keys it is not asked to write, so turning a feature
/// back off cannot leave its old value in the file for a runtime that reads these sections.
pub const MANAGED: [(&str, &str); 10] = [
    ("display", "hdr"),
    ("game", "rumble"),
    ("game", "rumble_strength"),
    ("game", "kbm_hints"),
    ("pace", "pace"),
    ("pace", "fps"),
    ("upscale", "upscaler"),
    ("upscale", "quality"),
    ("upscale", "sharpness"),
    ("upscale", "framegen"),
];

/// FidelityFX DLLs the runtime loads for FSR (either the loader or an MIT-built API DLL).
pub const FSR_DLLS: [&str; 2] = ["amd_fidelityfx_loader_dx12.dll", "amd_fidelityfx_dx12.dll"];

/// Keep availability consistent with the engine: require the complete PC stack.
pub fn fsr_available(_runtime_dir: &Path, game_dir: &Path) -> bool {
    let pc = game_dir.join("libraries");
    ["PcFidelityFX.dll", "amd_fidelityfx_loader_dx12.dll", "amd_fidelityfx_upscaler_dx12.dll"]
        .iter().all(|file| pc.join(file).is_file())
}

fn num(x: f32) -> String {
    let s = format!("{x:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.contains('.') { s.to_string() } else { format!("{s}.0") }
}

impl Tuning {
    /// Environment variables for changed settings and the explicit panel visibility. `fsr` says
    /// whether the FidelityFX DLL is present (FSR and frame generation need it).
    pub fn env(&self, fsr: bool) -> Vec<(&'static str, String)> {
        let d = Tuning::default();
        let mut v = Vec::new();
        if self.full_textures {
            v.push(("SCARLETT_TEXTURES", "full".to_string()));
        }
        if self.hdr {
            v.push(("SCARLETT_HDR", "1".to_string()));
        }
        if !self.rumble {
            v.push(("SCARLETT_RUMBLE", "0".to_string()));
        } else if (self.rumble_strength - d.rumble_strength).abs() > 0.001 {
            v.push(("SCARLETT_RUMBLE_STRENGTH", num(self.rumble_strength)));
        }
        if self.kbm_hints != d.kbm_hints {
            v.push(("SCARLETT_KBM_HINTS", self.kbm_hints.clone()));
        }
        if self.frame_cap > 0 {
            v.push(("SCARLETT_PACE", "1".to_string()));
            v.push(("SCARLETT_PACE_FPS", self.frame_cap.to_string()));
        }
        if !self.upscaler.is_empty() && (self.upscaler != "fsr" || fsr) {
            v.push(("SCARLETT_UPSCALER", self.upscaler.clone()));
            if self.upscaler == "fsr" {
                v.push(("SCARLETT_UPSCALE_QUALITY", self.quality.clone()));
                v.push(("SCARLETT_UPSCALE_SHARPNESS", num(self.sharpness)));
                v.push(("SCARLETT_FRAMEGEN", if self.framegen { "1" } else { "0" }.to_string()));
            }
        }
        let ray = if self.ray_tracing { "1" } else { "0" };
        v.push(("SCARLETT_RAY_TRACING", ray.to_string()));
        v.push(("SCARLETT_BVH_BUILDER", ray.to_string()));
        v.push(("SCARLETT_PANEL", if self.overlay { "1" } else { "0" }.to_string()));
        v.extend(self.input_env());
        v
    }

    /// Explicit values prevent a previous profile or inherited process settings
    /// from changing the selected controls on the next launch.
    pub fn input_env(&self) -> Vec<(&'static str, String)> {
        let pc = self.input_profile == InputProfile::Pc;
        let sensitivity = if self.mouse_sensitivity.is_finite() {
            self.mouse_sensitivity.clamp(0.1, 10.0)
        } else {
            1.0
        };
        vec![
            ("SCARLETT_INPUT_PROFILE", self.input_profile.value().into()),
            ("SCARLETT_KBM", if pc { "1" } else { "0" }.into()),
            ("SCARLETT_PC_NATIVE_INPUT", if pc { "on" } else { "off" }.into()),
            ("SCARLETT_PC_NATIVE_SUBSCRIBE", if pc { "on" } else { "off" }.into()),
            ("SCARLETT_PC_NATIVE_BINDINGS", if pc { "on" } else { "off" }.into()),
            ("SCARLETT_PC_UI_NATIVE", if pc { "on" } else { "off" }.into()),
            ("SCARLETT_PC_PROMPTS", if pc { "on" } else { "off" }.into()),
            ("SCARLETT_PC_UI", "off".into()),
            ("SCARLETT_PAD_PS", if matches!(self.input_profile, InputProfile::Playstation | InputProfile::Auto) { "1" } else { "0" }.into()),
            ("SCARLETT_MOUSE_LOOK", if self.mouse_look { num(sensitivity) } else { "0".into() }),
            ("SCARLETT_MOUSE_SENS", num(sensitivity)),
        ]
    }

    /// `(section, key, TOML value)` for `scarlett.toml`. Managed keys not returned here are
    /// removed by [`merge_toml`], so a setting turned back to its default is reset in the file too.
    pub fn toml_keys(&self, fsr: bool) -> Vec<(&'static str, &'static str, String)> {
        let q = |s: &str| format!("\"{s}\"");
        let mut v = vec![
            ("display", "hdr", self.hdr.to_string()),
            ("game", "rumble", self.rumble.to_string()),
            ("game", "rumble_strength", num(self.rumble_strength)),
            ("game", "kbm_hints", q(&self.kbm_hints)),
            ("pace", "pace", (self.frame_cap > 0).to_string()),
        ];
        if self.frame_cap > 0 {
            v.push(("pace", "fps", self.frame_cap.to_string()));
        }
        if !self.upscaler.is_empty() && (self.upscaler != "fsr" || fsr) {
            v.push(("upscale", "upscaler", q(&self.upscaler)));
            v.push(("upscale", "quality", q(&self.quality)));
            v.push(("upscale", "sharpness", num(self.sharpness)));
            v.push(("upscale", "framegen", (self.framegen && fsr).to_string()));
        }
        v
    }
}

/// Sets `keys` in TOML `text`, keeping every other line (comments, `[controls]`, what the F1
/// overlay saved). A key is replaced in its section, or added at the section's end; a missing
/// section is appended.
pub fn merge_toml(text: &str, keys: &[(&str, &str, String)]) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let header = |l: &str| {
        let t = l.trim();
        (t.starts_with('[') && !t.starts_with("[[")).then(|| t.trim_start_matches('[').split(']').next().unwrap_or("").trim().to_string())
    };
    // A managed key that is absent from `keys` has been turned off (or its DLL is gone): remove
    // it rather than leaving a stale value the UI no longer shows. Everything else is kept.
    let wanted: Vec<(&str, &str)> = keys.iter().map(|(s, k, _)| (*s, *k)).collect();
    let mut kept: Vec<(String, String)> = Vec::new();
    let mut section = String::new();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].trim_start().starts_with("[[") {
            section.clear(); // an array of tables is not a section this launcher manages
        } else if let Some(s) = header(&lines[i]) {
            section = s;
        } else if let Some(k) = lines[i].trim_start().split('=').next() {
            let k = k.trim().trim_matches(['"', '\'']).to_string();
            if MANAGED.iter().any(|(s, m)| *s == section.as_str() && *m == k.as_str()) {
                // Keep the first line of a key that is still managed; drop the rest, and every
                // line of one that has been turned off.
                let keep = wanted.iter().any(|(s, w)| *s == section.as_str() && *w == k.as_str())
                    && !kept.iter().any(|(s, w)| s == &section && w == &k);
                if keep {
                    kept.push((section.clone(), k));
                } else {
                    lines.remove(i);
                    continue;
                }
            }
        }
        i += 1;
    }
    for (section, key, value) in keys {
        let start = lines.iter().position(|l| header(l).as_deref() == Some(*section));
        let line = format!("{key} = {value}");
        match start {
            Some(s) => {
                let end = lines[s + 1..].iter().position(|l| header(l).is_some()).map_or(lines.len(), |e| s + 1 + e);
                let hit = (s + 1..end).find(|&i| {
                    let t = lines[i].trim_start();
                    t.split('=').next().is_some_and(|k| k.trim() == *key) && t.contains('=')
                });
                match hit {
                    Some(i) => lines[i] = line,
                    None => {
                        // after the section's last non-blank line
                        let mut at = end;
                        while at > s + 1 && lines[at - 1].trim().is_empty() {
                            at -= 1;
                        }
                        lines.insert(at, line);
                    }
                }
            }
            None => {
                if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    lines.push(String::new());
                }
                lines.push(format!("[{section}]"));
                lines.push(line);
            }
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Writes the managed keys into `path` (created when missing).
pub fn write_toml(path: &Path, keys: &[(&str, &str, String)]) -> std::io::Result<()> {
    let old = std::fs::read_to_string(path).unwrap_or_else(|_| "# Written by the ScarlettPort launcher (Settings, Features). Other lines are kept.\n".into());
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path, merge_toml(&old, keys))
}

#[cfg(test)]
mod tests {
    #[test]
    fn fsr_found_in_the_game_folder() {
        let base = std::env::temp_dir().join(format!("sp-fsr-{}", std::process::id()));
        let (rt, game) = (base.join("rt"), base.join("game"));
        std::fs::create_dir_all(&rt).unwrap();
        std::fs::create_dir_all(&game).unwrap();
        assert!(!super::fsr_available(&rt, &game));
        std::fs::write(game.join("amd_fidelityfx_upscaler_xbox.dll"), b"x").unwrap();
        assert!(!super::fsr_available(&rt, &game));
        let organized = game.join("libraries/xbox");
        std::fs::create_dir_all(&organized).unwrap();
        assert!(!super::fsr_available(&rt, &game));
        std::fs::write(organized.join("amd_fidelityfx_upscaler_xbox.dll"), b"x").unwrap();
        assert!(!super::fsr_available(&rt, &game));
        std::fs::write(organized.join("amd_fidelityfx_loader_xbox.dll"), b"x").unwrap();
        assert!(!super::fsr_available(&rt, &game));
        std::fs::remove_file(organized.join("amd_fidelityfx_loader_xbox.dll")).unwrap();
        let pc = game.join("libraries");
        std::fs::write(pc.join("amd_fidelityfx_loader_dx12.dll"), b"x").unwrap();
        std::fs::write(pc.join("amd_fidelityfx_upscaler_dx12.dll"), b"x").unwrap();
        assert!(!super::fsr_available(&rt, &game));
        std::fs::write(pc.join("PcFidelityFX.dll"), b"x").unwrap();
        assert!(super::fsr_available(&rt, &game));
        let _ = std::fs::remove_dir_all(&base);
    }

    use super::*;

    #[test]
    fn defaults_show_the_panel() {
        let mut expected = vec![("SCARLETT_RAY_TRACING", "0".to_string()), ("SCARLETT_BVH_BUILDER", "0".to_string()), ("SCARLETT_PANEL", "1".to_string())];
        expected.extend(Tuning::default().input_env());
        assert_eq!(Tuning::default().env(true), expected);
    }

    #[test]
    fn env_mapping() {
        let t = Tuning { input_profile: InputProfile::Playstation, full_textures: true, hdr: true, pad_ps: true, rumble_strength: 1.5, kbm_hints: "off".into(), frame_cap: 30, upscaler: "fsr".into(), framegen: true, ..Tuning::default() };
        let e = t.env(true);
        let get = |k: &str| e.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("SCARLETT_TEXTURES"), Some("full"));
        assert_eq!(get("SCARLETT_HDR"), Some("1"));
        assert_eq!(get("SCARLETT_PAD_PS"), Some("1"));
        assert_eq!(get("SCARLETT_RUMBLE_STRENGTH"), Some("1.5"));
        assert_eq!(get("SCARLETT_KBM_HINTS"), Some("off"));
        assert_eq!(get("SCARLETT_PACE_FPS"), Some("30"));
        assert_eq!(get("SCARLETT_UPSCALER"), Some("fsr"));
        assert_eq!(get("SCARLETT_FRAMEGEN"), Some("1"));
        // without the DLL, FSR is not asked for
        assert!(t.env(false).iter().all(|(k, _)| !k.starts_with("SCARLETT_UPSCAL") && *k != "SCARLETT_FRAMEGEN"));
        let off = Tuning { rumble: false, ..Tuning::default() };
        let mut expected = vec![("SCARLETT_RUMBLE", "0".to_string()), ("SCARLETT_RAY_TRACING", "0".to_string()), ("SCARLETT_BVH_BUILDER", "0".to_string()), ("SCARLETT_PANEL", "1".to_string())];
        expected.extend(off.input_env());
        assert_eq!(off.env(false), expected);
    }

    #[test]
    fn new_engine_switches() {
        let t = Tuning { ray_tracing: true, overlay: true, ..Tuning::default() };
        let e = t.env(false);
        let get = |k: &str| e.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("SCARLETT_BVH_BUILDER"), Some("1"));
        assert_eq!(get("SCARLETT_PANEL"), Some("1"));
        assert_eq!(get("SCARLETT_RAY_TRACING"), Some("1"));
        assert_eq!(e.len(), 3 + t.input_env().len());
        // Missing visibility uses the new default; an explicit saved off remains off.
        let old: Tuning = serde_json::from_str(r#"{"hdr": true}"#).unwrap();
        assert!(old.hdr && !old.ray_tracing && old.overlay);
        let off: Tuning = serde_json::from_str(r#"{"overlay": false}"#).unwrap();
        assert!(!off.overlay);
        let mut expected = vec![("SCARLETT_RAY_TRACING", "0".to_string()), ("SCARLETT_BVH_BUILDER", "0".to_string()), ("SCARLETT_PANEL", "0".to_string())];
        expected.extend(off.input_env());
        assert_eq!(off.env(false), expected);
    }

    #[test]
    fn input_profiles_roundtrip_and_override_legacy_switches() {
        let old: Tuning = serde_json::from_str(r#"{"mouse_sensitivity": 2.0, "pad_ps": true}"#).unwrap();
        assert_eq!(old.input_profile, InputProfile::Pc);
        for profile in InputProfile::ALL {
            let t = Tuning { input_profile: profile, pad_ps: true, mouse_sensitivity: 1.5, ..Tuning::default() };
            let restored: Tuning = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
            assert_eq!(restored.input_profile, profile);
            let env = restored.env(false);
            let get = |k| env.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
            assert_eq!(get("SCARLETT_INPUT_PROFILE"), Some(profile.value()));
            assert_eq!(get("SCARLETT_KBM"), Some(if profile == InputProfile::Pc { "1" } else { "0" }));
            assert_eq!(get("SCARLETT_PC_NATIVE_INPUT"), Some(if profile == InputProfile::Pc { "on" } else { "off" }));
            assert_eq!(get("SCARLETT_PC_NATIVE_SUBSCRIBE"), Some(if profile == InputProfile::Pc { "on" } else { "off" }));
            assert_eq!(get("SCARLETT_PC_NATIVE_BINDINGS"), Some(if profile == InputProfile::Pc { "on" } else { "off" }));
            let expected_native_ui = if profile == InputProfile::Pc { "on" } else { "off" };
            assert_eq!(get("SCARLETT_PC_UI_NATIVE"), Some(expected_native_ui));
            // The launch path uses set_switch to overwrite both current and legacy
            // spellings, even when a previous profile left the opposite value.
            let mut command = std::process::Command::new("scarlett.exe");
            for key in ["SCARLETT_PC_UI_NATIVE", "VICTORY_PC_UI_NATIVE"] {
                command.env(key, if profile == InputProfile::Pc { "off" } else { "on" });
            }
            for (key, value) in &env {
                crate::runtime::set_switch(&mut command, key, value);
            }
            for key in ["SCARLETT_PC_UI_NATIVE", "VICTORY_PC_UI_NATIVE"] {
                let value = command.get_envs()
                    .find(|(name, _)| *name == std::ffi::OsStr::new(key))
                    .and_then(|(_, value)| value)
                    .and_then(|value| value.to_str());
                assert_eq!(value, Some(expected_native_ui), "{profile:?}: {key}");
            }
            assert_eq!(get("SCARLETT_PC_PROMPTS"), Some(if profile == InputProfile::Pc { "on" } else { "off" }));
            assert_eq!(get("SCARLETT_PC_UI"), Some("off"));
            assert_eq!(get("SCARLETT_PAD_PS"), Some(if matches!(profile, InputProfile::Auto | InputProfile::Playstation) { "1" } else { "0" }));
            assert_eq!(get("SCARLETT_MOUSE_LOOK"), Some("1.5"));
            assert_eq!(get("SCARLETT_MOUSE_SENS"), Some("1.5"));
            let keys: std::collections::HashSet<_> = env.iter().map(|(k, _)| k).collect();
            assert_eq!(keys.len(), env.len());
        }
        let off = Tuning { mouse_look: false, mouse_sensitivity: f32::NAN, ..Tuning::default() };
        let env = off.input_env();
        assert!(env.contains(&("SCARLETT_MOUSE_LOOK", "0".into())));
        assert!(env.contains(&("SCARLETT_MOUSE_SENS", "1.0".into())));
        let unknown: Tuning = serde_json::from_str(r#"{"input_profile":"future-device"}"#).unwrap();
        assert_eq!(unknown.input_profile, InputProfile::Auto);
    }

    #[test]
    fn toml_merge_keeps_other_lines() {
        let text = "[paths]\ngame_dir = 'D:\\g'\n\n[controls]\nmouse_sensitivity = 2.0\n\n[game]\nrumble = true\n";
        let keys = Tuning { rumble: false, frame_cap: 60, ..Tuning::default() }.toml_keys(false);
        let out = merge_toml(text, &keys);
        assert!(out.contains("game_dir = 'D:\\g'"));
        assert!(out.contains("mouse_sensitivity = 2.0"));
        assert!(out.contains("rumble = false"));
        assert!(!out.contains("rumble = true"));
        assert!(out.contains("[pace]\npace = true\nfps = 60"));
        assert!(out.contains("[display]\nhdr = false"));
        // idempotent
        assert_eq!(merge_toml(&out, &keys), out);
    }

    #[test]
    fn toml_merge_removes_keys_when_a_feature_is_turned_off() {
        let text = "[paths]\ngame_dir = 'D:\\g'\n\n[controls]\nmouse_sensitivity = 2.0\n";
        let on = Tuning { frame_cap: 60, upscaler: "fsr".into(), framegen: true, ..Tuning::default() }.toml_keys(true);
        let enabled = merge_toml(text, &on);
        assert!(enabled.contains("[upscale]\nupscaler = \"fsr\"\nquality = \"quality\"\nsharpness = 0.2\nframegen = true"));
        assert!(enabled.contains("[pace]\npace = true\nfps = 60"));

        let off = Tuning::default().toml_keys(true);
        let disabled = merge_toml(&enabled, &off);
        for key in ["upscaler", "quality", "sharpness", "framegen"] {
            assert!(!disabled.contains(&format!("{key} =")), "{key} was left behind:\n{disabled}");
        }
        assert!(!disabled.contains("fps ="), "pace.fps was left behind:\n{disabled}");
        assert!(disabled.contains("pace = false"));
        assert!(disabled.contains("game_dir = 'D:\\g'"));
        assert!(disabled.contains("mouse_sensitivity = 2.0"));
        // no stale keys to remove on a second pass
        assert_eq!(merge_toml(&disabled, &off), disabled);
    }

    #[test]
    fn toml_merge_removes_fsr_keys_when_the_dll_is_gone() {
        let on = Tuning { upscaler: "fsr".into(), ..Tuning::default() }.toml_keys(true);
        let enabled = merge_toml("[game]\nrumble = true\n", &on);
        // The launcher stops asking for FSR without the DLL; its old settings must go too.
        let without_dll = Tuning { upscaler: "fsr".into(), ..Tuning::default() }.toml_keys(false);
        let disabled = merge_toml(&enabled, &without_dll);
        assert!(!disabled.contains("upscaler ="));
        assert!(!disabled.contains("framegen ="));
        assert!(disabled.contains("rumble = true"));
    }

    #[test]
    fn toml_merge_is_section_scoped_and_deduplicates() {
        // `[controls] fps` is not the launcher's `pace.fps`; it must survive. A stale quoted
        // key and duplicate lines of a managed key must not survive.
        let text = "[pace]\npace = true # a comment\nfps = 30\n\"fps\" = 60\n\n[controls]\nfps = 30\n";
        let off = Tuning::default().toml_keys(true);
        let out = merge_toml(text, &off);
        let pace = out.split("[pace]\n").nth(1).unwrap().split("\n[").next().unwrap();
        assert!(pace.contains("pace = false"));
        assert!(!pace.contains("fps"), "{pace}");
        assert!(out.contains("[controls]\nfps = 30"));
        assert_eq!(merge_toml(&out, &off), out);

        let on = Tuning { frame_cap: 60, ..Tuning::default() }.toml_keys(true);
        let deduped = merge_toml("[pace]\nfps = 30\nfps = 45\nfps = 60\n", &on);
        assert_eq!(deduped.matches("fps = ").count(), 1, "{deduped}");
        assert!(deduped.contains("fps = 60"));
    }
}
