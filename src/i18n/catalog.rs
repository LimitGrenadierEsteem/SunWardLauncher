//! Embedded interface catalogs, independent of runtime/CLI identifiers.
use super::Language;
use std::{collections::BTreeMap, sync::{OnceLock, atomic::{AtomicU8, Ordering}}};
type Catalog = BTreeMap<String, String>;
static EN: OnceLock<Catalog> = OnceLock::new();
static RU: OnceLock<Catalog> = OnceLock::new();
static FR: OnceLock<Catalog> = OnceLock::new();
static ES: OnceLock<Catalog> = OnceLock::new();
static CURRENT: AtomicU8 = AtomicU8::new(0);
fn english() -> &'static Catalog {
    EN.get_or_init(|| serde_json::from_str(include_str!("../../locales/en.json")).expect("valid embedded English catalog"))
}
fn catalog(language: Language) -> &'static Catalog {
    match language {
        Language::En => english(),
        Language::Fr => FR.get_or_init(|| serde_json::from_str(include_str!("../../locales/fr.json")).expect("valid French catalog")),
        Language::Es => ES.get_or_init(|| serde_json::from_str(include_str!("../../locales/es.json")).expect("valid Spanish catalog")),
        Language::Ru => RU.get_or_init(|| serde_json::from_str(include_str!("../../locales/ru.json")).expect("valid embedded Russian catalog")),
    }
}
pub fn set_language(language: Language) {
    CURRENT.store(match language { Language::En => 0, Language::Ru => 1, Language::Fr => 2, Language::Es => 3 }, Ordering::Relaxed);
    crate::tray::set_menu_labels(
        lookup(language,"Open launcher").unwrap_or("Open launcher"),
        lookup(language,"Exit launcher and stop game").unwrap_or("Exit launcher and stop game"));
}
pub fn language() -> Language {
    match CURRENT.load(Ordering::Relaxed) { 1 => Language::Ru, 2 => Language::Fr, 3 => Language::Es, _ => Language::En }
}
/// Exact-language lookup for auditing catalog completeness.
pub fn lookup(language: Language,key:&str)->Option<&'static str> {
    catalog(language).get(key).map(String::as_str)
}
pub fn for_language(language: Language, key: &str) -> &str {
    catalog(language).get(key).or_else(|| english().get(key)).map(String::as_str).unwrap_or(key)
}
pub fn tr(key: &str) -> &str { for_language(language(), key) }
pub fn display(value: impl ToString) -> String {
    let value = value.to_string();
    tr(&value).to_owned()
}
pub fn format_for(language: Language, key: &str, args: &[(&str, &str)]) -> String {
    let template = for_language(language, key);
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        let Some(end) = tail.find('}') else { out.push_str(&rest[start..]); return out; };
        let name = &tail[..end];
        if let Some((_, value)) = args.iter().find(|(arg, _)| *arg == name) {
            out.push_str(value);
        } else {
            out.push_str(&rest[start..start + end + 2]);
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}
pub fn message(key: &str, args: &[(&str, &str)]) -> String { format_for(language(), key, args) }

#[cfg(test)]
mod tests {
    use super::*;
    fn placeholders(s: &str) -> Vec<&str> {
        let mut rest = s;
        let mut names = Vec::new();
        while let Some(start) = rest.find('{') {
            let tail = &rest[start + 1..];
            let Some(end) = tail.find('}') else { panic!("unclosed placeholder in {s}"); };
            names.push(&tail[..end]);
            rest = &tail[end + 1..];
        }
        names.sort_unstable();
        names
    }
    #[test]
    fn catalogs_have_equal_keys_nonempty_values_and_placeholders() {
        let en = catalog(Language::En);
        for lang in Language::ALL {
            let translated_catalog = catalog(lang);
            assert_eq!(en.len(), translated_catalog.len(), "{lang:?}");
            for (key, value) in en {
                let translated = translated_catalog.get(key).expect(key);
                assert!(!value.trim().is_empty() && !translated.trim().is_empty(), "{lang:?}: {key}");
                assert_eq!(placeholders(value), placeholders(translated), "{lang:?}: {key}");
            }
        }
    }
    #[test]
    fn fallback_and_named_interpolation() {
        assert_eq!(for_language(Language::Ru, "Settings"), "Настройки");
        assert_eq!(for_language(Language::En, "Settings"), "Settings");
        assert_eq!(for_language(Language::Ru, "unknown.identifier"), "unknown.identifier");
        assert_eq!(format_for(Language::Ru, "setup.folder", &[("file", "a{version}.exe")]), "Выберите папку с файлом a{version}.exe.");
    }
}

#[cfg(test)]
#[test]
fn unknown_language_falls_back_without_invalidating_config() {
    assert_eq!(serde_json::from_str::<Language>("\"unknown\"").unwrap(), Language::En);
    let cfg: crate::Config = serde_json::from_str(r#"{"language":"unknown","game_path":"C:/game"}"#).unwrap();
    assert_eq!(cfg.language, Language::En);
    assert_eq!(cfg.game_path, "C:/game");
}

#[cfg(test)]
#[test]
fn french_and_spanish_locale_roundtrip() {
    for (lang, code, label) in [(Language::Fr,"fr","Paramètres"), (Language::Es,"es","Ajustes")] {
        assert_eq!(serde_json::to_string(&lang).unwrap(), format!("\"{code}\""));
        assert_eq!(serde_json::from_str::<Language>(&format!("\"{code}\"")).unwrap(), lang);
        assert_eq!(for_language(lang, "Settings"), label);
        assert_eq!(for_language(lang, "unknown.identifier"), "unknown.identifier");
        assert!(format_for(lang,"setup.folder", &[("file","GTA VI.exe")]).contains("GTA VI.exe"));
    }
}
