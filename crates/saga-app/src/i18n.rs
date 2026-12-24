//! The translation of the interface. Saga's strings are English msgids; where the wording is Gramps' own, the msgid is Gramps' and the Gramps catalogue of `saga-i18n` translates it, otherwise Saga's catalogue does (French for now, the other languages at M9). The two functions that translate, [`tr`] and [`gramps`], and Saga's catalogue are in `saga_usecases::i18n`, for the strings of the use cases; the choice of the language is here. See `port/notes.md`, M7.

use std::collections::BTreeMap;
use std::sync::Arc;

use saga_calc::sagalocale::{SagaLocale, check_available_translations};
use saga_i18n::Translation;

pub use saga_usecases::i18n::{gramps, gramps_catalogue, tr};

/// Choose the language from the environment, as Gramps does at start: the Gramps catalogue becomes the process-wide translation, and Saga's own catalogue is loaded when there is one for that language. On macOS, an application started from the Finder or the Dock has no `LANG`: the language and region then come from the system settings, as `mac_setup_localization` (gramps/gen/utils/maclocale.py) reads them. Windows has no `LANG` at all: they always come from its settings.
pub fn init() {
    let mut vars: BTreeMap<String, String> = std::env::vars().collect();
    if cfg!(target_os = "macos") {
        mac_locale_vars(&mut vars, read_global_default);
    }
    #[cfg(windows)]
    windows_locale_vars(&mut vars);
    let locale = SagaLocale::from_vars(&vars);
    let code = locale.locale_code().to_owned();
    set_language(&code, &locale.numeric);
}

/// `_mac_get_gramps_defaults("Global", key)`: a value of the macOS global defaults, as `/usr/bin/defaults read -g` prints it.
fn read_global_default(key: &str) -> Option<String> {
    let output = std::process::Command::new("/usr/bin/defaults")
        .args(["read", "-g", key])
        .stderr(std::process::Stdio::null())
        .output()
        .map_err(|error| log::warn!("Failed to read {key} from System Preferences: {error}"))
        .ok()?;
    let answer = String::from_utf8_lossy(&output.stdout).into_owned();
    (!answer.trim().is_empty()).then_some(answer)
}

/// What `mac_setup_localization` (gramps/gen/utils/maclocale.py) takes from the macOS defaults, written into the environment variables `vars` that [`SagaLocale::from_vars`] reads: the languages of `AppleLanguages` (`_mac_language_list`) and the region of `AppleLocale` (`_mac_get_locale`), as [`system_locale_vars`] does. `read` gives a global default by key. Saga has no defaults domain of its own: Gramps first reads `org.gramps-project.gramps`, then the global defaults; Saga reads the global ones. `AppleCollationOrder` is not read (see `port/notes.md`, M7).
pub fn mac_locale_vars(vars: &mut BTreeMap<String, String>, read: impl Fn(&str) -> Option<String>) {
    system_locale_vars(
        vars,
        || read("AppleLanguages").and_then(|l| mac_check_languages(&l)),
        || {
            read("AppleLocale").map(|locale| {
                let name = locale.trim().split('@').next().unwrap_or_default();
                name.to_owned()
            })
        },
    );
}

