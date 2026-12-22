//! Port of gramps/gen/filters/_genericfilter.py: a filter, a list of rules joined by a logical operator, for the objects of one namespace.
//!
//! Gramps has one class per namespace (`GenericFilter` for people, `GenericFamilyFilter`, `GenericEventFilter` and so on), which differ only in the table they read; here one [`GenericFilter`] carries its [`Namespace`]. The objects a rule is applied to are an [`Obj`], as Python passes any object to `apply_to_one`.
//!
//! Gramps applies a filter to a Python set of handles and returns the matches in the set's order, which is not stable from one run to the next; Saga returns them in handle order. The `user` argument, which only reports progress, is not ported. See `port/notes.md`, M6.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use saga_db::DbError;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::src::Source;

use crate::dbread::ReadDb;
use crate::filters::optimizer::Optimizer;
use crate::filters::rules::Rule;
use crate::filters::{Error, tr};

/// The namespace of a filter: the table its objects come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Namespace {
    Person,
    Family,
    Event,
    Source,
    Citation,
    Place,
    Media,
    Repository,
    Note,
}

impl Namespace {
    /// Every namespace, in the order of `GenericFilterFactory`.
    pub const ALL: [Namespace; 9] = [
        Namespace::Person,
        Namespace::Family,
        Namespace::Event,
        Namespace::Source,
        Namespace::Citation,
        Namespace::Place,
        Namespace::Media,
        Namespace::Repository,
        Namespace::Note,
    ];

    /// `GenericFilterFactory(namespace)`: the namespace of that name, `None` for any other.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|ns| ns.name() == name)
    }

    /// The name of the namespace, as `custom_filters.xml` writes it.
    pub fn name(self) -> &'static str {
        match self {
            Namespace::Person => "Person",
            Namespace::Family => "Family",
            Namespace::Event => "Event",
            Namespace::Source => "Source",
            Namespace::Citation => "Citation",
            Namespace::Place => "Place",
            Namespace::Media => "Media",
            Namespace::Repository => "Repository",
            Namespace::Note => "Note",
        }
    }

    /// `get_all_handles`.
    pub fn get_all_handles(self, db: &dyn ReadDb) -> Vec<Handle> {
        match self {
            Namespace::Person => db.get_person_handles(),
            Namespace::Family => db.get_family_handles(),
            Namespace::Event => db.get_event_handles(),
            Namespace::Source => db.get_source_handles(),
            Namespace::Citation => db.get_citation_handles(),
            Namespace::Place => db.get_place_handles(),
            Namespace::Media => db.get_media_handles(),
            Namespace::Repository => db.get_repository_handles(),
            Namespace::Note => db.get_note_handles(),
        }
    }

    /// `get_object`, or `find_from_handle`.
    pub fn get_object(self, db: &dyn ReadDb, handle: &str) -> Result<Obj, DbError> {
        Ok(match self {
            Namespace::Person => Obj::Person(db.get_person_from_handle(handle)?),
            Namespace::Family => Obj::Family(db.get_family_from_handle(handle)?),
            Namespace::Event => Obj::Event(db.get_event_from_handle(handle)?),
            Namespace::Source => Obj::Source(db.get_source_from_handle(handle)?),
            Namespace::Citation => Obj::Citation(db.get_citation_from_handle(handle)?),
            Namespace::Place => Obj::Place(db.get_place_from_handle(handle)?),
            Namespace::Media => Obj::Media(db.get_media_from_handle(handle)?),
            Namespace::Repository => Obj::Repository(db.get_repository_from_handle(handle)?),
            Namespace::Note => Obj::Note(db.get_note_from_handle(handle)?),
        })
    }

    /// `get_number`.
    pub fn get_number(self, db: &dyn ReadDb) -> usize {
        match self {
            Namespace::Person => db.get_number_of_people(),
            Namespace::Family => db.get_number_of_families(),
            Namespace::Event => db.get_number_of_events(),
            Namespace::Source => db.get_number_of_sources(),
            Namespace::Citation => db.get_number_of_citations(),
            Namespace::Place => db.get_number_of_places(),
            Namespace::Media => db.get_number_of_media(),
            Namespace::Repository => db.get_number_of_repositories(),
            Namespace::Note => db.get_number_of_notes(),
        }
    }

    /// The handles of `get_tree_cursor`, in its order. Only the citation and place filters override it: the others read the people, as `GenericFilter` does.
    pub fn tree_handles(self, db: &dyn ReadDb) -> Result<Vec<Handle>, DbError> {
        fn handles<T: BasicPrimaryObject>(
            items: crate::dbread::DbIter<'_, Result<T, DbError>>,
        ) -> Result<Vec<Handle>, DbError> {
            items
                .map(|item| item.map(|obj| obj.handle().cloned().unwrap_or_default()))
                .collect()
        }
        match self {
            Namespace::Citation => handles(db.iter_citations()),
            Namespace::Place => place_tree_handles(db),
            _ => handles(db.iter_people()),
        }
    }
}

