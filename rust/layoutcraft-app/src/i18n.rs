//! Messages in more than one language (todo T3-05). Every text a person reads goes into a table, one JSON file per language in `locales/`
//! (`key: text`, `{name}` marks a value put in by the program). English is the source: a key that another language lacks is shown in English, and
//! a key nobody has is shown as the key itself, so a missing translation never leaves a blank or a crash. `check` is what the test (and CI) run over
//! the tables: every language has every key of English and no more, and each text keeps the same `{placeholders}`.
//!
//! Adding a language: copy `locales/en.json` to `locales/<code>.json`, translate the values (keep the `{placeholders}`), add one line to `TABLES`, and
//! note the reviewer in `docs/52`. Until a language has been read through by a native speaker it is not offered in Options.
//! Not yet moved into the table: most of the app's texts (the pilot is the "file changed on disk" window).
use std::collections::BTreeMap;
use std::sync::RwLock;

/// The languages built in: code and file text. English first.
const TABLES: &[(&str, &str)] = &[("en", include_str!("../locales/en.json"))];

static CURRENT: RwLock<String> = RwLock::new(String::new());

/// The codes of the languages that are built in.
pub(crate) fn languages() -> Vec<&'static str> {
    TABLES.iter().map(|(code, _)| *code).collect()
}

/// The name of a language in its own words, for the language choice.
pub(crate) fn language_name(code: &str) -> &'static str {
    match code {
        "en" => "English",
        _ => "Unknown",
    }
}

fn table(code: &str) -> Option<BTreeMap<String, String>> {
    let (_, text) = TABLES.iter().find(|(c, _)| *c == code)?;
    serde_json::from_str(text).ok()
}

/// Use language `code` from now on (an unknown code leaves English).
pub(crate) fn set_language(code: &str) {
    let code = if languages().contains(&code) { code } else { "en" };
    if let Ok(mut current) = CURRENT.write() {
        *current = code.to_string();
    }
}

/// Read the language the person chose (`language.txt` in the settings folder: one language code; hand-written until Options offers a second
/// language). Not read in tests. No file, or a code that is not built in: English.
pub(crate) fn init() {
    #[cfg(not(test))]
    if let Some(code) = crate::settings::read_text("language.txt") {
        set_language(code.trim());
    }
}

/// The language in use.
pub(crate) fn language() -> String {
    CURRENT.read().ok().map(|c| c.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| "en".to_string())
}

/// The text for `key` in the language in use, else in English, else the key.
pub(crate) fn tr(key: &str) -> String {
    text_in(&language(), key)
}

/// `tr` with each `{name}` replaced by its value.
pub(crate) fn trf(key: &str, values: &[(&str, &str)]) -> String {
    let mut text = tr(key);
    for (name, value) in values {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

fn text_in(code: &str, key: &str) -> String {
    table(code)
        .and_then(|t| t.get(key).cloned())
        .or_else(|| table("en").and_then(|t| t.get(key).cloned()))
        .unwrap_or_else(|| key.to_string())
}

#[cfg(test)]
fn placeholders(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else { break };
        out.push(rest[open + 1..open + close].to_string());
        rest = &rest[open + close + 1..];
    }
    out.sort();
    out
}

#[cfg(test)]
/// What is wrong with a set of language tables `(code, json text)`; the first is the source. Empty when all is well.
pub(crate) fn check(tables: &[(&str, &str)]) -> Vec<String> {
    let mut problems = Vec::new();
    let parsed: Vec<(&str, Result<BTreeMap<String, String>, _>)> = tables.iter().map(|(code, text)| (*code, serde_json::from_str::<BTreeMap<String, String>>(text))).collect();
    let Some((source_code, Ok(source))) = parsed.first().map(|(c, t)| (*c, t.as_ref().map(Clone::clone))) else {
        return vec!["the first table is not a JSON object of texts".to_string()];
    };
    for (code, table) in &parsed[1..] {
        let Ok(table) = table else {
            problems.push(format!("{code}: not a JSON object of texts"));
            continue;
        };
        for (key, text) in &source {
            match table.get(key) {
                None => problems.push(format!("{code}: missing {key}")),
                Some(translated) if placeholders(translated) != placeholders(text) => problems.push(format!("{code}: {key} has other {{placeholders}} than {source_code}")),
                Some(_) => {}
            }
        }
        for key in table.keys().filter(|key| !source.contains_key(*key)) {
            problems.push(format!("{code}: {key} is not a key of {source_code}"));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_tables_are_complete_and_keep_their_placeholders() {
        assert_eq!(check(TABLES), Vec::<String>::new());
    }

    #[test]
    fn a_missing_key_a_stray_key_and_a_lost_placeholder_are_found() {
        let en = r#"{"a":"Hello {name}","b":"Two {x} {y}","c":"plain"}"#;
        let de = r#"{"a":"Hallo","b":"Zwei {y} {x}","d":"extra"}"#;
        let problems = check(&[("en", en), ("de", de)]);
        assert!(problems.iter().any(|p| p == "de: missing c"), "{problems:?}");
        assert!(problems.iter().any(|p| p.contains("a has other")), "a lost placeholder: {problems:?}");
        assert!(problems.iter().any(|p| p.contains("d is not a key")), "{problems:?}");
        assert!(!problems.iter().any(|p| p.contains("b has other")), "the order of placeholders does not matter: {problems:?}");
        assert!(!check(&[("en", "[1]")]).is_empty(), "a table that is not an object");
    }

    #[test]
    fn an_untranslated_key_falls_back_to_english_and_an_unknown_one_to_itself() {
        assert_eq!(trf("disk.gone", &[("name", "plan.vsdx")]), "plan.vsdx is not there any more: it was moved, renamed or deleted.");
        assert_eq!(text_in("de", "disk.title"), "The file changed on disk", "no German table: English");
        assert_eq!(tr("no.such.key"), "no.such.key");
        set_language("xx");
        assert_eq!(language(), "en", "an unknown language leaves English");
    }

    #[test]
    fn every_key_the_source_asks_for_is_in_english() {
        // texts asked for as tr("key") or trf("key", ..) anywhere in the app's sources
        let en = table("en").unwrap();
        let sources: [(&str, &[u8]); 2] = [("main.rs", include_bytes!("main.rs")), ("i18n.rs", include_bytes!("i18n.rs"))];
        for (name, bytes) in sources {
            let text = String::from_utf8_lossy(bytes);
            for call in ["i18n::tr(\"", "i18n::trf(\""] {
                let mut rest: &str = &text;
                while let Some(at) = rest.find(call) {
                    rest = &rest[at + call.len()..];
                    let key = &rest[..rest.find('"').unwrap_or(0)];
                    assert!(en.contains_key(key), "{name} asks for {key}, which locales/en.json does not have");
                }
            }
        }
    }
}
