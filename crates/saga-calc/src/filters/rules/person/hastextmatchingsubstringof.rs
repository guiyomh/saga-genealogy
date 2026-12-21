//! Port of gramps/gen/filters/rules/person/_hastextmatchingsubstringof.py: the people whose records, or the records of their events, families, places and media, or the sources and citations that cite them, contain a text or match a regular expression.
//!
//! Gramps logs what `cache_sources` finds at the debug level; Saga has no logger yet, so it logs nothing, but it reads the argument the log message formats, which raises the same `IndexError` when there is none.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use saga_model::baseobj::{BaseObject, Handle};

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::person::person_of;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, py_int};
use crate::utils_db::get_source_and_citation_referents;

/// `rules.person.HasTextMatchingSubstringOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasTextMatchingSubstringOf",
    labels: &[Msg::tr("Substring:"), Msg::tr("Case sensitive:")],
    name: Msg::tr("People with records containing <substring>"),
    description: Msg::tr("Matches people whose records contain text matching a substring"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// The maps of the objects known to match, and `case_sensitive`, once prepared. Gramps also has a `source_map`, which nothing fills or reads.
#[derive(Debug, Default)]
struct State {
    person_map: HashSet<Handle>,
    event_map: HashSet<Handle>,
    repo_map: HashSet<Handle>,
    family_map: HashSet<Handle>,
    place_map: HashSet<Handle>,
    media_map: HashSet<Handle>,
    case_sensitive: bool,
}

/// `HasTextMatchingSubstringOf`, and `HasTextMatchingRegexpOf`, which prepares differently.
#[derive(Debug)]
pub struct HasTextMatchingSubstringOf {
    base: RuleBase,
    /// Whether this is `HasTextMatchingRegexpOf`, whose `prepare` neither reads the case argument nor caches the repositories.
    regexp_of: bool,
    state: Mutex<Option<State>>,
}

/// `HasTextMatchingSubstringOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    new(class, arg, use_regex, use_case, false)
}

/// The rule, as `HasTextMatchingRegexpOf` when `regexp_of`.
pub(crate) fn new(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
    regexp_of: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasTextMatchingSubstringOf {
        base: RuleBase::new(class, arg, use_regex, use_case),
        regexp_of,
        state: Mutex::new(None),
    })
}

impl HasTextMatchingSubstringOf {
    /// `match_object`.
    fn match_object(&self, state: &State, obj: &dyn BaseObject) -> Result<bool, Error> {
        let pattern = self.base.arg(0)?;
        if self.base.use_regex {
            obj.matches_regexp(&pattern, state.case_sensitive)
                .map_err(|err| Error::raise("re.error", err.to_string()))
        } else {
            Ok(obj.matches_string(&pattern, state.case_sensitive))
        }
    }

    /// `search_family`.
    fn search_family(
        &self,
        db: &dyn ReadDb,
        state: &mut State,
        handle: &str,
    ) -> Result<bool, Error> {
        if handle.is_empty() {
            return Ok(false);
        }
        if !state.family_map.contains(handle) {
            let family = db.get_family_from_handle(handle)?;
            let mut found = self.match_object(state, &family)?;
            if !found {
                for event_ref in &family.event_ref_list {
                    if self.search_event(
                        db,
                        state,
                        event_ref.r#ref.as_deref().unwrap_or_default(),
                    )? {
                        found = true;
                        break;
                    }
                }
                for media_ref in &family.media_list {
                    if self.search_media(
                        db,
                        state,
                        media_ref.r#ref.as_deref().unwrap_or_default(),
                    )? {
                        return Ok(true);
                    }
                }
            }
            if found {
                state.family_map.insert(handle.to_owned());
            }
        }
        Ok(state.family_map.contains(handle))
    }

    /// `search_event`.
    fn search_event(
        &self,
        db: &dyn ReadDb,
        state: &mut State,
        handle: &str,
    ) -> Result<bool, Error> {
        if handle.is_empty() {
            return Ok(false);
        }
        if !state.event_map.contains(handle) {
            let event = db.get_event_from_handle(handle)?;
            let mut found = self.match_object(state, &event)?;
            if !found {
                if !event.place.is_empty() && self.search_place(db, state, &event.place)? {
                    found = true;
                }
                for media_ref in &event.media_list {
                    if self.search_media(
                        db,
                        state,
                        media_ref.r#ref.as_deref().unwrap_or_default(),
                    )? {
                        return Ok(true);
                    }
                }
            }
            if found {
                state.event_map.insert(handle.to_owned());
            }
        }
        Ok(state.event_map.contains(handle))
    }

