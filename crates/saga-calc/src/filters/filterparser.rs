//! Port of gramps/gen/filters/_filterparser.py: the SAX handler that reads `custom_filters.xml` into a [`FilterList`].
//!
//! Gramps adds a filter to the list when its start tag is read, then adds its rules to it; Saga adds it once its end tag is read, or when the document stops, which gives the same list. Gramps finds a rule class by evaluating its name as Python (`rules.person.HasIdOf`), then by its last part in the module of the namespace; Saga reads the names of the form `rules.Name` and `rules.module.Name` the first way, and every name the second way. Gramps prints its warnings; Saga keeps them in [`FilterList::messages`]. Gramps adds a `<rule>` that follows a `</filter>` to that filter; Saga raises the `AttributeError` Gramps raises for a rule before any filter. See `port/notes.md`, M6.

use std::sync::Arc;

use crate::filters::filterlist::FilterList;
use crate::filters::genericfilter::{GenericFilter, Namespace};
use crate::filters::rules::{self, Rule, RuleClass};
use crate::filters::{Error, tr};

/// `FilterParser`.
pub struct FilterParser<'a> {
    gfilter_list: &'a FilterList,
    /// `f`, until its end tag.
    f: Option<GenericFilter>,
    /// Whether a filter was read: Gramps keeps `f` after its end tag.
    f_name: Option<String>,
    r: Option<&'static RuleClass>,
    a: Vec<String>,
    /// The rule whose argument list is `a`: Gramps makes a rule with the parser's list itself, so the `<arg>` of a following rule whose class is not found, which Gramps adds to that list, become arguments of that rule.
    alias: Option<Arc<dyn Rule>>,
    namespace: String,
    use_regex: bool,
    use_case: bool,
}

/// `attrs[name]`, a `KeyError` when it is not there.
fn attr<'t>(attrs: &'t [(String, String)], name: &str) -> Result<&'t str, Error> {
    find(attrs, name).ok_or_else(|| Error::raise("KeyError", format!("'{name}'")))
}

fn find<'t>(attrs: &'t [(String, String)], name: &str) -> Option<&'t str> {
    attrs
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

impl<'a> FilterParser<'a> {
    /// `FilterParser(gfilter_list)`.
    pub fn new(gfilter_list: &'a FilterList) -> Self {
        FilterParser {
            gfilter_list,
            f: None,
            f_name: None,
            r: None,
            a: Vec::new(),
            alias: None,
            namespace: "Person".to_owned(),
            use_regex: false,
            use_case: false,
        }
    }

    /// Add the filter being read to the list.
    fn flush(&mut self) {
        if let Some(f) = self.f.take() {
            self.gfilter_list.add(&self.namespace, Arc::new(f));
        }
    }

    /// The end of the document: add the filter being read.
    pub fn finish(&mut self) {
        self.flush();
    }

    /// The name of the current filter, for the messages.
    fn filter_name(&self) -> Result<String, Error> {
        self.f_name
            .clone()
            .ok_or_else(|| Error::attribute("NoneType", "get_name"))
    }

