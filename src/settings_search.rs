//! Search index for settings destinations; no duplicated configuration values.
use crate::i18n::{catalog, Language};
use std::sync::{Arc, OnceLock};

pub struct Entry {
    pub tab: usize,
    pub title: &'static str,
    pub detail: &'static str,
    pub keywords: &'static str,
}
macro_rules! item {
    ($t:expr,$n:expr,$d:expr,$k:expr) => {
        Entry {
            tab: $t,
            title: $n,
            detail: $d,
            keywords: $k,
        }
    };
}
pub const ENTRIES: &[Entry] = &[
    item!(0,"Engine","Select the installed runtime.","world classic pc native engine"),
    item!(0,"Game folder / saves","Verify game files or manage save backups.","directory path backup save files recent history недавние папки история"),
    item!(0,"Fallback lighting / debug view","Experimental local-runtime options.","light debug render"),
    item!(1,"Window mode / resolution","Choose output window and display resolution.","fullscreen borderless window resolution monitor pixels"),
    item!(1,"Frame rate limit / VSync","Set display timing and synchronization.","fps refresh hz tearing vsync latency frame"),
    item!(1,"Monitor","Select the output display.","screen primary monitor"),
    item!(2,"Auto-advance menus / skip slow shaders","Control startup automation and shader preparation.","menu shader compilation timeout"),
    item!(2,"Cache location","Set the shader cache directory.","cache disk storage folder ssd"),
    item!(2,"Updates / Discord / tray","Launcher behavior and notifications.","github update discord hide tray"),
    item!(2,"language.title","language.description","language locale translation i18n localization russian русский язык локализация"),
    item!(2,"Reduced motion","Disable decorative interface transitions.","accessibility animation motion sliding effects"),
    item!(2,"Hardware report","Prepare a diagnostic report.","logs hardware issue report"),
    item!(3,"About Sunward PC","Version, project links and attribution.","about license copyright version repository"),
    item!(4,"Runtime selection","Choose bundled or local runtime executable.","engine local bundled exe build"),
    item!(4,"Presets","Choose stable, experimental or custom settings.","stable look experimental custom preset пресет визуальные"),
    item!(4,"Advanced launch configuration","Copy-back, memory, descriptors and profiling overrides.","scarlett env copyback scratch relay fingerprint texture dirty tiles advanced расширенная конфигурация запуска память"),
    item!(5,"Performance overlay / readout","Show or log frame times and memory statistics.","fps telemetry stats performance overlay"),
    item!(5,"Ray tracing / full textures / HDR","Control lighting, texture detail and dynamic range.","rt ray tracing texture vram hdr lighting"),
    item!(5,"Input profile / keyboard / mouse","Choose PC, Xbox, PlayStation or automatic controls.","computer pc input profile controller gamepad pad rumble mouse sensitivity keyboard menu pointer"),
    item!(5,"CPU responsiveness / frame cap","Control CPU priority, core allocation and frame pacing.","cpu cores fps frame pacing"),
    item!(5,"Upscaler / FSR quality / sharpness","Adjust image scaling and sharpening.","fsr upscaling quality sharpness resolution"),
    item!(5,"Frame generation","Configure interpolated frames when supported.","framegen fsr interpolation fps latency"),
];

type SearchFields = [String; 5];

/// Each built-in language has immutable translations, so normalize its index once.
fn search_index(language: Language) -> &'static [SearchFields] {
    static EN: OnceLock<Vec<SearchFields>> = OnceLock::new();
    static RU: OnceLock<Vec<SearchFields>> = OnceLock::new();
    static FR: OnceLock<Vec<SearchFields>> = OnceLock::new();
    static ES: OnceLock<Vec<SearchFields>> = OnceLock::new();
    let index = match language {
        Language::En => &EN,
        Language::Ru => &RU,
        Language::Fr => &FR,
        Language::Es => &ES,
    };
    index.get_or_init(|| {
        ENTRIES
            .iter()
            .map(|entry| {
                [
                    entry.title,
                    entry.detail,
                    entry.keywords,
                    catalog::for_language(language, entry.title),
                    catalog::for_language(language, entry.detail),
                ]
                .map(str::to_lowercase)
            })
            .collect()
    })
}

/// Retain the current results between UI frames. The owned snapshot lets callers
/// navigate or edit the query while rendering without borrowing launcher state.
#[derive(Clone, Default)]
pub struct SearchCache {
    query: String,
    language: Option<Language>,
    results: Arc<[usize]>,
}

