//! Port of gramps/gen/filters/rules/person/_hasgallery.py: the people with a number of media references, `HasGalleryBase` with `0` and `greater than` when it has no argument.

use std::sync::Arc;

use crate::filters::rules::hasgallerybase;
use crate::filters::rules::{Msg, Rule, RuleClass};

/// `rules.person.HavePhotos`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HavePhotos",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("People with <count> media"),
    description: Msg::tr("Matches people with a certain number of items in the gallery"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `HavePhotos(arg, use_regex, use_case)`: no argument is `["0", "greater than"]`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    let arg = if arg.is_empty() {
        vec!["0".to_owned(), "greater than".to_owned()]
    } else {
        arg
    };
    hasgallerybase::make(class, arg, use_regex, use_case)
}