/// The languages and the region of the system, written into the environment variables `vars`: the languages as `LANGUAGE`, when neither `LANGUAGE` nor the locale of `LC_ALL`, `LC_MESSAGES` or `LANG` names a translation, and the region, `fr_FR`, as `LANG`, when `LC_ALL` and `LANG` are not set.
pub fn system_locale_vars(
    vars: &mut BTreeMap<String, String>,
    languages: impl FnOnce() -> Option<Vec<String>>,
    region: impl FnOnce() -> Option<String>,
) {
    let set = |name: &str| {
        vars.get(name)
            .map(|v| v.split(['.', '@']).next().unwrap_or_default())
            .filter(|v| !v.is_empty() && *v != "C" && *v != "POSIX")
            .map(str::to_owned)
    };
    let env_locale = set("LC_ALL").or_else(|| set("LANG"));
    let env_language = set("LC_ALL")
        .or_else(|| set("LC_MESSAGES"))
        .or_else(|| set("LANG"))
        .and_then(|l| check_available_translations(&l))
        .or_else(|| {
            vars.get("LANGUAGE")
                .and_then(|l| l.split(':').find_map(check_available_translations))
        });
    if env_language.is_none()
        && let Some(languages) = languages()
    {
        vars.insert("LANGUAGE".to_owned(), languages.join(":"));
    }
    if env_locale.is_none()
        && let Some(name) = region()
        && check_available_translations(&name).is_some()
    {
        vars.insert("LANG".to_owned(), format!("{name}.UTF-8"));
    }
}

/// The languages of the Windows settings, the preferred one first, and the region, whose dates and numbers Windows writes.
#[cfg(windows)]
fn windows_locale_vars(vars: &mut BTreeMap<String, String>) {
    system_locale_vars(
        vars,
        || usable_languages(sys_locale::get_locales()),
        || {
            windows_registry::CURRENT_USER
                .open(r"Control Panel\International")
                .and_then(|key| key.get_string("LocaleName"))
                .ok()
                .map(|name| name.replacen('-', "_", 1))
        },
    );
}

/// The translations of the languages the system names (`fr-FR`), or none.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn usable_languages(languages: impl Iterator<Item = String>) -> Option<Vec<String>> {
    let mut usable: Vec<String> = Vec::new();
    for language in languages {
        if let Some(code) = check_available_translations(&language.replacen('-', "_", 1))
            && !usable.contains(&code)
        {
            usable.push(code);
        }
    }
    (!usable.is_empty()).then_some(usable)
}

/// `_mac_check_languages`: the translations of the languages of an `AppleLanguages` value, as `defaults` prints it (`(\n    "fr-FR",\n    en\n)`).
fn mac_check_languages(languages: &str) -> Option<Vec<String>> {
    let usable: Vec<String> = languages
        .trim_matches(['(', ')', '\n'])
        .split(",\n")
        .map(|lang| lang.trim().trim_matches('"').replacen('-', "_", 1))
        .map(|lang| match lang.as_str() {
            // Traditional and simplified, as Gramps names them for gettext.
            "cn_Hant" => "cn_TW".to_owned(),
            "cn_Hans" => "cn_CN".to_owned(),
            _ => lang,
        })
        .filter_map(|lang| check_available_translations(&lang))
        .collect();
    (!usable.is_empty()).then_some(usable)
}

