//! Port of gramps/gen/db/generic.py (the per-class part of `commit_person`, `commit_family`… )
//!
//! What each `commit_<class>` adds after `_commit_base`: the custom types of the committed object, kept in the database's sets for the editors (`event_names`, `pattr_names`…), and for `Person` the gender statistics and the surname list, which `DbGeneric::commit` updates from [`CommitExtras::as_person`].

use saga_model::attribute::Attribute;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::grampstype::GrampsType;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::src::Source;
use saga_model::srcattribute::SrcAttribute;
use saga_model::tag::Tag;
use saga_model::url::Url;

/// The metadata of the sets of custom types, in the order of `load` and `_set_all_metadata`.
pub const CUSTOM_KEYS: [&str; 17] = [
    "event_names",
    "fattr_names",
    "pattr_names",
    "sattr_names",
    "marker_names",
    "child_refs",
    "family_rels",
    "event_roles",
    "name_types",
    "origin_types",
    "repo_types",
    "note_types",
    "sm_types",
    "url_types",
    "mattr_names",
    "eattr_names",
    "place_types",
];

/// A custom type and the set it goes to.
pub type CustomType = (&'static str, String);

/// The per-class part of `commit_<class>`.
pub trait CommitExtras {
    /// The custom types `commit_<class>` adds to the database's sets.
    fn custom_types(&self) -> Vec<CustomType> {
        Vec::new()
    }

    /// The person, for the gender statistics and surname list of `commit_person`.
    fn as_person(&self) -> Option<&Person> {
        None
    }
}

/// `str(t)` of a custom type: `if t.is_custom()`.
fn custom<T: GrampsType>(set: &'static str, t: &T, out: &mut Vec<CustomType>) {
    if t.is_custom() {
        out.push((set, t.string()));
    }
}

/// `str(attr.type)` of the custom, non-empty attribute types: `if attr.type.is_custom() and str(attr.type)`.
fn attributes(set: &'static str, list: &[Attribute], out: &mut Vec<CustomType>) {
    for attr in list {
        if attr.r#type.is_custom() {
            let text = attr.r#type.string();
            if !text.is_empty() {
                out.push((set, text));
            }
        }
    }
}

fn src_attributes(set: &'static str, list: &[SrcAttribute], out: &mut Vec<CustomType>) {
    for attr in list {
        if attr.r#type.is_custom() {
            let text = attr.r#type.string();
            if !text.is_empty() {
                out.push((set, text));
            }
        }
    }
}

/// The attribute types of the media references, to `media_attributes`.
fn media_ref_attributes(list: &[MediaRef], out: &mut Vec<CustomType>) {
    for mref in list {
        attributes("mattr_names", &mref.attribute_list, out);
    }
}

fn urls(list: &[Url], out: &mut Vec<CustomType>) {
    for url in list {
        custom("url_types", &url.r#type, out);
    }
}

impl CommitExtras for Person {
    fn custom_types(&self) -> Vec<CustomType> {
        let mut out = Vec::new();
        attributes("pattr_names", &self.attribute_list, &mut out);
        for eref in &self.event_ref_list {
            custom("event_roles", &eref.role, &mut out);
        }
        let names = std::iter::once(&self.primary_name).chain(&self.alternate_names);
        for name in names.clone() {
            custom("name_types", &name.r#type, &mut out);
        }
        for name in names {
            for surname in &name.surname_list {
                custom("origin_types", &surname.origintype, &mut out);
            }
        }
        urls(&self.urls, &mut out);
        media_ref_attributes(&self.media_list, &mut out);
        out
    }

    fn as_person(&self) -> Option<&Person> {
        Some(self)
    }
}

impl CommitExtras for Family {
    fn custom_types(&self) -> Vec<CustomType> {
        let mut out = Vec::new();
        attributes("fattr_names", &self.attribute_list, &mut out);
        for child in &self.child_ref_list {
            custom("child_refs", &child.frel, &mut out);
            custom("child_refs", &child.mrel, &mut out);
        }
        for eref in &self.event_ref_list {
            custom("event_roles", &eref.role, &mut out);
        }
        custom("family_rels", &self.r#type, &mut out);
        media_ref_attributes(&self.media_list, &mut out);
        out
    }
}

impl CommitExtras for Citation {
    fn custom_types(&self) -> Vec<CustomType> {
        let mut out = Vec::new();
        media_ref_attributes(&self.media_list, &mut out);
        src_attributes("sattr_names", &self.attribute_list, &mut out);
        out
    }
}

impl CommitExtras for Source {
    fn custom_types(&self) -> Vec<CustomType> {
        let mut out = Vec::new();
        for reporef in &self.reporef_list {
            custom("sm_types", &reporef.media_type, &mut out);
        }
        media_ref_attributes(&self.media_list, &mut out);
        src_attributes("sattr_names", &self.attribute_list, &mut out);
        out
    }
}

impl CommitExtras for Repository {
    fn custom_types(&self) -> Vec<CustomType> {
        let mut out = Vec::new();
        custom("repo_types", &self.r#type, &mut out);
        urls(&self.urls, &mut out);
        out
    }
}

impl CommitExtras for Note {
    fn custom_types(&self) -> Vec<CustomType> {
        let mut out = Vec::new();
        custom("note_types", &self.r#type, &mut out);
        out
    }
}

impl CommitExtras for Place {
    fn custom_types(&self) -> Vec<CustomType> {
        let mut out = Vec::new();
        custom("place_types", &self.place_type, &mut out);
        urls(&self.urls, &mut out);
        media_ref_attributes(&self.media_list, &mut out);
        out
    }
}

impl CommitExtras for Event {
    fn custom_types(&self) -> Vec<CustomType> {
        let mut out = Vec::new();
        attributes("eattr_names", &self.attribute_list, &mut out);
        custom("event_names", &self.r#type, &mut out);
        media_ref_attributes(&self.media_list, &mut out);
        out
    }
}

impl CommitExtras for Media {
    fn custom_types(&self) -> Vec<CustomType> {
        let mut out = Vec::new();
        attributes("mattr_names", &self.attribute_list, &mut out);
        out
    }
}

impl CommitExtras for Tag {}