    /// `startElement`.
    pub fn start_element(&mut self, tag: &str, attrs: &[(String, String)]) -> Result<(), Error> {
        match tag {
            "object" => {
                self.flush();
                self.namespace = find(attrs, "type").unwrap_or("generic").to_owned();
                if self.namespace == "MediaObject" {
                    self.namespace = "Media".to_owned();
                }
            }
            "filter" => {
                self.flush();
                let namespace = Namespace::from_name(&self.namespace).ok_or_else(|| {
                    Error::raise("TypeError", "'NoneType' object is not callable")
                })?;
                let mut f = GenericFilter::new(namespace);
                let name = attr(attrs, "name")?;
                f.set_name(name);
                if let Some(function) = find(attrs, "function") {
                    let op = match crate::filters::rules::py_int(function) {
                        Ok(0) => "and".to_owned(),
                        Ok(_) => "or".to_owned(),
                        Err(_) if function == "xor" => "one".to_owned(),
                        Err(_) => function.to_owned(),
                    };
                    f.set_logical_op(&op)?;
                }
                if let Some(invert) = find(attrs, "invert") {
                    f.set_invert(!invert.is_empty());
                }
                if let Some(comment) = find(attrs, "comment") {
                    f.set_comment(comment);
                }
                self.f_name = Some(name.to_owned());
                self.f = Some(f);
            }
            "rule" => {
                self.use_regex = find(attrs, "use_regex") == Some("True");
                self.use_case = find(attrs, "use_case") == Some("True");
                let save_name = attr(attrs, "class")?;
                self.r = match old_names_2_class(save_name) {
                    Some(class) => Some(class),
                    None => match self.resolve(save_name) {
                        Some(class) => Some(class),
                        None => {
                            let message = format!(
                                "ERROR: Filter rule '{save_name}' in filter '{}' not found!",
                                self.filter_name()?
                            );
                            self.gfilter_list.message(message);
                            self.r = None;
                            return Ok(());
                        }
                    },
                };
                self.a = Vec::new();
                self.alias = None;
            }
            "arg" => {
                self.a.push(attr(attrs, "value")?.to_owned());
                if let Some(rule) = &self.alias {
                    rule.set_list(self.a.clone());
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The class of `exec('self.r = %s' % save_name)`, or of `rules.<namespace>.<last part of the name>`.
    fn resolve(&self, save_name: &str) -> Option<&'static RuleClass> {
        let parts: Vec<&str> = save_name.split('.').collect();
        let direct = match parts.as_slice() {
            ["rules", name] => rules::lookup("", name),
            ["rules", module, name] => rules::lookup(module, name),
            _ => None,
        };
        direct.or_else(|| {
            let last_name = parts.last()?;
            rules::lookup(&self.namespace.to_lowercase(), last_name)
        })
    }

    /// `endElement`: make the rule of a `</rule>` and add it to the filter.
    pub fn end_element(&mut self, tag: &str) -> Result<(), Error> {
        if tag == "filter" {
            self.flush();
        }
        if tag != "rule" {
            return Ok(());
        }
        let Some(r) = self.r else {
            return Ok(());
        };
        if r.labels.len() != self.a.len() {
            self.upgrade(r);
        }
        let nlabels = r.labels.len();
        let rule = if nlabels < self.a.len() {
            self.gfilter_list.message(
                tr("WARNING: Too many arguments in filter '%s'!\nTrying to load with subset of arguments.")
                    .replacen("%s", &self.filter_name()?, 1),
            );
            self.alias = None;
            r.new_rule(self.a[..nlabels].to_vec(), self.use_regex, self.use_case)
        } else {
            if nlabels > self.a.len() {
                self.gfilter_list.message(
                    tr("WARNING: Too few arguments in filter '%s'!\n         Trying to load anyway in the hope this will be upgraded.")
                        .replacen("%s", &self.filter_name()?, 1),
                );
            }
            let rule = r.new_rule(self.a.clone(), self.use_regex, self.use_case);
            self.alias = (rule.list() == self.a).then(|| rule.clone());
            rule
        };
        match self.f.as_mut() {
            Some(f) => f.add_rule(rule),
            None => return Err(Error::attribute("NoneType", "add_rule")),
        }
        Ok(())
    }

    /// `__upgrade`: the arguments of rules saved by older versions of Gramps.
    fn upgrade(&mut self, r: &RuleClass) {
        let a = &self.a;
        let s = |i: usize| a[i].clone();
        if r.is("place", "HasPlace") && a.len() == 8 {
            self.a = vec![
                s(0),
                s(1),
                String::new(),
                s(4),
                s(5),
                s(6),
                s(7),
                s(3),
                s(2),
            ];
        }
        let a = &self.a;
        let s = |i: usize| a[i].clone();
        if r.is("person", "HasNameOf") && a.len() == 7 {
            self.a = vec![
                s(0),
                s(1),
                s(3),
                s(2),
                s(6),
                String::new(),
                s(4),
                String::new(),
                String::new(),
                s(5),
                String::new(),
                "0".to_owned(),
            ];
        }
        let name_rules = [
            ("person", "HasNameOf"),
            ("family", "FatherHasNameOf"),
            ("family", "MotherHasNameOf"),
            ("family", "ChildHasNameOf"),
        ];
        if name_rules.iter().any(|(m, n)| r.is(m, n)) && self.a.len() == 12 {
            self.use_regex = self.a[11] == "1";
            self.a.truncate(11);
        }
        if r.is("person", "HasTextMatchingSubstringOf") && self.a.len() == 3 {
            self.use_regex = self.a[2] == "1";
            self.a.truncate(2);
        }
        if r.is("person", "HasEvent") && self.a.len() == 5 {
            self.a.push("1".to_owned());
        }
        if r.is("place", "IsEnclosedBy") && self.a.len() == 1 {
            self.a.push("0".to_owned());
        }
    }
}

/// `old_names_2_class`: the rule classes of the names Gramps wrote before it wrote class names.
fn old_names_2_class(name: &str) -> Option<&'static RuleClass> {
    let class = match name {
        "Everyone" => "Everyone",
        "Is default person" => "IsDefaultPerson",
        "Is bookmarked person" => "IsBookmarked",
        "Has the Id" => "HasIdOf",
        "Has a name" => "HasNameOf",
        "Has the relationships" => "HasRelationship",
        "Has the death" => "HasDeath",
        "Has the birth" => "HasBirth",
        "Is a descendant of" => "IsDescendantOf",
        "Is a descendant family member of" => "IsDescendantFamilyOf",
        "Is a descendant of filter match" => "IsDescendantOfFilterMatch",
        "Is a descendant of person not more than N generations away" => {
            "IsLessThanNthGenerationDescendantOf"
        }
        "Is a descendant of person at least N generations away"
        | "Is an descendant of person at least N generations away" => {
            "IsMoreThanNthGenerationDescendantOf"
        }
        "Is a child of filter match" => "IsChildOfFilterMatch",
        "Is an ancestor of" => "IsAncestorOf",
        "Is an ancestor of filter match" => "IsAncestorOfFilterMatch",
        "Is an ancestor of person not more than N generations away" => {
            "IsLessThanNthGenerationAncestorOf"
        }
        "Is an ancestor of person at least N generations away" => {
            "IsMoreThanNthGenerationAncestorOf"
        }
        "Is a parent of filter match" => "IsParentOfFilterMatch",
        "Has a common ancestor with" => "HasCommonAncestorWith",
        "Has a common ancestor with filter match" => "HasCommonAncestorWithFilterMatch",
        "Is a female" => "IsFemale",
        "Is a male" => "IsMale",
        "Has the personal event" => "HasEvent",
        "Has the family event" => "HasFamilyEvent",
        "Has the personal attribute" => "HasAttribute",
        "Has the family attribute" => "HasFamilyAttribute",
        "Has source of" | "Matches the filter named" => "HasSourceOf",
        "Is spouse of filter match" => "IsSpouseOfFilterMatch",
        "Is a sibling of filter match" => "IsSiblingOfFilterMatch",
        "Relationship path between two people" => "RelationshipPathBetween",
        "Relationship paths between a person and a list of people" => "DeepRelationshipPathBetween",
        "People who were adopted" => "HaveAltFamilies",
        "People who have images" => "HavePhotos",
        "People with children" => "HaveChildren",
        "People with incomplete names" => "IncompleteNames",
        "People with no marriage records" => "NeverMarried",
        "People with multiple marriage records" => "MultipleMarriages",
        "People without a birth date" => "NoBirthdate",
        "People with incomplete events" => "PersonWithIncompleteEvent",
        "Families with incomplete events" => "FamilyWithIncompleteEvent",
        "People probably alive" => "ProbablyAlive",
        "People marked private" => "PeoplePrivate",
        "People marked public" => "PeoplePublic",
        "Witnesses" => "IsWitness",
        "Has text matching substring of" => "HasTextMatchingSubstringOf",
        _ => return None,
    };
    rules::lookup("person", class)
}