/// `_iter_raw_place_tree_data` of gramps/plugins/db/dbapi/dbapi.py over [`ReadDb`], so that a filter over a proxy reads it too (`DbGeneric::iter_raw_place_tree_data` is the database's own): the places enclosed by no place, then depth first the places they enclose, each level in table order. A place is enclosed by the place of its first place reference, as the `enclosed_by` column holds.
fn place_tree_handles(db: &dyn ReadDb) -> Result<Vec<Handle>, DbError> {
    let mut enclosed: HashMap<String, Vec<Handle>> = HashMap::new();
    for place in db.iter_places() {
        let place = place?;
        let by = place
            .placeref_list
            .first()
            .and_then(|r| r.r#ref.clone())
            .unwrap_or_default();
        enclosed
            .entry(by)
            .or_default()
            .push(place.handle.clone().unwrap_or_default());
    }
    let mut out = Vec::new();
    let mut to_do = vec![String::new()];
    while let Some(handle) = to_do.pop() {
        for child in enclosed.get(&handle).into_iter().flatten() {
            to_do.push(child.clone());
            out.push(child.clone());
        }
    }
    Ok(out)
}

/// An object a filter or a rule is applied to.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // One object at a time: boxing would cost an allocation for nothing.
pub enum Obj {
    Person(Person),
    Family(Family),
    Event(Event),
    Source(Source),
    Citation(Citation),
    Place(Place),
    Media(Media),
    Repository(Repository),
    Note(Note),
}

impl Obj {
    /// The object as a primary object.
    pub fn primary(&self) -> &dyn BasicPrimaryObject {
        match self {
            Obj::Person(o) => o,
            Obj::Family(o) => o,
            Obj::Event(o) => o,
            Obj::Source(o) => o,
            Obj::Citation(o) => o,
            Obj::Place(o) => o,
            Obj::Media(o) => o,
            Obj::Repository(o) => o,
            Obj::Note(o) => o,
        }
    }

    /// The Python class name of the object.
    pub fn class_name(&self) -> &'static str {
        self.primary().class_name()
    }

    /// `obj.handle`.
    pub fn handle(&self) -> Handle {
        self.primary().handle().cloned().unwrap_or_default()
    }

    /// The `AttributeError` of an attribute this object does not have.
    pub fn no_attribute(&self, attribute: &str) -> Error {
        Error::attribute(self.class_name(), attribute)
    }

    /// `obj.note_list`.
    pub fn note_list(&self) -> Result<&Vec<Handle>, Error> {
        match self {
            Obj::Person(o) => Ok(&o.note_list),
            Obj::Family(o) => Ok(&o.note_list),
            Obj::Event(o) => Ok(&o.note_list),
            Obj::Source(o) => Ok(&o.note_list),
            Obj::Citation(o) => Ok(&o.note_list),
            Obj::Place(o) => Ok(&o.note_list),
            Obj::Media(o) => Ok(&o.note_list),
            Obj::Repository(o) => Ok(&o.note_list),
            Obj::Note(_) => Err(self.no_attribute("note_list")),
        }
    }

    /// The object as a `CitationBase`.
    pub fn citation_base(&self) -> Result<&dyn saga_model::citationbase::CitationBase, Error> {
        match self {
            Obj::Person(o) => Ok(o),
            Obj::Family(o) => Ok(o),
            Obj::Event(o) => Ok(o),
            Obj::Place(o) => Ok(o),
            Obj::Media(o) => Ok(o),
            _ => Err(self.no_attribute("citation_list")),
        }
    }

    /// `obj.citation_list`.
    pub fn citation_list(&self) -> Result<&Vec<Handle>, Error> {
        Ok(self.citation_base()?.citation_list())
    }

    /// `len(obj.media_list)`.
    pub fn media_count(&self) -> Result<usize, Error> {
        match self {
            Obj::Person(o) => Ok(o.media_list.len()),
            Obj::Family(o) => Ok(o.media_list.len()),
            Obj::Event(o) => Ok(o.media_list.len()),
            Obj::Source(o) => Ok(o.media_list.len()),
            Obj::Citation(o) => Ok(o.media_list.len()),
            Obj::Place(o) => Ok(o.media_list.len()),
            _ => Err(self.no_attribute("media_list")),
        }
    }

    /// `len(obj.lds_ord_list)`.
    pub fn lds_count(&self) -> Result<usize, Error> {
        match self {
            Obj::Person(o) => Ok(o.lds_ord_list.len()),
            Obj::Family(o) => Ok(o.lds_ord_list.len()),
            _ => Err(self.no_attribute("lds_ord_list")),
        }
    }

    /// `[x.ref for x in obj.event_ref_list]`, an unset reference as the empty handle.
    pub fn event_handles(&self) -> Result<Vec<Handle>, Error> {
        let refs = match self {
            Obj::Person(o) => &o.event_ref_list,
            Obj::Family(o) => &o.event_ref_list,
            _ => return Err(self.no_attribute("event_ref_list")),
        };
        Ok(refs
            .iter()
            .map(|r| r.r#ref.clone().unwrap_or_default())
            .collect())
    }
}

/// `logical_op`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogicalOp {
    #[default]
    And,
    Or,
    One,
}

