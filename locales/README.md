# SunWard launcher localization

The UI catalogs are UTF-8 JSON objects embedded into the launcher at compile time. The language preference is saved as `language` (`en`, `ru`, `fr`, or `es`) in the existing launcher.json. Missing or unknown language codes fall back to English.

## Adding messages

- Use stable semantic keys such as `setup.folder` for new messages; existing English text keys are retained during migration.
- Add the same key to en.json and every supported catalog. Translate only display strings, not environment variables, runtime IDs, paths, command lines, or logs.
- Preserve named placeholders such as `{file}` and `{version}`. Pass their values separately using `i18n::catalog::message`.
- Use `i18n::catalog::tr` for plain UI text and `for_language` when an explicit language is needed. Shared theme widgets translate known display labels.
- Do not use localized strings as widget IDs, config values, or branching conditions.
- The legacy inline advanced-option translations in src/i18n.rs are retained until they can be migrated to stable catalog keys.

## Adding a language

Add its JSON catalog, a language variant and stable serialized code, the catalog loader and selection control. Add the language to Language::ALL so both selectors use it. Add a font fallback if the new script is not covered by the installed fonts. Test the language in all screens, including long strings, smaller windows and native system dialogs.

Run from launcher/: `cargo test --locked --offline --bin PlayGTAVI`. Catalog tests verify matching keys, nonempty values, placeholder parity, fallback and Unicode settings search. Full visual review is separate.
