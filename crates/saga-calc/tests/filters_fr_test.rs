//! Rule labels that Gramps translates with a context (`_("Name:", "place")`), in French.

use std::collections::BTreeMap;

use saga_calc::filters::rules::{place, repository};
use saga_calc::grampslocale::GrampsLocale;

#[test]
fn labels_with_a_context_are_translated_with_it() {
    let vars: BTreeMap<String, String> = [("LANG".to_owned(), "fr_FR.UTF-8".to_owned())].into();
    let fr = GrampsLocale::from_vars(&vars);
    saga_i18n::set_glocale(fr.translation.clone());
    assert_eq!(place::hasdata::CLASS.labels[0].text(), "Nom du lieu :");
    assert_eq!(repository::hasrepo::CLASS.labels[0].text(), "Nom\u{a0}:");
}