impl LogicalOp {
    /// The operator of that name, as `custom_filters.xml` writes it.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "and" => Some(LogicalOp::And),
            "or" => Some(LogicalOp::Or),
            "one" => Some(LogicalOp::One),
            _ => None,
        }
    }

    /// The name of the operator.
    pub fn name(self) -> &'static str {
        match self {
            LogicalOp::And => "and",
            LogicalOp::Or => "or",
            LogicalOp::One => "one",
        }
    }
}

/// `GenericFilter` and its subclasses for the other namespaces; `DeferredFilter` and `DeferredFamilyFilter` when it has a `name_pair`.
#[derive(Debug, Clone)]
pub struct GenericFilter {
    /// The namespace: the class of the filter.
    pub namespace: Namespace,
    /// `need_param`.
    pub need_param: i64,
    /// `flist`: the rules, shared with the filters they were copied to.
    pub flist: Vec<Arc<dyn Rule>>,
    /// `name`.
    pub name: String,
    /// `comment`.
    pub comment: String,
    /// `logical_op`.
    pub logical_op: LogicalOp,
    /// `invert`.
    pub invert: bool,
    /// `name_pair` of a deferred filter: a message and the name it is formatted with.
    pub name_pair: Option<(String, String)>,
}

impl GenericFilter {
    /// `GenericFilterFactory(namespace)()`.
    pub fn new(namespace: Namespace) -> Self {
        GenericFilter {
            namespace,
            need_param: 0,
            flist: Vec::new(),
            name: String::new(),
            comment: String::new(),
            logical_op: LogicalOp::And,
            invert: false,
            name_pair: None,
        }
    }

    /// `GenericFilter(source)`: a copy that shares the rules of `source`.
    pub fn from_source(source: &GenericFilter) -> Self {
        GenericFilter {
            name_pair: None,
            ..source.clone()
        }
    }

    /// `DeferredFilter(filter_name, person_name)`, or `DeferredFamilyFilter` for the family namespace: a filter whose name is `filter_name` translated and formatted with the name.
    pub fn deferred(namespace: Namespace, filter_name: &str, name: &str) -> Self {
        GenericFilter {
            name_pair: Some((filter_name.to_owned(), name.to_owned())),
            ..GenericFilter::new(namespace)
        }
    }

