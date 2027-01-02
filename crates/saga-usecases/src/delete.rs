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
    /// The question: title, text, and the label of the Delete button.
    Ask {
        title: String,
        text: String,
        button: String,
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
fn saga_id(db: &DbGeneric, key: ObjKey, handle: &str) -> Option<String> {
    use saga_model::{citation::Citation, event::Event, media::Media, note::Note};
    use saga_model::{place::Place, repo::Repository, src::Source};
    fn id<T: BasicPrimaryObject>(obj: T) -> String {
        obj.get_saga_id().cloned().unwrap_or_default()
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

/// What the user calls the object: the title of a source, the name of a place, the description of an image, the start of a note, the type of an event and whose it is. Empty when it has none.
pub fn object_name(db: &DbGeneric, key: ObjKey, handle: &str) -> String {
    /// A text on one line, cut at 60 characters.
    fn short(text: &str) -> String {
        let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.chars().count() > 60 {
            format!("{}…", line.chars().take(60).collect::<String>())
        } else {
            line
        }
    }
    match key {
        ObjKey::Event => {
            let Ok(event) = db.get_event_from_handle(handle) else {
                return String::new();
            };
            let kind = event.get_type().to_string();
            let owner = db
                .find_backlink_handles(handle, Some(&["Person"]))
                .first()
                .and_then(|(_, person)| {
                    let sheets = crate::event_sheets::on_sheets(db, handle);
                    let named = sheets.iter().find(|p| p.own);
                    let named = named.or(sheets.iter().find(|p| p.person == *person));
                    named.map(|p| p.name.clone())
                })
                .unwrap_or_default();
            match (owner.is_empty(), event.get_description().trim()) {
                (false, _) => format!("{kind}, {owner}"),
                (true, "") => kind,
                (true, description) => format!("{kind}, {}", short(description)),
            }
        }
        ObjKey::Place => db
            .get_place_from_handle(handle)
            .map(|place| place.get_name().get_value().to_owned())
            .unwrap_or_default(),
        ObjKey::Source => db
            .get_source_from_handle(handle)
            .map(|source| short(source.get_title()))
            .unwrap_or_default(),
        ObjKey::Citation => {
            let Ok(citation) = db.get_citation_from_handle(handle) else {
                return String::new();
            };
            let source = citation
                .get_reference_handle()
                .and_then(|source| db.get_source_from_handle(source).ok())
                .map(|source| short(source.get_title()))
                .unwrap_or_default();
            let page = short(citation.get_page());
            match (source.is_empty(), page.is_empty()) {
                (false, false) => format!("{source}, {page}"),
                (false, true) => source,
                _ => page,
            }
        }
        ObjKey::Repository => db
            .get_repository_from_handle(handle)
            .map(|repository| short(repository.get_name()))
            .unwrap_or_default(),
        ObjKey::Media => db
            .get_media_from_handle(handle)
            .map(|media| {
                let description = short(media.get_description());
                if description.is_empty() {
                    let path = media.get_path().replace('\\', "/");
                    path.rsplit('/').next().unwrap_or_default().to_owned()
                } else {
                    description
                }
            })
            .unwrap_or_default(),
        ObjKey::Note => db
            .get_note_from_handle(handle)
            .map(|note| short(&note.get()))
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// What refers to the object, counted by kind in the order of the lists: "Person 2, Event 1". Empty when nothing does.
pub fn used_by(db: &DbGeneric, handle: &str) -> String {
    let users = db.find_backlink_handles(handle, None);
    [
        ObjKey::Person,
        ObjKey::Family,
        ObjKey::Event,
        ObjKey::Place,
        ObjKey::Source,
        ObjKey::Citation,
        ObjKey::Repository,
        ObjKey::Media,
        ObjKey::Note,
    ]
    .into_iter()
    .filter_map(|key| {
        let count = users
            .iter()
            .filter(|(class, _)| class == class_name(key))
            .count();
        (count > 0).then(|| format!("{} {count}", class_label(key)))
    })
    .collect::<Vec<_>>()
    .join(", ")
}

/// The question of deleting the object `handle` from its list. `PlaceBaseView.remove` refuses a place that encloses others. Then one question, where Gramps asks two that name the object by its ID alone (`remove_selected_objects` then `_in_use_prompt`): the title names the object as the user knows it, the text says what uses it and that Undo brings it back (`port/notes.md`, M9). `None` when the object is gone.
pub fn delete_question(db: &DbGeneric, key: ObjKey, handle: &str) -> Option<DeleteQuestion> {
    let gid = saga_id(db, key, handle)?;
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
    let name = object_name(db, key, handle);
    let title = if name.is_empty() {
        tr("Delete {type} [{gid}]?")
            .replace("{type}", &class_label(key))
            .replace("{gid}", &gid)
    } else {
        tr("Delete “%s”?").replace("%s", &name)
    };
    let users = used_by(db, handle);
    let mut text = vec![format!("{} {gid}.", class_label(key))];
    let sheets: Vec<String> = match key {
        ObjKey::Event => crate::event_sheets::on_sheets(db, handle),
        _ => Vec::new(),
    }
    .into_iter()
    .map(|p| p.name)
    .collect();
    text.push(if sheets.len() > 1 {
        tr("It is on the sheets of several people: %s. Deleting it takes it off all of them.")
            .replace("%s", &sheets.join("; "))
    } else if users.is_empty() {
        tr("Nothing in the tree uses it.")
    } else {
        tr("It is used by: %s. Deleting it also takes it out of them.").replace("%s", &users)
    });
    if key == ObjKey::Source && users.contains(&class_label(ObjKey::Citation)) {
        text.push(tr(
            "Its citations are deleted with it, and taken out of what they prove.",
        ));
    }
    text.push(tr("Undo brings it back."));
    Some(DeleteQuestion::Ask {
        title,
        text: text.join(" "),
        button: tr("_Delete").replace('_', ""),
    })
}

/// The question of deleting several media at once, a Saga addition of the media screen: how many, how many of them something uses, and that Undo brings them back. `None` when they are all gone; one is asked about as by [`delete_question`].
pub fn delete_media_question(db: &DbGeneric, handles: &[Handle]) -> Option<DeleteQuestion> {
    let there: Vec<&Handle> = handles
        .iter()
        .filter(|h| db.has_handle(ObjKey::Media, h))
        .collect();
    let count = match there.as_slice() {
        [] => return None,
        [one] => return delete_question(db, ObjKey::Media, one),
        several => several.len(),
    };
    let used = there
        .iter()
        .filter(|h| !db.find_backlink_handles(h, None).is_empty())
        .count();
    let text = [
        if used == 0 {
            tr("Nothing in the tree uses them.")
        } else {
            tr("Used by something in the tree: %d. Deleting them also takes them out of it.")
                .replace("%d", &used.to_string())
        },
        tr("Their files stay on your computer."),
        tr("Undo brings them back."),
    ];
    Some(DeleteQuestion::Ask {
        title: tr("Delete %d media?").replace("%d", &count.to_string()),
        text: text.join(" "),
        button: tr("_Delete").replace('_', ""),
    })
}

/// Delete several media and every reference to them, in one transaction; those that are gone are left.
pub fn delete_media(db: &mut DbGeneric, handles: &[Handle]) -> Saved {
    let there: Vec<Handle> = handles
        .iter()
        .filter(|h| db.has_handle(ObjKey::Media, h))
        .cloned()
        .collect();
    match there.as_slice() {
        [] => return Ok(None),
        [one] => return delete_object(db, ObjKey::Media, one),
        _ => {}
    }
    let msg = tr("Delete %d media").replace("%d", &there.len().to_string());
    db.with_txn(&msg, |db, trans| {
        for handle in &there {
            db.remove_backlinks(class_name(ObjKey::Media), handle, trans)?;
            db.remove(ObjKey::Media, handle, trans);
        }
        Ok(Some(msg.clone()))
    })
}

/// `delete_object_response`: the object and every reference to it removed in one transaction labelled `_message3_format` ("Delete Place [P0001]"). A source goes with its citations and their references (`LibSourceView.remove_object_from_handle`).
pub fn delete_object(db: &mut DbGeneric, key: ObjKey, handle: &str) -> Saved {
    let Some(gid) = saga_id(db, key, handle) else {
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
    db.with_txn(&msg, |db, trans| {
        if key == ObjKey::Source {
            let citations: Vec<Handle> = db
                .find_backlink_handles(handle, Some(&["Citation"]))
                .into_iter()
                .map(|(_, h)| h)
                .collect();
            for citation in citations {
                crate::records::forget_citation(db, &citation, trans)?;
                db.remove_backlinks("Citation", &citation, trans)?;
                db.remove_citation(&citation, trans);
            }
        }
        if key == ObjKey::Citation {
            crate::records::forget_citation(db, &handle.to_owned(), trans)?;
        }
        db.remove_backlinks(class, handle, trans)?;
        db.remove(key, handle, trans);
        Ok(Some(msg.clone()))
    })
}
