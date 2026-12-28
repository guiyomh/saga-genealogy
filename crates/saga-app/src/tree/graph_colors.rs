//! Port of `color_graph_box` and `color_graph_family` of gramps/gui/utils.py: the colours of a person's box and of a family node in the trees, from the `colors.*` preferences and their scheme (light, 0, or dark, 1). The rest of gramps/gui/utils.py belongs to Gramps' GTK interface (`port/ledger/units/gui.md`).

use saga_calc::ReadDb;
use saga_calc::config::config;
use saga_model::eventbase::EventBase;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::person::{Gender, Person};
use saga_model::sagatype::SagaType;

/// A colour pair of the preferences, at the current scheme: `config.get(key)[scheme]`.
fn scheme_color(key: &str) -> String {
    let config = config();
    let scheme = config
        .get("colors.scheme")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    config
        .get(key)
        .ok()
        .and_then(|value| {
            value
                .as_list()?
                .get(usize::try_from(scheme).ok()?)?
                .as_str()
                .map(str::to_owned)
        })
        .unwrap_or_default()
}

/// `color_graph_box`: the fill and border colours of a person's box, by gender and alive status; `None` for an empty box.
pub fn color_graph_box(alive: bool, gender: Option<Gender>) -> (String, String) {
    let kind = match gender {
        Some(Person::MALE) => "male",
        Some(Person::FEMALE) => "female",
        Some(Person::OTHER) => "other",
        Some(Person::UNKNOWN) => "unknown",
        _ => return ("#d2d6ce".to_owned(), "#000000".to_owned()),
    };
    let state = if alive { "alive" } else { "dead" };
    (
        scheme_color(&format!("colors.{kind}-{state}")),
        scheme_color(&format!("colors.border-{kind}-{state}")),
    )
}

/// The fill and border of a person's box in Saga's tree: Saga's palette (`theme::tree_box`), where a colour the user changed in the preferences from Gramps' default takes the place of Saga's.
pub fn tree_box(alive: bool, gender: Gender) -> (u32, u32) {
    let (fill, border) = crate::ui::theme::tree_box(alive, gender);
    let kind = match gender {
        Person::MALE => "male",
        Person::FEMALE => "female",
        Person::OTHER => "other",
        _ => "unknown",
    };
    let state = if alive { "alive" } else { "dead" };
    let chosen = |key: String, own: u32| {
        let color = crate::preferences::settings::scheme_color(&key, false);
        if color == crate::preferences::settings::scheme_color(&key, true) {
            own
        } else {
            crate::preferences::settings::parse_hex(&color).unwrap_or(own)
        }
    };
    (
        chosen(format!("colors.{kind}-{state}"), fill),
        chosen(format!("colors.border-{kind}-{state}"), border),
    )
}

/// `color_graph_family`: the fill and border colours of a family node: divorced when a divorce event has the family or primary role, else by relationship type.
pub fn color_graph_family(db: &dyn ReadDb, family: &Family) -> (String, String) {
    for event_ref in family.get_event_ref_list() {
        let Some(event) = event_ref
            .r#ref
            .as_deref()
            .and_then(|h| db.get_event_from_handle(h).ok())
        else {
            continue;
        };
        let role = event_ref.get_role();
        if event.get_type().value() == EventType::DIVORCE && (role.is_family() || role.is_primary())
        {
            return (
                scheme_color("colors.family-divorced"),
                scheme_color("colors.border-family-divorced"),
            );
        }
    }
    let family_color = match family.get_relationship().value() {
        FamilyRelType::MARRIED => scheme_color("colors.family-married"),
        FamilyRelType::UNMARRIED => scheme_color("colors.family-unmarried"),
        FamilyRelType::CIVIL_UNION => scheme_color("colors.family-civil-union"),
        FamilyRelType::UNKNOWN => scheme_color("colors.family-unknown"),
        _ => scheme_color("colors.family"),
    };
    (family_color, scheme_color("colors.border-family"))
}

/// A `#rrggbb` colour as GPUI's `rgb` takes it; black when it does not parse.
pub fn hex(color: &str) -> u32 {
    u32::from_str_radix(color.trim_start_matches('#'), 16).unwrap_or(0)
}
