//! The tags of a person or a family, set and taken off from their sheet.
//!
//! Gramps sets a tag from a list (`gramps/gui/views/tags.py`, `Tags.tag_selected_rows`) or in an editor (`gramps/gui/editors/tageditor.py`); Saga does it on the sheet, one tag at a time (port/notes.md, "Corrections after the audit of the screens").

use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::tag::Tag;
use saga_model::tagbase::TagBase;

use crate::edit::{self, Saved};
use crate::i18n::tr;

/// What bears the tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagOwner {
    Person(Handle),
    Family(Handle),
}

/// The tags of the tree, by name: handle and name.
pub fn all(db: &DbGeneric) -> Vec<(Handle, String)> {
    let mut tags: Vec<(Handle, String)> = db
        .iter_tags()
        .filter_map(Result::ok)
        .filter_map(|t| Some((t.handle.clone()?, t.get_name().to_owned())))
        .collect();
    tags.sort_by_key(|(_, name)| name.to_lowercase());
    tags
}

/// The tags of the owner: handle and name, in the order of the object.
pub fn of(db: &DbGeneric, owner: &TagOwner) -> Vec<(Handle, String)> {
    let handles = match owner {
        TagOwner::Person(h) => db.get_person_from_handle(h).map(|p| p.tag_list),
        TagOwner::Family(h) => db.get_family_from_handle(h).map(|f| f.tag_list),
    };
    handles
        .unwrap_or_default()
        .into_iter()
        .filter_map(|h| {
            let name = db.get_tag_from_handle(&h).ok()?.get_name().to_owned();
            Some((h, name))
        })
        .collect()
}

fn change(
    db: &mut DbGeneric,
    owner: &TagOwner,
    msg: &str,
    new: Option<Tag>,
    act: impl Fn(&mut dyn TagBase, &Handle),
    tag: Option<Handle>,
) -> Saved {
    db.with_txn(msg, |db, trans| {
        let tag = match (new, tag) {
            (Some(mut new), _) => db.add(&mut new, trans, true)?,
            (None, Some(tag)) => tag,
            (None, None) => return Ok(None),
        };
        match owner {
            TagOwner::Person(h) => {
                let mut person: Person = db.get_person_from_handle(h)?;
                act(&mut person, &tag);
                db.commit(&mut person, trans, None);
            }
            TagOwner::Family(h) => {
                let mut family: Family = db.get_family_from_handle(h)?;
                act(&mut family, &tag);
                db.commit(&mut family, trans, None);
            }
        }
        Ok(Some(msg.to_owned()))
    })
}

/// Set the tag named `name` on the owner, in one transaction: the tag of the tree with that name, whatever its case, or a new one made as `edit::new_tag` does. An empty name is refused as `EditTag._save` refuses it; a tag the owner has already changes nothing.
pub fn set(db: &mut DbGeneric, owner: &TagOwner, name: &str) -> Saved {
    let name = name.trim();
    if name.is_empty() {
        return Err(edit::dialog(
            tr("Cannot save tag"),
            tr("The tag name cannot be empty"),
        ));
    }
    let known = all(db)
        .into_iter()
        .find(|(_, n)| n.to_lowercase() == name.to_lowercase());
    if let Some((handle, _)) = &known
        && of(db, owner).iter().any(|(h, _)| h == handle)
    {
        return Ok(None);
    }
    let shown = known.as_ref().map_or(name, |(_, n)| n.as_str()).to_owned();
    let msg = tr("Add the tag “%s”").replace("%s", &shown);
    let new = known.is_none().then(|| edit::new_tag(db, name));
    change(
        db,
        owner,
        &msg,
        new,
        |object, tag| object.add_tag(tag.clone()),
        known.map(|(h, _)| h),
    )
}

/// Take a tag off the owner; the tag stays in the tree.
pub fn take_off(db: &mut DbGeneric, owner: &TagOwner, tag: &Handle) -> Saved {
    let Some((_, name)) = of(db, owner).into_iter().find(|(h, _)| h == tag) else {
        return Ok(None);
    };
    let msg = tr("Take off the tag “%s”").replace("%s", &name);
    change(
        db,
        owner,
        &msg,
        None,
        |object, tag| {
            object.remove_tag(tag);
        },
        Some(tag.clone()),
    )
}