impl SearchCache {
    /// Return indices into `ENTRIES`, in its original order. Unchanged queries
    /// reuse the same allocation; a language change always invalidates results.
    pub fn results(&mut self, query: &str, language: Language) -> Arc<[usize]> {
        if self.language != Some(language) || self.query != query {
            self.query.clear();
            self.query.push_str(query);
            self.language = Some(language);
            let normalized = query.to_lowercase();
            let words: Vec<_> = normalized.split_whitespace().collect();
            self.results = if words.is_empty() {
                Arc::default()
            } else {
                search_index(language)
                    .iter()
                    .enumerate()
                    .filter(|(_, fields)| {
                        words
                            .iter()
                            .all(|word| fields.iter().any(|field| field.contains(*word)))
                    })
                    .map(|(index, _)| index)
                    .collect()
            };
        }
        Arc::clone(&self.results)
    }
}
/// Plain-language explanations for graphics settings, independent of experimental estimates.
pub fn feature_help(title: &str) -> Option<&'static str> {
    Some(match title {
        "Window mode" => "Fullscreen, borderless and windowed output modes. The chosen runtime must support the mode.",
        "Resolution" => "Output resolution changes the displayed image size. Internal render resolution can be independent.",
        "Frame rate limit" | "Frame cap" => "Limits frame delivery. A cap can improve pacing or lower power consumption, but cannot raise the base frame rate.",
        "VSync" => "Synchronizes presentation with display refresh to reduce tearing. It may increase latency.",
        "Monitor" => "Selects the monitor for the game window; the available display modes depend on that monitor.",
        "Performance overlay" | "Performance readout" => "Displays or records actual frame timing and resource usage for diagnosis. Logging can add overhead.",
        "Ray tracing" => "Enables supported ray-traced lighting. It may improve indirect illumination at a significant GPU cost; compatibility depends on the runtime.",
        "Full textures" => "Requests higher-detail textures when available. This increases GPU memory and system memory pressure.",
        "HDR" => "Enables high-dynamic-range output when the runtime, Windows and display support it. It is not a performance setting.",
        "Input profile" => "PC enables keyboard and mouse controls. Point at a menu entry to highlight it, then left-click to select it. Arrow keys and Enter/Backspace are also available. F2 switches to camera control. Text-entry dialogs support clicking and typing. A controller profile uses the selected controller family.",
        "Mouse look" => "In the PC profile, F2 switches between the menu pointer and camera control; Esc releases the pointer. The sensitivity changes camera speed. Turn this off to keep the pointer free.",
        "Upscaler" => "Scales the image to the output size. FSR requires compatible runtime libraries; quality and performance depend on the input resolution.",
        "FSR quality" => "Higher quality modes generally retain more detail. Lower render scales can reduce GPU load but introduce artifacts.",
        "FSR sharpness" => "Controls post-upscale sharpening. High values may accentuate noise or ringing.",
        "Frame generation" => "Creates interpolated frames when supported. It does not increase the simulation rate and may add artifacts or latency.",
        "Keep the PC responsive" | "Leave 2 cores for the desktop" => "Reserves scheduling capacity for desktop responsiveness; the game may have less CPU capacity.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contains_title(results: &[usize], title: &str) -> bool {
        results.iter().any(|&index| ENTRIES[index].title == title)
    }

    // Keep the former matching algorithm as a regression oracle and a CPU
    // benchmark baseline. This is intentionally uncached and test-only.
    fn uncached_indices(query: &str, language: Language) -> Vec<usize> {
        ENTRIES
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                let query = query.trim();
                if query.is_empty() {
                    return false;
                }
                let query = query.to_lowercase();
                let fields = [
                    entry.title.to_owned(),
                    entry.detail.to_owned(),
                    entry.keywords.to_owned(),
                    catalog::for_language(language, entry.title).to_owned(),
                    catalog::for_language(language, entry.detail).to_owned(),
                ]
                .map(|field| field.to_lowercase());
                query
                    .split_whitespace()
                    .all(|word| fields.iter().any(|field| field.contains(word)))
            })
            .map(|(index, _)| index)
            .collect()
    }

    #[test]
    fn case_insensitive_multiword_search() {
        let mut cache = SearchCache::default();
        assert!(contains_title(
            &cache.results("FSR quality", Language::En),
            "Upscaler / FSR quality / sharpness"
        ));
        assert!(contains_title(
            &cache.results("REDUCED MOTION", Language::En),
            "Reduced motion"
        ));
        // A word in the title may be combined with a word in another field.
        assert!(contains_title(
            &cache.results("native runtime", Language::En),
            "Engine"
        ));
        assert!(!contains_title(&cache.results("console xbox", Language::En), "Engine / console profile"));
        assert!(cache.results("   \t\n", Language::En).is_empty());
        assert!(cache.results("unfindable xyz", Language::En).is_empty());
    }

    #[test]
    fn localized_search_is_unicode_case_insensitive() {
        let mut cache = SearchCache::default();
        for (language, query) in [
            (Language::Ru, "ЯЗЫК"),
            (Language::En, "LANGUAGE"),
            (Language::Fr, "LANGUE"),
            (Language::Es, "IDIOMA"),
        ] {
            assert!(contains_title(
                &cache.results(query, language),
                "language.title"
            ));
        }
    }

    #[test]
    fn unchanged_query_reuses_results_and_edit_invalidates_them() {
        let mut cache = SearchCache::default();
        let first = cache.results("FSR quality", Language::En);
        let second = cache.results("FSR quality", Language::En);
        assert!(Arc::ptr_eq(&first, &second));
        let changed = cache.results("unfindable xyz", Language::En);
        assert!(changed.is_empty());
        // Previously returned snapshots remain valid while the UI navigates.
        assert!(contains_title(&first, "Upscaler / FSR quality / sharpness"));
        assert!(!Arc::ptr_eq(&first, &changed));
    }

    #[test]
    fn switching_language_invalidates_an_unchanged_query() {
        let mut cache = SearchCache::default();
        assert!(contains_title(
            &cache.results("LANGUE", Language::Fr),
            "language.title"
        ));
        assert!(!contains_title(
            &cache.results("LANGUE", Language::En),
            "language.title"
        ));
        assert!(contains_title(
            &cache.results("LANGUE", Language::Fr),
            "language.title"
        ));
    }

    #[test]
    fn language_aliases_point_to_the_options_tab_once() {
        let mut cache = SearchCache::default();
        for query in ["language", "russian", "русский", "язык", "локализация"]
        {
            let results = cache.results(query, Language::En);
            assert_eq!(results.len(), 1, "query {query}");
            assert_eq!(ENTRIES[results[0]].title, "language.title");
            assert_eq!(ENTRIES[results[0]].tab, 2);
        }
    }

    #[test]
    fn cached_results_match_the_previous_algorithm_in_every_language() {
        let mut cache = SearchCache::default();
        for language in Language::ALL {
            for query in [
                "",
                " \t\n",
                "FSR quality",
                "  fsr\tQUALITY ",
                "console xbox",
                "runtime profile",
                "render light",
                "input rumble",
                "frame latency",
                "LANGUAGE",
                "ЯЗЫК",
                "LANGUE",
                "IDIOMA",
                "unfindable xyz",
            ] {
                assert_eq!(
                    cache.results(query, language).as_ref(),
                    uncached_indices(query, language),
                    "query {query:?}, language {language:?}",
                );
            }
        }
    }

    #[test]
    #[ignore = "search CPU benchmark only; run release with --ignored --nocapture"]
    fn search_cpu_ab() {
        use std::{hint::black_box, time::Instant};
        const ITERATIONS: usize = 10_000;
        for (language, query) in [
            (Language::En, "FSR quality"),
            (Language::Ru, "ЯЗЫК"),
            (Language::Fr, "LANGUE"),
            (Language::Es, "IDIOMA"),
        ] {
            let mut cache = SearchCache::default();
            assert_eq!(
                cache.results(query, language).as_ref(),
                uncached_indices(query, language)
            );
            let start = Instant::now();
            for _ in 0..ITERATIONS {
                black_box(uncached_indices(black_box(query), language));
            }
            let uncached = start.elapsed();
            let start = Instant::now();
            for _ in 0..ITERATIONS {
                black_box(cache.results(black_box(query), language));
            }
            let cached = start.elapsed();
            eprintln!(
                "search CPU only: {language:?}, {ITERATIONS} repeated queries, old one-pass={uncached:?}, cached={cached:?}"
            );
        }
    }
}