static LANGUAGE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// The locale code the interface speaks, as [`init_language`] was given it.
pub fn current_language() -> String {
    LANGUAGE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// [`init`] for a given locale code (`fr_FR`, `pt_BR.UTF-8`, `en_GB`…), whose numbers follow it too.
pub fn init_language(code: &str) {
    set_language(code, code);
}

/// Speak the language of `code`, and write numbers as the locale `numeric` does: the one of the environment or of the system's region, which may be another than the language's.
fn set_language(code: &str, numeric: &str) {
    *LANGUAGE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = code.to_owned();
    if let Some(catalogue) = gramps_catalogue(code) {
        saga_i18n::set_glocale(catalogue);
    }
    // The preferences were read to know the language: their default texts follow it.
    saga_calc::config::translate_defaults();
    if let Err(error) = saga_usecases::i18n::set_saga_catalogue(code) {
        log::error!("Saga's catalogue for {code} does not parse: {error}");
    }
    // The date parser and displayer of the editors speak the user's language, as Gramps' `datehandler` picks them from the locale.
    saga_date::datehandler::set_lang(code);
    // So do the relationships, as `get_relationship_calculator(glocale)` picks the calculator of the language: the process locale `GRAMPS_LOCALE` comes from the environment only, without the macOS language, so the calculator is chosen here from the language Saga speaks.
    let vars = BTreeMap::from([
        ("LANG".to_owned(), code.to_owned()),
        ("LANGUAGE".to_owned(), code.to_owned()),
        ("LC_NUMERIC".to_owned(), numeric.to_owned()),
    ]);
    saga_calc::relationship::get_relationship_calculator(true, Some(&SagaLocale::from_vars(&vars)));
    // The reports' "Default" translation is the process locale (`GRAMPS_LOCALE`): the language Saga speaks too.
    saga_calc::sagalocale::set_saga_locale(SagaLocale::from_vars(&vars));
}

/// The process-wide Gramps translation.
pub fn glocale() -> Arc<dyn Translation> {
    saga_i18n::glocale()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gramps_catalogue_of_a_locale() {
        assert_eq!(gramps_catalogue("fr_FR").unwrap().language(), "fr");
        assert_eq!(gramps_catalogue("fr_FR.UTF-8").unwrap().language(), "fr");
        assert_eq!(gramps_catalogue("pt_BR").unwrap().language(), "pt_BR");
        assert_eq!(gramps_catalogue("de").unwrap().language(), "de");
        assert!(gramps_catalogue("xx_YY").is_none());
    }

    /// Windows sets no locale variable: the languages and the region of its settings.
    #[test]
    fn windows_settings_give_the_language() {
        let languages = || ["fr-FR", "fr-CA", "en-US"].map(str::to_owned).into_iter();
        let mut vars = BTreeMap::new();
        system_locale_vars(
            &mut vars,
            || usable_languages(languages()),
            || Some("fr_FR".to_owned()),
        );
        let locale = SagaLocale::from_vars(&vars);
        assert_eq!(locale.locale_code(), "fr_FR");
        assert_eq!(locale.get_language_list()[0], "fr");
        assert_eq!(locale.numeric, "fr_FR");
        assert_eq!(usable_languages(["xx-YY".to_owned()].into_iter()), None);
    }

    /// An application started from the Finder: no locale variables, the language and region of the system settings.
    #[test]
    fn mac_settings_give_the_language() {
        let defaults = |key: &str| match key {
            "AppleLanguages" => Some("(\n    \"fr-FR\",\n    \"en-FR\"\n)\n".to_owned()),
            "AppleLocale" => Some("fr_FR\n".to_owned()),
            _ => None,
        };
        let mut vars = BTreeMap::new();
        mac_locale_vars(&mut vars, defaults);
        assert_eq!(vars.get("LANGUAGE").map(String::as_str), Some("fr:en_GB"));
        assert_eq!(vars.get("LANG").map(String::as_str), Some("fr_FR.UTF-8"));
        let locale = SagaLocale::from_vars(&vars);
        assert_eq!(locale.locale_code(), "fr_FR");
        assert_eq!(locale.get_language_list()[0], "fr");
        assert_eq!(locale.numeric, "fr_FR");

        // The environment wins, as in Gramps.
        let mut vars = BTreeMap::from([("LANG".to_owned(), "de_DE.UTF-8".to_owned())]);
        mac_locale_vars(&mut vars, defaults);
        assert!(!vars.contains_key("LANGUAGE"));
        assert_eq!(vars["LANG"], "de_DE.UTF-8");

        // A region with a calendar, and no usable language.
        let defaults = |key: &str| match key {
            "AppleLanguages" => Some("(\n    xx\n)\n".to_owned()),
            "AppleLocale" => Some("pt_BR@calendar=gregorian\n".to_owned()),
            _ => None,
        };
        let mut vars = BTreeMap::new();
        mac_locale_vars(&mut vars, defaults);
        assert!(!vars.contains_key("LANGUAGE"));
        assert_eq!(vars["LANG"], "pt_BR.UTF-8");

        // Nothing in the settings: English, as before.
        let mut vars = BTreeMap::new();
        mac_locale_vars(&mut vars, |_| None);
        assert!(vars.is_empty());
    }
}