    /// `match`: whether the object of the handle matches, the rules prepared for it alone.
    pub fn matches(&self, handle: &str, db: &dyn ReadDb) -> Result<bool, Error> {
        let obj = self.namespace.get_object(db, handle)?;
        for rule in &self.flist {
            rule.requestprepare(db)?;
        }
        let results = self.apply_to_one(db, &obj)?;
        for rule in &self.flist {
            rule.requestreset();
        }
        Ok(results)
    }

    /// `is_empty`: no rule, or only a rule that matches everything and is not inverted.
    pub fn is_empty(&self) -> bool {
        self.flist.is_empty() || (self.flist.len() == 1 && self.flist[0].is_empty() && !self.invert)
    }

    /// `set_logical_op`: an `Exception` for an operator that is not `and`, `or` or `one`.
    pub fn set_logical_op(&mut self, val: &str) -> Result<(), Error> {
        self.logical_op = LogicalOp::from_name(val)
            .ok_or_else(|| Error::raise("Exception", format!("invalid operator: '{val}'")))?;
        Ok(())
    }

    /// `get_logical_op`.
    pub fn get_logical_op(&self) -> &'static str {
        self.logical_op.name()
    }

    /// `set_invert`.
    pub fn set_invert(&mut self, val: bool) {
        self.invert = val;
    }

    /// `get_invert`.
    pub fn get_invert(&self) -> bool {
        self.invert
    }

    /// `get_name`: the name, or for a deferred filter its message translated through `glocale` and formatted with its name.
    pub fn get_name(&self) -> String {
        match &self.name_pair {
            Some((message, name)) if !name.is_empty() => tr(message).replacen("%s", name, 1),
            Some((message, _)) => tr(message),
            None => self.name.clone(),
        }
    }

    /// `set_name`.
    pub fn set_name(&mut self, name: &str) {
        self.name = name.to_owned();
    }

    /// `set_comment`.
    pub fn set_comment(&mut self, comment: &str) {
        self.comment = comment.to_owned();
    }

    /// `get_comment`.
    pub fn get_comment(&self) -> &str {
        &self.comment
    }

    /// `add_rule`.
    pub fn add_rule(&mut self, rule: Arc<dyn Rule>) {
        self.flist.push(rule);
    }

    /// `delete_rule`: the first rule that is this one.
    pub fn delete_rule(&mut self, rule: &Arc<dyn Rule>) -> Result<(), Error> {
        let index = self
            .flist
            .iter()
            .position(|r| Arc::ptr_eq(r, rule))
            .ok_or_else(|| Error::raise("ValueError", "list.remove(x): x not in list"))?;
        self.flist.remove(index);
        Ok(())
    }

    /// `set_rules`.
    pub fn set_rules(&mut self, rules: Vec<Arc<dyn Rule>>) {
        self.flist = rules;
    }

    /// `get_rules`.
    pub fn get_rules(&self) -> &[Arc<dyn Rule>] {
        &self.flist
    }

    /// `get_all_handles`.
    pub fn get_all_handles(&self, db: &dyn ReadDb) -> Vec<Handle> {
        self.namespace.get_all_handles(db)
    }

    /// `get_number`.
    pub fn get_number(&self, db: &dyn ReadDb) -> usize {
        self.namespace.get_number(db)
    }

    /// `and_test`.
    pub fn and_test(db: &dyn ReadDb, obj: &Obj, flist: &[Arc<dyn Rule>]) -> Result<bool, Error> {
        for rule in flist {
            if !rule.apply_to_one(db, obj)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `one_test`.
    pub fn one_test(db: &dyn ReadDb, obj: &Obj, flist: &[Arc<dyn Rule>]) -> Result<bool, Error> {
        let mut found_one = false;
        for rule in flist {
            if rule.apply_to_one(db, obj)? {
                if found_one {
                    return Ok(false);
                }
                found_one = true;
            }
        }
        Ok(found_one)
    }

    /// `or_test`.
    pub fn or_test(db: &dyn ReadDb, obj: &Obj, flist: &[Arc<dyn Rule>]) -> Result<bool, Error> {
        for rule in flist {
            if rule.apply_to_one(db, obj)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn logical_test(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        match self.logical_op {
            LogicalOp::And => Self::and_test(db, obj, &self.flist),
            LogicalOp::Or => Self::or_test(db, obj, &self.flist),
            LogicalOp::One => Self::one_test(db, obj, &self.flist),
        }
    }

    /// `apply_to_one`: whether the object matches the filter, its rules already prepared.
    pub fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        Ok(self.logical_test(db, obj)? != self.invert)
    }

    /// `apply_logical_op_to_all`: the matches among the possible handles, skipping those the optimizer rules out.
    fn apply_logical_op_to_all(
        &self,
        db: &dyn ReadDb,
        possible_handles: &BTreeSet<Handle>,
    ) -> Result<Vec<Handle>, Error> {
        let optimizer = Optimizer::new(self);
        let (handles_in, handles_out) = optimizer.compute_potential_handles_for_filter(self);
        let mut final_list = Vec::new();
        for handle in possible_handles {
            if handles_in.as_ref().is_some_and(|set| !set.contains(handle)) {
                continue;
            }
            if handles_out.as_ref().is_some_and(|set| set.contains(handle)) {
                continue;
            }
            let obj = self.namespace.get_object(db, handle)?;
            if self.logical_test(db, &obj)? != self.invert {
                final_list.push(obj.handle());
            }
        }
        Ok(final_list)
    }

    /// `apply(db)`, `apply(db, id_list)` and `apply(db, tree=True)`: the handles of the matches, among `id_list` or the whole table.
    pub fn apply(
        &self,
        db: &dyn ReadDb,
        id_list: Option<&[Handle]>,
        tree: bool,
    ) -> Result<Vec<Handle>, Error> {
        for rule in &self.flist {
            rule.requestprepare(db)?;
        }
        let res = if let Some(id_list) = id_list {
            let possible: BTreeSet<Handle> = id_list.iter().cloned().collect();
            self.apply_logical_op_to_all(db, &possible)?
        } else if tree {
            let tree_handles = self.namespace.tree_handles(db)?;
            let possible: BTreeSet<Handle> = tree_handles.iter().cloned().collect();
            let res = self.apply_logical_op_to_all(db, &possible)?;
            let mut keyed: Vec<(usize, Handle)> = res
                .into_iter()
                .map(|h| (tree_handles.iter().position(|t| *t == h).unwrap_or(0), h))
                .collect();
            keyed.sort_by_key(|(index, _)| *index);
            keyed.into_iter().map(|(_, h)| h).collect()
        } else {
            let possible: BTreeSet<Handle> = self.get_all_handles(db).into_iter().collect();
            self.apply_logical_op_to_all(db, &possible)?
        };
        for rule in &self.flist {
            rule.requestreset();
        }
        Ok(res)
    }

    /// `apply(db, id_list, tupleind)`: the tuples of `id_list` whose item `tupleind` is the handle of a match, in the order of `id_list`. An `IndexError` when a tuple is too short.
    pub fn apply_tuples(
        &self,
        db: &dyn ReadDb,
        id_list: &[Vec<String>],
        tupleind: usize,
    ) -> Result<Vec<Vec<String>>, Error> {
        for rule in &self.flist {
            rule.requestprepare(db)?;
        }
        let mut handle_tuple: HashMap<&str, &Vec<String>> = HashMap::new();
        for data in id_list {
            let handle = data.get(tupleind).ok_or_else(Error::index)?;
            handle_tuple.insert(handle, data);
        }
        let possible: BTreeSet<Handle> = handle_tuple.keys().map(|h| (*h).to_owned()).collect();
        let res = self.apply_logical_op_to_all(db, &possible)?;
        let mut keyed: Vec<(usize, Vec<String>)> = res
            .iter()
            .map(|handle| {
                let data = handle_tuple[handle.as_str()];
                let index = id_list.iter().position(|x| x == data).unwrap_or(0);
                (index, data.clone())
            })
            .collect();
        keyed.sort_by_key(|(index, _)| *index);
        for rule in &self.flist {
            rule.requestreset();
        }
        Ok(keyed.into_iter().map(|(_, data)| data).collect())
    }
}
