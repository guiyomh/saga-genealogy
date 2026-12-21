//! Every interface string of `saga-app` has a French translation: Saga's own strings in Saga's catalogue (`po/fr.po`), Gramps' strings in Gramps' (`upstream/po/fr.po`, through `saga-i18n`).

use std::collections::HashSet;
use std::path::Path;

/// The msgids of a catalogue.
fn msgids(path: &Path) -> HashSet<String> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("msgid \"")?.strip_suffix('"'))
        .map(str::to_owned)
        .collect()
}

/// The strings `src/` passes to `tr`, `gramps` and `menu_label`, with the function.
fn interface_strings() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(src).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        for function in ["tr", "gramps", "menu_label"] {
            let call = format!("{function}(\"");
            for (start, _) in text.match_indices(&call) {
                let before = text[..start].chars().last();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let rest = &text[start + call.len()..];
                let end = rest.find("\")").unwrap();
                found.push((function.to_owned(), rest[..end].to_owned()));
            }
        }
    }
    found
}

#[test]
fn every_string_is_translated_into_french() {
    saga_app::i18n::init_language("fr_FR");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let saga = msgids(&root.join("po/fr.po"));
    let gramps = msgids(&root.join("../../upstream/po/fr.po"));
    let strings = interface_strings();
    assert!(strings.len() > 50);
    let mut missing = Vec::new();
    for (function, msgid) in strings {
        let translated = match function.as_str() {
            "gramps" => saga_app::i18n::gramps(&msgid) != msgid,
            _ => saga_app::i18n::tr(&msgid) != msgid || saga.contains(&msgid),
        };
        // A Gramps string whose French is the English (Notes, Parents…) is translated too.
        if !translated && !(function == "gramps" && gramps.contains(&msgid)) {
            missing.push(format!("{function}(\"{msgid}\")"));
        }
    }
    assert!(missing.is_empty(), "untranslated: {missing:?}");
}
