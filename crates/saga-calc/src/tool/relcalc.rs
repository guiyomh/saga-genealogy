//! Port of gramps/plugins/tool/relcalc.py
//!
//! "Relationship Calculator": how a person is related to the active person. `RelCalc.on_apply_clicked` builds the text of the window from `get_all_relationships`; the window, its person list and its configuration are left to the interface.

use saga_model::person::Person;

use super::{ToolError, display, tr};
use crate::dbread::ReadDb;
use crate::relationship::RelationshipCalculator;

/// `_("Relationship calculator: %(person_name)s")`: the window's title, with the active person's name, or none.
pub fn title(person: Option<&Person>) -> Result<String, ToolError> {
    let name = match person {
        Some(person) => display(person)?,
        None => String::new(),
    };
    Ok(tr("Relationship calculator: %(person_name)s").replace("%(person_name)s", &name))
}

/// `on_apply_clicked`: the text Gramps shows for `other_person` against the active `person`, one line per relationship, each ending in a newline.
pub fn relationship_text(
    db: &dyn ReadDb,
    calculator: &mut RelationshipCalculator,
    person: &Person,
    other_person: &Person,
) -> Result<String, ToolError> {
    let (rel_strings, common_an) =
        calculator.get_all_relationships(db, Some(person), other_person)?;
    let p1 = display(person)?;
    let p2 = display(other_person)?;
    let mut text: Vec<(String, String)> = Vec::new();
    if person.handle == other_person.handle {
        let rstr = tr("%(person)s and %(active_person)s are the same person.")
            .replace("%(person)s", &p1)
            .replace("%(active_person)s", &p2);
        text.push((rstr, String::new()));
    } else if rel_strings.is_empty() {
        let rstr = tr("%(person)s and %(active_person)s are not related.")
            .replace("%(person)s", &p2)
            .replace("%(active_person)s", &p1);
        text.push((rstr, String::new()));
    }
    for (rel_string, common) in rel_strings.iter().zip(&common_an) {
        let rstr = tr("%(person)s is the %(relationship)s of %(active_person)s.")
            .replace("%(person)s", &p2)
            .replace("%(relationship)s", rel_string)
            .replace("%(active_person)s", &p1);
        let commontext = match common.len() {
            1 => {
                let ancestor = db.get_person_from_handle(&common[0])?;
                if Some(&common[0]) == other_person.handle.as_ref()
                    || Some(&common[0]) == person.handle.as_ref()
                {
                    String::new()
                } else {
                    format!(
                        " {}",
                        tr("Their common ancestor is %s.").replace("%s", &display(&ancestor)?)
                    )
                }
            }
            2 => {
                let p1c = db.get_person_from_handle(&common[0])?;
                let p2c = db.get_person_from_handle(&common[1])?;
                format!(
                    " {}",
                    tr("Their common ancestors are %(ancestor1)s and %(ancestor2)s.")
                        .replace("%(ancestor1)s", &display(&p1c)?)
                        .replace("%(ancestor2)s", &display(&p2c)?)
                )
            }
            0 => String::new(),
            _ => {
                let mut commontext = format!(" {}", tr("Their common ancestors are: "));
                for (index, person_handle) in common.iter().enumerate() {
                    let ancestor = db.get_person_from_handle(person_handle)?;
                    if index > 0 {
                        commontext.push_str(", ");
                    }
                    commontext.push_str(&display(&ancestor)?);
                }
                commontext.push('.');
                commontext
            }
        };
        text.push((rstr, commontext));
    }
    Ok(text
        .iter()
        .map(|(rstr, commontext)| format!("{rstr} {commontext}\n"))
        .collect())
}
