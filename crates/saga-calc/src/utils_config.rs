//! Port of gramps/gen/utils/config.py.

use saga_model::locationbase::LocationBase;
use saga_model::researcher::Researcher;

use crate::config::config;
use crate::configmanager::ConfigManager;

/// `get_researcher`: a new database owner with the researcher of the preferences.
pub fn get_researcher() -> Researcher {
    researcher_from(&config())
}

/// [`get_researcher`] from the given preferences.
pub fn researcher_from(cfg: &ConfigManager) -> Researcher {
    let get = |key: &str| {
        cfg.get(&format!("researcher.{key}"))
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    };
    let mut owner = Researcher::new();
    owner.set_name(get("researcher-name"));
    owner.set_address(get("researcher-addr"));
    owner.set_locality(get("researcher-locality"));
    owner.set_city(get("researcher-city"));
    owner.set_state(get("researcher-state"));
    owner.set_country(get("researcher-country"));
    owner.set_postal_code(get("researcher-postal"));
    owner.set_phone(get("researcher-phone"));
    owner.set_email(get("researcher-email"));
    owner
}
