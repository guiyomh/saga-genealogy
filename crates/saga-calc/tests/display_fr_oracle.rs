//! The name displayer with the French catalogue, against Gramps, on what `port/tools/oracle/display_fixture.py` recorded. A test binary of its own: it changes the process translation.

mod common;
mod display_common;

use std::collections::BTreeMap;

use display_common::{names_section, report, strings};
use saga_calc::display_name::NameDisplay;
use saga_calc::grampslocale::GrampsLocale;
use serde_json::json;

#[test]
fn french_names_match_gramps() {
    let record = common::fixture("display_oracle.json");
    let db = common::example_db();
    let vars: BTreeMap<String, String> = [("LANG".to_owned(), "fr_FR.UTF-8".to_owned())].into();
    let fr = GrampsLocale::from_vars(&vars);
    saga_i18n::set_glocale(fr.translation.clone());
    let nd = NameDisplay::new(Some(&fr));
    // Saga's words for "Gramps preferences" (`port/notes.md`, M9).
    let mut french = record["french"].clone();
    let default = &mut french["standard"][0][1];
    *default = json!(default.as_str().unwrap().replace("Gramps", "Saga"));
    assert_eq!(
        json!(nd.get_name_format(true, false, false)),
        french["standard"]
    );
    let mut formats = strings(&record["french_formats"]);
    formats.extend(["%l, %f %s", "%1m %2m %o, %f %1y %s %0m", "%l\n%f"].map(str::to_owned));
    report(
        "french",
        &names_section(&nd, &db, &french["names"], &formats),
    );
}
