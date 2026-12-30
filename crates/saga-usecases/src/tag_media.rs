//! The tags of media, set and taken off from the media screen: a Saga addition (`port/notes.md`, M9). Gramps does it from its list for any object (`gramps/gui/views/tags.py`, `Tags.tag_selected_rows`), one tag and one transaction at a time, as here.

use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::tagbase::TagBase;

use crate::edit::{self, Saved};
use crate::i18n::tr;
use crate::tags;

/// Set the tag named `name` on these media, or take it off them (`on`), in one transaction: the tag of the tree with that name, whatever its case, or a new one when it is set. An empty name is refused as `EditTag._save` refuses it; `None` when nothing changes.
pub fn tag_media(db: &mut DbGeneric, media: &[Handle], name: &str, on: bool) -> Saved {
    let name = name.trim();
    if name.is_empty() {
        return Err(edit::dialog(
            tr("Cannot save tag"),
            tr("The tag name cannot be empty"),
        ));
    }
    let known = tags::all(db)
        .into_iter()
        .find(|(_, n)| n.to_lowercase() == name.to_lowercase());
    let has = |tag: &Handle, handle: &Handle| {
        db.get_media_from_handle(handle)
            .is_ok_and(|m| m.get_tag_list().contains(tag))
    };
    let changed: Vec<Handle> = match &known {
        Some((tag, _)) => media
            .iter()
            .filter(|h| has(tag, h) != on)
            .cloned()
            .collect(),
        None if on => media.to_vec(),
        None => Vec::new(),
    };
    if changed.is_empty() {
        return Ok(None);
    }
    let shown = known.as_ref().map_or(name, |(_, n)| n.as_str());
    let msg = if on {
        tr("Add the tag “%s”")
    } else {
        tr("Take off the tag “%s”")
    }
    .replace("%s", shown);
    let new = known.is_none().then(|| edit::new_tag(db, name));
    db.with_txn(&msg, |db, trans| {
        let tag = match (new, known) {
            (Some(mut new), _) => db.add(&mut new, trans, true)?,
            (None, Some((tag, _))) => tag,
            (None, None) => return Ok(None),
        };
        for handle in &changed {
            let mut media = db.get_media_from_handle(handle)?;
            if on {
                media.add_tag(tag.clone());
            } else {
                media.remove_tag(&tag);
            }
            db.commit_media(&mut media, trans, None);
        }
        Ok(Some(msg.clone()))
    })
}
