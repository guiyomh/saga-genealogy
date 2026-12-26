//! Every string of `saga-app` and of the use cases (`saga-usecases`) has a French translation: Saga's own strings in Saga's catalogue (`crates/saga-usecases/po/fr.po`), Gramps' strings in Gramps' (`upstream/po/fr.po`, through `saga-i18n`).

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

/// The msgids of a catalogue whose translation is the msgid itself: a Gramps string whose French is the English (Notes, Standard…).
fn same_in_french(path: &Path) -> HashSet<String> {
    let text = std::fs::read_to_string(path).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    lines
        .windows(2)
        .filter_map(|pair| {
            let id = pair[0].strip_prefix("msgid \"")?.strip_suffix('"')?;
            let text = pair[1].strip_prefix("msgstr \"")?.strip_suffix('"')?;
            (!id.is_empty() && id == text).then(|| id.to_owned())
        })
        .collect()
}

/// The files of a folder and of the folders in it.
fn files(folder: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .flat_map(|path| {
            if path.is_dir() {
                files(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

/// The strings the sources of a crate pass to `tr`, `gramps` and `menu_label`, with the function.
fn interface_strings(krate: &Path) -> Vec<(String, String)> {
    let src = krate.join("src");
    let mut found = Vec::new();
    for file in files(&src) {
        let text = std::fs::read_to_string(file).unwrap();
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
    let usecases = root.join("../saga-usecases");
    let saga = msgids(&usecases.join("po/fr.po"));
    // `gramps` translates only with the entries `saga-i18n` keeps of Gramps' catalogue (dates and model objects): another Gramps string goes through `tr` and Saga's catalogue.
    let same = same_in_french(&root.join("../../upstream/po/fr.po"));
    let mut strings = interface_strings(root);
    assert!(strings.len() > 50);
    let shared = interface_strings(&usecases);
    assert!(
        shared
            .iter()
            .any(|(_, msgid)| msgid == "A file with this name exists already"),
        "the strings of the use cases are read too"
    );
    strings.extend(shared);
    let mut missing = Vec::new();
    for (function, msgid) in strings {
        let translated = match function.as_str() {
            "gramps" => saga_app::i18n::gramps(&msgid) != msgid,
            _ => saga_app::i18n::tr(&msgid) != msgid || saga.contains(&msgid),
        };
        // A Gramps string whose French is the English (Notes, Standard…) is translated too.
        if !translated && !(function == "gramps" && same.contains(&msgid)) {
            missing.push(format!("{function}(\"{msgid}\")"));
        }
    }
    assert!(missing.is_empty(), "untranslated: {missing:?}");
    // An entry with a context is not the one `tr` reads: the button would stay in English.
    assert_eq!(saga_app::i18n::tr("Edit"), "Modifier");
}

/// One word for one thing in French (`port/notes.md`, M9): "Modifier" for an edit, "Retirer" for a link taken off, "Souche" for the home person, "média" for a media object. The words of Gramps' French that Saga replaced do not come back.
#[test]
fn french_says_one_word_for_one_thing() {
    let catalogue = Path::new(env!("CARGO_MANIFEST_DIR")).join("../saga-usecases/po/fr.po");
    let text = std::fs::read_to_string(catalogue).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let french = |msgid: &str| {
        let wanted = format!("msgid \"{msgid}\"");
        lines
            .windows(2)
            .filter(|pair| pair[0] == wanted)
            .map(|pair| pair[1].to_owned())
            .collect::<Vec<_>>()
    };
    // The button; the menu of the menu bar has its own msgid, "_Edit".
    assert_eq!(french("Edit"), ["msgstr \"Modifier\""]);
    assert_eq!(french("Home person"), ["msgstr \"Souche\""]);
    assert_eq!(french("Remove"), ["msgstr \"Retirer\""]);
    for line in lines.iter().filter(|line| line.starts_with("msgstr \"")) {
        for word in [
            "Éditer",
            "Éditeur",
            "Enlever",
            "ersonne de référence",
            "medium",
        ] {
            assert!(!line.contains(word), "{word}: {line}");
        }
    }
}