    /// `search_place`.
    fn search_place(
        &self,
        db: &dyn ReadDb,
        state: &mut State,
        handle: &str,
    ) -> Result<bool, Error> {
        if handle.is_empty() {
            return Ok(false);
        }
        if !state.place_map.contains(handle) {
            let place = db.get_place_from_handle(handle)?;
            if self.match_object(state, &place)? {
                state.place_map.insert(handle.to_owned());
            }
        }
        Ok(state.place_map.contains(handle))
    }

    /// `search_media`.
    fn search_media(
        &self,
        db: &dyn ReadDb,
        state: &mut State,
        handle: &str,
    ) -> Result<bool, Error> {
        if handle.is_empty() {
            return Ok(false);
        }
        if !state.media_map.contains(handle) {
            let media = db.get_media_from_handle(handle)?;
            if self.match_object(state, &media)? {
                state.media_map.insert(handle.to_owned());
            }
        }
        Ok(state.media_map.contains(handle))
    }

    /// `cache_repos`.
    fn cache_repos(&self, db: &dyn ReadDb, state: &mut State) -> Result<(), Error> {
        for repo in db.iter_repositories() {
            let repo = repo?;
            if self.match_object(state, &repo)? {
                state
                    .repo_map
                    .insert(repo.handle.clone().unwrap_or_default());
            }
        }
        Ok(())
    }

    /// `cache_sources`.
    fn cache_sources(&self, db: &dyn ReadDb, state: &mut State) -> Result<(), Error> {
        for source in db.iter_sources() {
            let source = source?;
            let mut found = self.match_object(state, &source)?;
            // The argument the debug message formats.
            self.base.arg(0)?;
            if !found
                && source.reporef_list.iter().any(|reporef| {
                    state
                        .repo_map
                        .contains(reporef.r#ref.as_deref().unwrap_or_default())
                })
            {
                found = true;
            }
            let source_handle = source.handle.clone().unwrap_or_default();
            let (_, citation_referents_list) =
                get_source_and_citation_referents(&source_handle, db);
            for (citation_handle, refs) in citation_referents_list {
                let citation = db.get_citation_from_handle(&citation_handle)?;
                // The debug message also matches the citation.
                let citation_match = self.match_object(state, &citation)?;
                if found || citation_match {
                    let [
                        person_list,
                        family_list,
                        event_list,
                        place_list,
                        _source_list,
                        media_list,
                        repo_list,
                    ] = <[Vec<Handle>; 7]>::try_from(refs).unwrap_or_default();
                    state.person_map.extend(person_list);
                    state.family_map.extend(family_list);
                    state.event_map.extend(event_list);
                    state.place_map.extend(place_list);
                    state.media_map.extend(media_list);
                    state.repo_map.extend(repo_list);
                }
            }
        }
        Ok(())
    }
}

impl Rule for HasTextMatchingSubstringOf {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        let mut state = State::default();
        if self.regexp_of {
            self.cache_sources(db, &mut state)?;
        } else {
            // `int(self.list[1])` in a `try` that only catches the `IndexError`.
            state.case_sensitive = match self.base.arg(1) {
                Ok(text) => py_int(&text)? != 0,
                Err(_) => false,
            };
            self.cache_repos(db, &mut state)?;
            self.cache_sources(db, &mut state)?;
        }
        *self.state.lock().unwrap_or_else(|e| e.into_inner()) = Some(state);
        Ok(())
    }

    /// Gramps empties the maps; Saga forgets them, which is the same until the next `prepare`.
    fn reset(&self) {
        if let Some(state) = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            *state = State {
                case_sensitive: state.case_sensitive,
                ..State::default()
            };
        }
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let state = guard
            .as_mut()
            .ok_or_else(|| Error::attribute(self.base.class().class_name, "person_map"))?;
        let person = person_of(obj, "handle")?;
        if state
            .person_map
            .contains(person.handle.as_deref().unwrap_or_default())
        {
            return Ok(true);
        }
        if self.match_object(state, person)? {
            return Ok(true);
        }
        for event_ref in &person.event_ref_list {
            if self.search_event(db, state, event_ref.r#ref.as_deref().unwrap_or_default())? {
                return Ok(true);
            }
        }
        for family_handle in &person.family_list {
            if self.search_family(db, state, family_handle)? {
                return Ok(true);
            }
        }
        for media_ref in &person.media_list {
            if self.search_media(db, state, media_ref.r#ref.as_deref().unwrap_or_default())? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
