//! The language and the region of the system, for the application and the command line: the environment variables, and where they say nothing the settings of macOS, as `mac_setup_localization` (gramps/gen/utils/maclocale.py) reads them, or of Windows, which has no such variables. An application started from the Finder has no `LANG`, nor has a command another program starts, such as an AI assistant.

use std::collections::BTreeMap;

use saga_calc::sagalocale::check_available_translations;

/// The environment variables of this process, completed by the settings of the system, for `SagaLocale::from_vars`.
pub fn vars() -> BTreeMap<String, String> {
    let mut vars: BTreeMap<String, String> = std::env::vars().collect();
    if cfg!(target_os = "macos") {
        mac_locale_vars(&mut vars, read_global_default);
    }
    #[cfg(windows)]
    windows_locale_vars(&mut vars);
    vars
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

/// What `mac_setup_localization` (gramps/gen/utils/maclocale.py) takes from the macOS defaults, written into the environment variables `vars` that `SagaLocale::from_vars` reads: the languages of `AppleLanguages` (`_mac_language_list`) and the region of `AppleLocale` (`_mac_get_locale`), as [`system_locale_vars`] does. `read` gives a global default by key. Saga has no defaults domain of its own: Gramps first reads `org.gramps-project.gramps`, then the global defaults; Saga reads the global ones. `AppleCollationOrder` is not read (see `port/notes.md`, M7).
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

#[cfg(test)]
mod tests {
    use saga_calc::sagalocale::SagaLocale;

    use super::*;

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
