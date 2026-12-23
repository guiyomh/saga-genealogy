//! The default texts of the preferences in the language of the interface. In its own file: the process speaks French from then on.

use saga_calc::config::config;

fn get(key: &str) -> String {
    config().get(key).unwrap().as_str().unwrap().to_owned()
}

/// The preferences are read before the language is known: their default texts follow it, and a text the user typed stays.
#[test]
fn the_default_texts_follow_the_language() {
    assert_eq!(get("preferences.no-surname-text"), "[Missing Surname]");
    config()
        .set("preferences.no-given-text", "a text of the user")
        .unwrap();
    saga_app::i18n::init_language("fr_FR");
    assert_eq!(
        get("preferences.no-surname-text"),
        "[Nom de famille manquant]"
    );
    assert!(get("preferences.tag-on-import-format").starts_with("Import"));
    assert_ne!(
        get("preferences.tag-on-import-format"),
        "Imported %Y/%m/%d %H:%M:%S"
    );
    assert_eq!(get("preferences.no-given-text"), "a text of the user");
}
