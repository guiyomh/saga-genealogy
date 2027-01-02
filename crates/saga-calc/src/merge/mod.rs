//! Port of gramps/gen/merge/__init__.py: the merge queries of each primary object class, and the `MergeError` of gramps/gen/errors.py.
//!
//! A query takes the database, the object that stays (the phoenix) and the object that goes (the titanic), and its `execute` merges the titanic into the phoenix, points every reference to the titanic at the phoenix, and removes the titanic, in one transaction, so one undo takes the merge back. An error leaves the transaction as Gramps' `DbTxn.__exit__` does on an exception: rolled back (`transaction_abort`).

pub mod diff;
pub mod mergecitationquery;
pub mod mergeeventquery;
pub mod mergefamilyquery;
pub mod mergemediaquery;
pub mod mergenotequery;
pub mod mergepersonquery;
pub mod mergeplacequery;
pub mod mergerepositoryquery;
pub mod mergesourcequery;

use std::fmt;

use saga_db::DbTxn;
use saga_db::generic::{DbError, DbGeneric, DbObject};

pub use mergecitationquery::MergeCitationQuery;
pub use mergeeventquery::MergeEventQuery;
pub use mergefamilyquery::MergeFamilyQuery;
pub use mergemediaquery::MergeMediaQuery;
pub use mergenotequery::MergeNoteQuery;
pub use mergepersonquery::MergePersonQuery;
pub use mergeplacequery::MergePlaceQuery;
pub use mergerepositoryquery::MergeRepositoryQuery;
pub use mergesourcequery::MergeSourceQuery;

/// What stops a merge.
#[derive(Debug, Clone, PartialEq)]
pub enum MergeError {
    /// `MergeError(value)` of gramps/gen/errors.py, with its message.
    Merge(String),
    /// A failed `assert` of the Gramps query (`AssertionError`): what was asserted.
    Assertion(String),
    /// An error of the database (the `HandleError` of an unknown handle…).
    Db(DbError),
}

impl fmt::Display for MergeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MergeError::Merge(value) => f.write_str(value),
            MergeError::Assertion(what) => write!(f, "AssertionError: {what}"),
            MergeError::Db(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for MergeError {}

impl From<DbError> for MergeError {
    fn from(err: DbError) -> Self {
        MergeError::Db(err)
    }
}

/// `_ = glocale.translation.sgettext`.
pub(crate) fn tr(msgid: &str) -> String {
    saga_i18n::glocale().sgettext(msgid, "")
}

/// Python's `assert`.
pub(crate) fn check(condition: bool, what: impl FnOnce() -> String) -> Result<(), MergeError> {
    if condition {
        Ok(())
    } else {
        Err(MergeError::Assertion(what()))
    }
}

/// `obj = database.get_<class>_from_handle(handle)`, `edit(obj)`, `database.commit_<class>(obj, trans)`.
pub(crate) fn update<T: DbObject>(
    database: &mut DbGeneric,
    handle: &str,
    trans: &mut DbTxn,
    edit: impl FnOnce(&mut T) -> Result<(), MergeError>,
) -> Result<(), MergeError> {
    let mut obj: T = database.get_from_handle(handle)?;
    edit(&mut obj)?;
    database.commit(&mut obj, trans, None);
    Ok(())
}

/// The handle of an object read from the database, which always has one.
pub(crate) fn handle_of<T: saga_model::tableobj::TableObject>(obj: &T) -> String {
    obj.handle().cloned().unwrap_or_default()
}

/// Points a child of the family that goes at the family that stays. A child of both keeps it once, at the first of the two places: the first family of parents is the main one.
pub(crate) fn follow_family(child: &mut Person, gone: &str, kept: &str) {
    child.replace_handle_reference("Family", gone, kept);
    let mut seen = false;
    child
        .parent_family_list
        .retain(|family| family != kept || !std::mem::replace(&mut seen, true));
}

/// `obj = database.method("get_%s_from_handle", class_name)(handle)`, `assert obj.has_handle_reference(classname, old_handle)`, `obj.replace_handle_reference(classname, old_handle, new_handle)`, then `database.method("commit_%s", class_name)(obj, trans)` when `commit`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn replace_reference(
    database: &mut DbGeneric,
    class_name: &str,
    handle: &str,
    trans: &mut DbTxn,
    classname: &str,
    old_handle: &str,
    new_handle: &str,
    commit: bool,
) -> Result<(), MergeError> {
    fn go<T: DbObject + BasicPrimaryObject>(
        database: &mut DbGeneric,
        handle: &str,
        trans: &mut DbTxn,
        classname: &str,
        old_handle: &str,
        new_handle: &str,
        commit: bool,
    ) -> Result<(), MergeError> {
        let mut obj: T = database.get_from_handle(handle)?;
        check(obj.has_handle_reference(classname, old_handle), || {
            format!("obj.has_handle_reference({classname:?}, {old_handle:?})")
        })?;
        obj.replace_handle_reference(classname, old_handle, new_handle);
        if commit {
            database.commit(&mut obj, trans, None);
        }
        Ok(())
    }
    macro_rules! go {
        ($ty:ty) => {
            go::<$ty>(
                database, handle, trans, classname, old_handle, new_handle, commit,
            )
        };
    }
    match class_name {
        "Person" => go!(Person),
        "Family" => go!(Family),
        "Event" => go!(Event),
        "Place" => go!(Place),
        "Source" => go!(Source),
        "Citation" => go!(Citation),
        "Repository" => go!(Repository),
        "Media" => go!(Media),
        "Note" => go!(Note),
        other => Err(MergeError::Db(DbError::Handle(format!(
            "AttributeError: no get_{}_from_handle",
            other.to_lowercase()
        )))),
    }
}

