//! The language of Saga's commands when the environment names none and the settings of a Mac are in French (`saga_usecases::system_locale`). Alone in its file: the language is chosen once for the process.

use std::collections::BTreeMap;

use saga_model::datebase::{DateBase, get_date, set_date};
use saga_model::event::Event;
use saga_usecases::{i18n, labels, system_locale};

#[test]
fn the_settings_of_the_system_give_the_language_of_the_commands() {
    let locale = ["LC_ALL", "LC_TIME", "LANG"];
    if locale.iter().any(|name| std::env::var(name).is_ok()) {
        // Again without them: a test cannot take a variable out of its own environment.
        let mut again = std::process::Command::new(std::env::current_exe().unwrap());
        for name in locale {
            again.env_remove(name);
        }
        assert!(again.status().unwrap().success());
        return;
    }
    let mut vars = BTreeMap::new();
    system_locale::mac_locale_vars(&mut vars, |key| {
        Some(match key {
            "AppleLanguages" => "(\n    \"fr-FR\"\n)\n".to_owned(),
            _ => "fr_FR\n".to_owned(),
        })
    });
    i18n::init_from(&vars);
    assert_eq!(
        labels::record_page("vue 30", "vue 30", "27"),
        "vue 30, acte n° 27"
    );
    let mut event = Event::new();
    set_date(&mut event, "12 mars 1850");
    assert_eq!(event.date().get_ymd(), (1850, 3, 12));
    set_date(&mut event, "vers 1801");
    assert_eq!(get_date(&event), "vers 1801");
}
