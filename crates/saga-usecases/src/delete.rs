//! Deleting an object from its list: port of the delete questions and of the removal of the references of gramps/gui/views/listview.py (`ListView`: `remove_selected_objects`, `_message1_format`, `_message2_format`, `_message3_format`, `delete_object_response`, `remove_object_from_handle`, `_in_use_prompt`), with the special cases of gramps/plugins/lib/libplaceview.py (`PlaceBaseView.remove`: a place that encloses others is not deleted) and gramps/plugins/lib/libsourceview.py (`LibSourceView.remove_object_from_handle`: a source goes with its citations).
//!
//! A person, a family and an event have their own functions in [`crate::edit`].

use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::primaryobj::BasicPrimaryObject;

use crate::edit::{SaveError, Saved};
use crate::i18n::{gramps, tr};

/// What deleting an object from a list asks first.
#[derive(Debug, Clone, PartialEq)]
pub enum DeleteQuestion {
    /// The object cannot be deleted: Gramps' `ErrorDialog(title, text)`.
    Refused { title: String, text: String },
    /// `remove_selected_objects`' question (title, text, the Delete button), then `_in_use_prompt` (title, text, Yes, No).
    Ask {
        title: String,
        text: String,
        button: String,
        in_use: (String, String, String, String),
    },
}

/// The Gramps class name of a kind of object, as `obj.__class__.__name__`.
pub fn class_name(key: ObjKey) -> &'static str {
    match key {
        ObjKey::Person => "Person",
        ObjKey::Family => "Family",
        ObjKey::Event => "Event",
        ObjKey::Place => "Place",
        ObjKey::Source => "Source",
        ObjKey::Citation => "Citation",
        ObjKey::Repository => "Repository",
        ObjKey::Media => "Media",
        ObjKey::Note => "Note",
        ObjKey::Tag => "Tag",
    }
}

/// The translated class name, `_(obj.__class__.__name__)`.
pub fn class_label(key: ObjKey) -> String {
    match key {
        ObjKey::Person => gramps("Person"),
        ObjKey::Family => gramps("Family"),
        ObjKey::Event => gramps("Event"),
        ObjKey::Place => gramps("Place"),
        ObjKey::Source => gramps("Source"),
        ObjKey::Citation => gramps("Citation"),
        ObjKey::Repository => gramps("Repository"),
        ObjKey::Media => gramps("Media"),
        ObjKey::Note => gramps("Note"),
        ObjKey::Tag => gramps("Tag"),
    }
}

/// The Gramps ID of any object.
fn gramps_id(db: &DbGeneric, key: ObjKey, handle: &str) -> Option<String> {
    use saga_model::{citation::Citation, event::Event, media::Media, note::Note};
    use saga_model::{place::Place, repo::Repository, src::Source};
    fn id<T: BasicPrimaryObject>(obj: T) -> String {
        obj.get_gramps_id().cloned().unwrap_or_default()
    }
    Some(match key {
        ObjKey::Event => id(db.get_from_handle::<Event>(handle).ok()?),
        ObjKey::Place => id(db.get_from_handle::<Place>(handle).ok()?),
        ObjKey::Source => id(db.get_from_handle::<Source>(handle).ok()?),
        ObjKey::Citation => id(db.get_from_handle::<Citation>(handle).ok()?),
        ObjKey::Repository => id(db.get_from_handle::<Repository>(handle).ok()?),
        ObjKey::Media => id(db.get_from_handle::<Media>(handle).ok()?),
        ObjKey::Note => id(db.get_from_handle::<Note>(handle).ok()?),
        _ => return None,
    })
}

/// The questions of deleting the object `handle` from its list: `PlaceBaseView.remove` refuses a place that encloses others; every view then asks `remove_selected_objects`' question with its `_message1_format` (the event view names the event's type, the others the class), then `_in_use_prompt`. `None` when the object is gone.
pub fn delete_question(db: &DbGeneric, key: ObjKey, handle: &str) -> Option<DeleteQuestion> {
    let gid = gramps_id(db, key, handle)?;
    if key == ObjKey::Place
        && !db
            .find_backlink_handles(handle, Some(&["Place"]))
            .is_empty()
    {
        return Some(DeleteQuestion::Refused {
            title: tr("Cannot delete place."),
            text: tr(
                "This place is currently referenced by another place. First remove the places it contains.",
            ),
        });
    }
    let kind = match key {
        ObjKey::Event => db.get_event_from_handle(handle).ok()?.r#type.to_string(),
        _ => class_label(key),
    };
    let used = !db.find_backlink_handles(handle, None).is_empty();
    let msg = if used {
        tr(
            "This item is currently being used. Deleting it will remove it from the database and from all other items that reference it.",
        )
    } else {
        tr("Deleting item will remove it from the database.")
    };
    let recover = saga_calc::string::data_recover_msg();
    Some(DeleteQuestion::Ask {
        title: tr("Delete {type} [{gid}]?")
            .replace("{type}", &kind)
            .replace("{gid}", &gid),
        text: format!(
            "{} {recover}",
            tr("Deleting item will remove it from the database.")
        ),
        button: tr("_Delete").replace('_', ""),
        in_use: (
            tr("Delete %s?").replace("%s", &gid),
            format!("{msg} {recover}"),
            tr("_Yes").replace('_', ""),
            tr("_No").replace('_', ""),
        ),
    })
}

/// `delete_object_response`: the object and every reference to it removed in one transaction labelled `_message3_format` ("Delete Place [P0001]"). A source goes with its citations and their references (`LibSourceView.remove_object_from_handle`).
pub fn delete_object(db: &mut DbGeneric, key: ObjKey, handle: &str) -> Saved {
    let Some(gid) = gramps_id(db, key, handle) else {
        return Ok(None);
    };
    if key == ObjKey::Place
        && !db
            .find_backlink_handles(handle, Some(&["Place"]))
            .is_empty()
    {
        return Err(SaveError::Dialog {
            title: tr("Cannot delete place."),
            text: tr(
                "This place is currently referenced by another place. First remove the places it contains.",
            ),
        });
    }
    let class = class_name(key);
    let msg = format!("{} {} [{gid}]", tr("Delete"), class_label(key));
    let mut trans = db.transaction_begin(&msg, false);
    if key == ObjKey::Source {
        let citations: Vec<Handle> = db
            .find_backlink_handles(handle, Some(&["Citation"]))
            .into_iter()
            .map(|(_, h)| h)
            .collect();
        for citation in citations {
            db.remove_backlinks("Citation", &citation, &mut trans)?;
            db.remove_citation(&citation, &mut trans);
        }
    }
    db.remove_backlinks(class, handle, &mut trans)?;
    db.remove(key, handle, &mut trans);
    db.transaction_commit(&mut trans)?;
    Ok(Some(msg))
}