use saga_model::citation::Citation;
use saga_model::citationbase::IndirectCitationBase;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::src::Source;

/// The mixin a merge query reaches the references through: `has_citation_reference` and `replace_citation_references`, or the media or note ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mixin {
    Citation,
    Media,
    Note,
}

/// `obj = database.get_<class>_from_handle(handle)`, `assert obj.has_<mixin>_reference(old_handle)`, `obj.replace_<mixin>_references(old_handle, new_handle)`, `database.commit_<class>(obj, trans)`. A class without the mixin fails the assertion, where Gramps raises `AttributeError`; the reference map never gives one.
pub(crate) fn replace_mixin_reference(
    database: &mut DbGeneric,
    class_name: &str,
    handle: &str,
    trans: &mut DbTxn,
    mixin: Mixin,
    old_handle: &str,
    new_handle: &str,
) -> Result<(), MergeError> {
    fn go<T: DbObject + BasicPrimaryObject>(
        database: &mut DbGeneric,
        handle: &str,
        trans: &mut DbTxn,
        mixin: Mixin,
        old_handle: &str,
        new_handle: &str,
    ) -> Result<(), MergeError> {
        update::<T>(database, handle, trans, |obj| {
            let found = match mixin {
                Mixin::Citation => obj
                    .as_citation_base()
                    .is_some_and(|o| o.has_citation_reference(old_handle)),
                Mixin::Media => obj
                    .as_media_base()
                    .is_some_and(|o| o.has_media_reference(old_handle)),
                Mixin::Note => obj
                    .as_note_base_mut()
                    .is_some_and(|o| o.has_note_reference(old_handle)),
            };
            check(found, || {
                format!("has_{mixin:?}_reference({old_handle:?})").to_lowercase()
            })?;
            match mixin {
                Mixin::Citation => {
                    if let Some(o) = obj.as_citation_base_mut() {
                        o.replace_citation_references(old_handle, new_handle);
                    }
                }
                Mixin::Media => {
                    if let Some(o) = obj.as_media_base_mut() {
                        o.replace_media_references(old_handle, new_handle);
                    }
                }
                Mixin::Note => {
                    if let Some(o) = obj.as_note_base_mut() {
                        o.replace_note_references(old_handle, new_handle);
                    }
                }
            }
            Ok(())
        })
    }
    /// The classes Gramps derives from `IndirectCitationBase`: citations only through their children.
    fn indirect<T: DbObject + IndirectCitationBase>(
        database: &mut DbGeneric,
        handle: &str,
        trans: &mut DbTxn,
        old_handle: &str,
        new_handle: &str,
    ) -> Result<(), MergeError> {
        update::<T>(database, handle, trans, |obj| {
            check(obj.has_citation_reference(old_handle), || {
                format!("has_citation_reference({old_handle:?})")
            })?;
            obj.replace_citation_references(old_handle, new_handle);
            Ok(())
        })
    }
    macro_rules! go {
        ($ty:ty) => {
            go::<$ty>(database, handle, trans, mixin, old_handle, new_handle)
        };
    }
    if mixin == Mixin::Citation {
        match class_name {
            "Citation" => {
                return indirect::<Citation>(database, handle, trans, old_handle, new_handle);
            }
            "Source" => return indirect::<Source>(database, handle, trans, old_handle, new_handle),
            "Repository" => {
                return indirect::<Repository>(database, handle, trans, old_handle, new_handle);
            }
            _ => {}
        }
    }
    match class_name {
        "Person" => go!(Person),
        "Family" => go!(Family),
        "Event" => go!(Event),
        "Place" => go!(Place),
        "Source" => go!(Source),
        "Citation" => go!(Citation),
        "Repository" => go!(Repository),
        "Media" => go!(Media),
        _ => go!(Note),
    }
}

/// The `MergeError` of an object of a class a query does not expect among the backlinks: `"Encounter an object of type %s that has " + what`.
pub(crate) fn unexpected(class_name: &str, what: &str) -> MergeError {
    MergeError::Merge(format!(
        "Encounter an object of type {class_name} that has {what}."
    ))
}

/// The body of the seven simple merge queries: merge `titanic` into `phoenix`, commit it, then, in the same transaction, `each(database, class_name, handle, trans)` for every backlink of the titanic, then remove the titanic.
pub(crate) fn execute_simple<T: DbObject>(
    database: &mut DbGeneric,
    msg: &str,
    phoenix: &mut T,
    old_handle: &str,
    each: impl FnMut(&mut DbGeneric, &str, &str, &mut DbTxn) -> Result<(), MergeError>,
) -> Result<(), MergeError> {
    database.with_txn(msg, |database, trans| {
        execute_simple_in(database, trans, phoenix, old_handle, each)
    })
}

/// The body of [`execute_simple`], in the caller's transaction.
pub(crate) fn execute_simple_in<T: DbObject>(
    database: &mut DbGeneric,
    trans: &mut DbTxn,
    phoenix: &mut T,
    old_handle: &str,
    mut each: impl FnMut(&mut DbGeneric, &str, &str, &mut DbTxn) -> Result<(), MergeError>,
) -> Result<(), MergeError> {
    database.commit(phoenix, trans, None);
    for (class_name, handle) in database.find_backlink_handles(old_handle, None) {
        each(database, &class_name, &handle, trans)?;
    }
    database.remove(T::KEY, old_handle, trans);
    Ok(())
}
