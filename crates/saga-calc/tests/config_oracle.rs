//! Gramps' preferences (gramps/gen/config.py, gramps/gen/utils/configmanager.py, cast.py) against what `port/tools/oracle/config_fixture.py` recorded.

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use saga_calc::cast::convert;
use saga_calc::config::{UserDirs, configman};
use saga_calc::configmanager::{ConfigError, ConfigManager};
use saga_calc::pyvalue::{PyValue, float_repr, str_repr};
use serde_json::{Value, json};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("saga-config-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn eval(text: &str) -> PyValue {
    PyValue::eval(text).unwrap_or_else(|e| panic!("eval {text}: {e}"))
}

/// `sample_manager` of the fixture.
fn sample_manager(path: &str) -> ConfigManager {
    let mut cm = ConfigManager::new(path, None);
    for (key, value) in [
        ("behavior.flag", "True"),
        ("behavior.other-flag", "False"),
        ("behavior.count", "3"),
        ("behavior.ratio", "0.5"),
        ("behavior.big", "1e16"),
        ("behavior.small", "1e-05"),
        ("behavior.text", r#"'it\'s "quoted"\tand\\back'"#),
        ("behavior.unicode", "'Raötröme ✝ \\xa0'"),
        ("behavior.empty-list", "[]"),
        ("behavior.nested", "[['privacy', 0], ['living', 1]]"),
        ("behavior.tuple", "(1, 'a')"),
        ("behavior.single", "('x',)"),
        ("behavior.dict", "{'a': 'apple', 'b': [1, 2.5, None]}"),
        ("a-first.zz", "'last'"),
        ("a-first.aa", "'first'"),
    ] {
        cm.register(key, eval(value)).unwrap();
    }
    cm.set("behavior.other-flag", true).unwrap();
    cm.set("behavior.count", 7i64).unwrap();
    cm.set("behavior.ratio", 2i64).unwrap();
    cm.set("behavior.text", "changed").unwrap();
    cm
}

fn data_reprs(cm: &ConfigManager) -> Value {
    let mut out = serde_json::Map::new();
    for (section, settings) in cm.data.iter() {
        for (setting, value) in settings.iter() {
            out.insert(format!("{section}.{setting}"), json!(value.repr()));
        }
    }
    Value::Object(out)
}

/// `float.fromhex`, exact: the hexadecimal digits as an integer, scaled by a power of two.
fn from_hex(text: &str) -> f64 {
    let (neg, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let rest = rest.strip_prefix("0x").expect("hex float");
    let (mantissa, exp) = rest.split_once('p').expect("exponent");
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = u64::from_str_radix(&format!("{int}{frac}"), 16).unwrap();
    let exp: i32 = exp.parse::<i32>().unwrap() - 4 * frac.len() as i32;
    // Two steps, so that neither power of two overflows nor underflows.
    let value = digits as f64 * 2f64.powi(exp / 2) * 2f64.powi(exp - exp / 2);
    if neg { -value } else { value }
}

fn error_name(err: &ConfigError) -> &'static str {
    match err {
        ConfigError::Attribute(_) => "AttributeError",
        ConfigError::Key(_) => "KeyError",
        ConfigError::Value(_) => "ValueError",
        ConfigError::Os(_) => "OSError",
        ConfigError::Type(_) => "TypeError",
    }
}

#[test]
fn registry_matches_gramps() {
    let expected = common::fixture("config_oracle.json");
    let home = temp_dir("registry");
    let home_str = home.to_string_lossy().into_owned();
    let vars: BTreeMap<String, String> = [
        ("GRAMPSHOME".to_owned(), home_str.clone()),
        ("XDG_CACHE_HOME".to_owned(), home_str.clone()),
    ]
    .into();
    let dirs = UserDirs::from_vars(&vars);
    let cm = configman(&dirs);
    let norm = |text: String| {
        text.replace(&dirs.user_data, "$USER_DATA")
            .replace(&dirs.user_home, "$HOME")
    };
    let mut got = Vec::new();
    for (section, settings) in cm.data.iter() {
        for (setting, value) in settings.iter() {
            let key = format!("{section}.{setting}");
            got.push(json!({
                "key": key,
                "value": norm(value.repr()),
                "default": norm(cm.get_default(&key).unwrap().repr()),
            }));
        }
    }
    // Saga reads none of Gramps' addons and names its own directory (`port/notes.md`, M9).
    let mut registry = expected["registry"].clone();
    for setting in registry.as_array_mut().unwrap() {
        let own = match setting["key"].as_str().unwrap() {
            "behavior.addons-url" => "''",
            "behavior.addons-projects" => "[]",
            "database.path" => "'$USER_DATA/sagadb'",
            _ => continue,
        };
        setting["value"] = json!(own);
        setting["default"] = json!(own);
    }
    assert_eq!(Value::Array(got), registry);
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn save_matches_gramps() {
    let expected = common::fixture("config_oracle.json");
    let dir = temp_dir("save");
    let path = dir.join("sub/sample.ini").to_string_lossy().into_owned();
    saga_db::clock::set_fixed(Some(1775692800.0));
    let cm = sample_manager(&path);
    cm.save(None, Some(&["first comment ;", ";; second"]))
        .unwrap();
    saga_db::clock::set_fixed(None);
    let saved = std::fs::read_to_string(&path).unwrap();
    let save = expected["save"].as_str().unwrap();
    assert_eq!(saved, save.replacen("Gramps key", "Saga key", 1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn load_matches_gramps() {
    let expected = common::fixture("config_oracle.json");
    let dir = temp_dir("load");
    for (ix, case) in expected["load"].as_array().unwrap().iter().enumerate() {
        let path = dir.join(format!("load{ix}.ini"));
        std::fs::write(&path, case["text"].as_str().unwrap()).unwrap();
        let mut cm = sample_manager(&dir.join("unused.ini").to_string_lossy());
        let oldstyle = case["oldstyle"].as_bool().unwrap_or(false);
        cm.load(Some(&path.to_string_lossy()), oldstyle).unwrap();
        assert_eq!(
            data_reprs(&cm),
            case["data"],
            "load case {ix}: {}",
            case["text"]
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn repr_matches_python() {
    let expected = common::fixture("config_oracle.json");
    for case in expected["repr"]["floats"].as_array().unwrap() {
        let value = from_hex(case[0].as_str().unwrap());
        assert_eq!(float_repr(value), case[1].as_str().unwrap(), "{}", case[0]);
        assert!(eval(case[1].as_str().unwrap()).py_eq(&PyValue::Float(value)) || value.is_nan());
    }
    for case in expected["repr"]["strings"].as_array().unwrap() {
        let text = case[0].as_str().unwrap();
        assert_eq!(str_repr(text), case[1].as_str().unwrap(), "{text:?}");
        assert!(eval(case[1].as_str().unwrap()).py_eq(&PyValue::from(text)));
    }
    for case in expected["repr"]["str"].as_array().unwrap() {
        let value = eval(case[0].as_str().unwrap());
        assert_eq!(value.repr(), case[0].as_str().unwrap());
        assert_eq!(value.py_str(), case[1].as_str().unwrap());
    }
}

#[test]
fn cast_matches_gramps() {
    let expected = common::fixture("config_oracle.json");
    for case in expected["cast"].as_array().unwrap() {
        let value = eval(case["value"].as_str().unwrap());
        let text = case["text"].as_str().unwrap();
        let got = match convert(&value, text) {
            Ok(v) => json!(v.repr()),
            Err(err) => json!({"error": error_name(&err)}),
        };
        assert_eq!(got, case["result"], "{} {text:?}", case["value"]);
    }
}

#[test]
fn date_preferences_follow_the_manager() {
    let home = temp_dir("dates");
    let vars: BTreeMap<String, String> = [
        ("GRAMPSHOME".to_owned(), home.to_string_lossy().into_owned()),
        (
            "XDG_CACHE_HOME".to_owned(),
            home.to_string_lossy().into_owned(),
        ),
    ]
    .into();
    assert!(saga_calc::config::init(UserDirs::from_vars(&vars)));
    let mut cfg = saga_calc::config::config();
    assert_eq!(saga_date::config::get().max_age_prob_alive, 110);
    cfg.set("behavior.max-age-prob-alive", 95i64).unwrap();
    cfg.set("preferences.age-rounded-year", false).unwrap();
    assert_eq!(saga_date::config::get().max_age_prob_alive, 95);
    assert!(!saga_date::config::get().age_rounded_year);
    cfg.reset(None).unwrap();
    cfg.emit("behavior.max-age-prob-alive").unwrap();
    assert_eq!(
        saga_date::config::get(),
        saga_date::config::DateConfig::GRAMPS_DEFAULTS
    );
    let _ = std::fs::remove_dir_all(&home);
}

/// gramps/gen/utils/config.py, `get_researcher`: each `researcher.*` setting goes to its field.
#[test]
fn get_researcher_reads_the_preferences() {
    let mut cm = ConfigManager::new("/nonexistent/saga.ini", None);
    let keys = [
        "name", "addr", "locality", "city", "state", "country", "postal", "phone", "email",
    ];
    for key in keys {
        cm.register(&format!("researcher.researcher-{key}"), format!("<{key}>"))
            .unwrap();
    }
    let owner = saga_calc::utils_config::researcher_from(&cm);
    let got: Vec<String> = owner.get();
    let want: Vec<String> = keys.iter().map(|k| format!("<{k}>")).collect();
    assert_eq!(got, want);
}
