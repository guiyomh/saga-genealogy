//! Port of gramps/gen/lib/surnamebase.py

use saga_i18n::glocale;
use serde_json::Value;

use crate::baseobj::{BaseObject, Equivalence, FromState, StateError, read};
use crate::secondaryobj::SecondaryObject;
use crate::surname::Surname;

/// Python `template % {"name": value, …}` for the `%(name)s` and `%%` conversions of the Gramps name templates. An unknown key is left as it is.
pub(crate) fn percent_named(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(pos) = rest.find('%') {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        if let Some(after) = tail.strip_prefix("%%") {
            out.push('%');
            rest = after;
            continue;
        }
        let named = tail.strip_prefix("%(").and_then(|inner| {
            let end = inner.find(")s")?;
            let (_, value) = args.iter().find(|(k, _)| *k == &inner[..end])?;
            Some((*value, &inner[end + 2..]))
        });
        if let Some((value, after)) = named {
            out.push_str(value);
            rest = after;
            continue;
        }
        out.push('%');
        rest = &tail[1..];
    }
    out.push_str(rest);
    out
}

/// `_("%(first)s %(second)s") % {"first": first, "second": second}`.
fn first_second(first: &str, second: &str) -> String {
    let template = glocale().gettext("%(first)s %(second)s", "");
    percent_named(&template, &[("first", first), ("second", second)])
}

/// Python `str.strip()`.
pub(crate) fn py_strip(s: &str) -> &str {
    s.trim_matches(crate::grampstype::is_python_space)
}

/// `SurnameBase`: an object with a list of surnames.
pub trait SurnameBase {
    /// The `surname_list` attribute.
    fn surname_list(&self) -> &Vec<Surname>;
    fn surname_list_mut(&mut self) -> &mut Vec<Surname>;

    /// `SurnameBase.serialize`.
    fn serialize_surname_list(&self) -> Value {
        Value::Array(
            self.surname_list()
                .iter()
                .map(BaseObject::serialize)
                .collect(),
        )
    }

    /// `SurnameBase.unserialize`.
    fn unserialize_surname_list(&mut self, data: &Value) -> Result<(), StateError> {
        let mut list = Vec::new();
        for item in read::array(data, "surname_list")? {
            let mut surname = Surname::default();
            surname.unserialize(item)?;
            list.push(surname);
        }
        *self.surname_list_mut() = list;
        Ok(())
    }

    /// `add_surname`.
    fn add_surname(&mut self, surname: Surname) {
        self.surname_list_mut().push(surname);
    }

    /// `remove_surname`: whether it was in the list. Gramps finds the object by identity (`Surname` has no `__eq__`); Saga names it by its position. See `port/notes.md`, M2.
    fn remove_surname(&mut self, index: usize) -> bool {
        let list = self.surname_list_mut();
        if index < list.len() {
            list.remove(index);
            true
        } else {
            false
        }
    }

    fn get_surname_list(&self) -> &Vec<Surname> {
        self.surname_list()
    }

    fn set_surname_list(&mut self, surname_list: Vec<Surname>) {
        *self.surname_list_mut() = surname_list;
    }

    /// `get_primary_surname`: the first primary surname, else the first surname; with no surname, Gramps sets the list to one new empty surname and returns it, hence `&mut self`.
    fn get_primary_surname(&mut self) -> &mut Surname {
        if self.surname_list().is_empty() {
            self.set_surname_list(vec![Surname::default()]);
        }
        let index = self
            .surname_list()
            .iter()
            .position(|s| s.primary)
            .unwrap_or(0);
        &mut self.surname_list_mut()[index]
    }

    /// `set_primary_surname`: the surname at `surnamenr` becomes the only primary one; nothing happens beyond the list.
    fn set_primary_surname(&mut self, surnamenr: usize) {
        let list = self.surname_list_mut();
        if surnamenr >= list.len() {
            return;
        }
        for surname in list.iter_mut() {
            surname.set_primary(false);
        }
        list[surnamenr].set_primary(true);
    }

    /// `_merge_surname_list`: each surname of the acquisition is merged into the first equivalent one among the surnames this object had before, or appended.
    fn merge_surname_list(&mut self, acquisition: &dyn SurnameBase) {
        let original = self.surname_list().len();
        for addendum in acquisition.get_surname_list() {
            let mut found = false;
            for i in 0..original {
                let surname = &mut self.surname_list_mut()[i];
                match surname.is_equivalent(addendum) {
                    Equivalence::Identical => {
                        found = true;
                        break;
                    }
                    Equivalence::Equal => {
                        surname.merge(addendum);
                        found = true;
                        break;
                    }
                    Equivalence::Different => {}
                }
            }
            if !found {
                self.surname_list_mut().push(addendum.clone());
            }
        }
    }

    /// `get_surname`: the fully formatted surname, from every surname with its prefix and connector.
    fn get_surname(&self) -> String {
        let mut totalsurn = String::new();
        for surn in self.surname_list() {
            let partsurn = surn.get_surname();
            let mut fsurn = if surn.get_prefix().is_empty() {
                partsurn.to_owned()
            } else {
                first_second(surn.get_prefix(), partsurn)
            };
            fsurn = py_strip(&fsurn).to_owned();
            if !surn.get_connector().is_empty() {
                fsurn = first_second(&fsurn, surn.get_connector());
            }
            fsurn = py_strip(&fsurn).to_owned();
            totalsurn = first_second(&totalsurn, &fsurn);
        }
        py_strip(&totalsurn).to_owned()
    }

    /// `get_primary`: the formatted primary surname, with its prefix; `&mut self` as `get_primary_surname`.
    fn get_primary(&mut self) -> String {
        let primary = self.get_primary_surname();
        let partsurn = primary.get_surname();
        let fsurn = if primary.get_prefix().is_empty() {
            partsurn.to_owned()
        } else {
            first_second(primary.get_prefix(), partsurn)
        };
        py_strip(&fsurn).to_owned()
    }

    /// `get_upper_surname`.
    fn get_upper_surname(&self) -> String {
        self.get_surname().to_uppercase()
    }

    /// `get_surnames`: the non-empty surnames, without prefix or connector.
    fn get_surnames(&self) -> Vec<String> {
        self.surname_list()
            .iter()
            .filter(|s| !s.get_surname().is_empty())
            .map(|s| s.get_surname().to_owned())
            .collect()
    }

    /// `get_prefixes`: the non-empty prefixes.
    fn get_prefixes(&self) -> Vec<String> {
        self.surname_list()
            .iter()
            .filter(|s| !s.get_prefix().is_empty())
            .map(|s| s.get_prefix().to_owned())
            .collect()
    }

    /// `get_connectors`: the non-empty connectors.
    fn get_connectors(&self) -> Vec<String> {
        self.surname_list()
            .iter()
            .filter(|s| !s.get_connector().is_empty())
            .map(|s| s.get_connector().to_owned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::percent_named;

    #[test]
    fn percent_named_substitutes_like_python() {
        assert_eq!(
            percent_named("%(first)s %(second)s", &[("first", "a"), ("second", "b")]),
            "a b"
        );
        assert_eq!(percent_named("100%% %(x)s", &[("x", "y")]), "100% y");
    }
}
