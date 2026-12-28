//! What two people changed in the same record, in words, for the user to choose what to keep (`crate::shell::sharing::choice` draws the window, a Saga addition, `port/notes.md`, M9).

use saga_calc::display_place;
use saga_date::date::Date;
use saga_db::DbGeneric;
use saga_db::combine::Conflict;
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::FromState;
use saga_model::event::Event;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Gender;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::sagatype::SagaType;
use saga_usecases::labels::gender_name;
use serde_json::Value;

use crate::i18n::tr;
use crate::person::card;
use crate::records::editor::choices::date_text;

fn read<T: FromState>(state: &Value) -> Option<T> {
    let mut object = T::default();
    object.set_object_state(state).ok()?;
    Some(object)
}

/// The name of the type of an event, "Birth".
fn event_name(db: &DbGeneric, handle: &str) -> String {
    db.get_event_from_handle(handle)
        .map_or_else(|_| tr("Event"), |event| event.r#type.to_string())
}

/// What a conflict is about: "Given name", "Death: Date".
pub fn label(db: &DbGeneric, conflict: &Conflict) -> String {
    let mut fields = conflict.path.splitn(2, '.');
    let field = fields.next().unwrap_or_default();
    let part = fields.next().unwrap_or_default();
    let text = match (field, part) {
        ("primary_name", "first_name") => tr("Given name"),
        ("primary_name", "surname_list") => tr("Surname"),
        ("primary_name", "call") => tr("Call name"),
        ("primary_name", "nick") => tr("Nick name"),
        ("primary_name", "title") => tr("Title"),
        ("primary_name", "suffix") => tr("Suffix"),
        ("event_ref_list", event) => event_name(db, event),
        ("child_ref_list", child) => {
            card::card_of(db, Some(&child.to_owned())).map_or_else(|| tr("Children"), |c| c.name)
        }
        ("primary_name" | "name", _) => tr("Name"),
        ("gender", _) => tr("Gender"),
        ("date", _) => tr("Date"),
        ("place", _) => tr("Place"),
        ("desc" | "description", _) => tr("Description"),
        ("type" | "place_type", _) => tr("Type"),
        ("father_handle", _) => tr("Father"),
        ("mother_handle", _) => tr("Mother"),
        ("title", _) => tr("Title"),
        ("author", _) => tr("Author"),
        ("pubinfo", _) => tr("Publication info"),
        ("page", _) => tr("Volume/Page"),
        ("confidence", _) => tr("Confidence"),
        ("text", _) => tr("Text"),
        ("lat", _) => tr("Latitude"),
        ("long", _) => tr("Longitude"),
        ("path", _) => tr("Path"),
        ("private", _) => tr("Privacy"),
        ("birth_ref_index", _) => tr("Birth"),
        ("death_ref_index", _) => tr("Death"),
        ("attribute_list", _) => tr("Attributes"),
        _ => tr("Other details"),
    };
    if conflict.key == ObjKey::Event {
        let event = db.get_event_from_handle(&conflict.handle);
        // What the user calls the description of an occupation is the occupation.
        if field == "description"
            && event.is_ok_and(|event| event.r#type.value() == EventType::OCCUPATION)
        {
            return event_name(db, &conflict.handle);
        }
        format!("{} – {text}", event_name(db, &conflict.handle))
    } else {
        text
    }
}

/// The name of a type, as the object that holds it says it.
fn type_text(key: ObjKey, state: &Value) -> Option<String> {
    let object = serde_json::json!({"type": state, "place_type": state});
    Some(match key {
        ObjKey::Event => read::<Event>(&object)?.r#type.to_string(),
        ObjKey::Family => read::<Family>(&object)?.r#type.to_string(),
        ObjKey::Note => read::<Note>(&object)?.r#type.to_string(),
        ObjKey::Repository => read::<Repository>(&object)?.r#type.to_string(),
        ObjKey::Place => read::<Place>(&object)?.place_type.to_string(),
        _ => return None,
    })
}

/// One of the two versions as the user reads it; `None` when there are no words for it.
pub fn text(db: &DbGeneric, conflict: &Conflict, value: &Value) -> Option<String> {
    let field = conflict.path.split('.').next().unwrap_or_default();
    let text = match (field, value) {
        ("event_ref_list" | "child_ref_list", value) => {
            return value.is_null().then(|| tr("Removed"));
        }
        ("gender", value) => gender_name(Gender::of_stored(value.as_i64()?)),
        ("private", Value::Bool(private)) => tr(if *private { "Private" } else { "Public" }),
        ("birth_ref_index" | "death_ref_index", Value::String(event)) => event_name(db, event),
        ("place", Value::String(handle)) if !handle.is_empty() => display_place::displayer()
            .display(db, db.get_place_from_handle(handle).ok().as_ref(), None, -1)
            .unwrap_or_default(),
        ("father_handle" | "mother_handle", Value::String(person)) => {
            card::card_of(db, Some(person)).map(|c| c.name)?
        }
        (_, Value::String(text)) => text.clone(),
        (_, Value::Null) => String::new(),
        (_, Value::Array(parts)) if conflict.path.ends_with("surname_list") => {
            let part = |s: &Value| {
                let words = ["prefix", "surname"].map(|k| s[k].as_str().unwrap_or_default());
                words.join(" ").trim().to_owned()
            };
            parts.iter().map(part).collect::<Vec<_>>().join(" ")
        }
        (_, Value::Object(_)) => match value["_class"].as_str()? {
            "Date" => date_text(&read::<Date>(value)?),
            "StyledText" => value["string"].as_str()?.to_owned(),
            "PlaceName" => value["value"].as_str()?.to_owned(),
            class if class.ends_with("Type") => type_text(conflict.key, value)?,
            _ => return None,
        },
        _ => return None,
    };
    Some(if text.trim().is_empty() {
        tr("Nothing")
    } else {
        text
    })
}

/// The name of a record, for the title of the window.
pub(crate) fn record_name(db: &DbGeneric, conflict: &Conflict) -> Option<String> {
    let handle = &conflict.handle;
    match conflict.key {
        ObjKey::Person => card::card_of(db, Some(handle)).map(|card| card.name),
        ObjKey::Event => {
            // The person whose life it is part of, else the event.
            let people = db.find_backlink_handles(handle, Some(&["Person"]));
            let person = people.first().map(|(_, person)| person.clone());
            card::card_of(db, person.as_ref()).map(|card| card.name)
        }
        ObjKey::Source => db
            .get_source_from_handle(handle)
            .ok()
            .map(|source| source.get_title().clone()),
        ObjKey::Media => db
            .get_media_from_handle(handle)
            .ok()
            .map(|media: Media| media.get_description().clone()),
        _ => None,
    }
    .filter(|name| !name.is_empty())
}
