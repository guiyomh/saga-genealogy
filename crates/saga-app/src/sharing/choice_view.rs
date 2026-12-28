//! The window that shows what two people changed in the same record, for the user to choose what to keep (`crate::sharing::joint_editing`, a Saga addition, `port/notes.md`, M9).

use gpui::{AnyElement, Context, FontWeight, Role as AriaRole, div, prelude::*, px, rgb};
use saga_calc::display_place;
use saga_date::date::Date;
use saga_db::DbGeneric;
use saga_db::clock::hour_of_today;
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
use crate::person::sheet::model as sheet;
use crate::records::editor::choices::date_text;
use crate::sharing::collaboration_view::{dialog, main_button, show, spacer};
use crate::shell::Workspace;
use crate::ui::theme;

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
            sheet::card_of(db, Some(&child.to_owned())).map_or_else(|| tr("Children"), |c| c.name)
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
            sheet::card_of(db, Some(person)).map(|c| c.name)?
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
fn record_name(db: &DbGeneric, conflict: &Conflict) -> Option<String> {
    let handle = &conflict.handle;
    match conflict.key {
        ObjKey::Person => sheet::card_of(db, Some(handle)).map(|card| card.name),
        ObjKey::Event => {
            // The person whose life it is part of, else the event.
            let people = db.find_backlink_handles(handle, Some(&["Person"]));
            let person = people.first().map(|(_, person)| person.clone());
            sheet::card_of(db, person.as_ref()).map(|card| card.name)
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

impl Workspace {
    /// Both versions of each thing two people changed.
    pub(crate) fn render_choice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (choice, db) = (self.choice()?, &self.tree()?.db);
        let name = choice
            .conflicts
            .iter()
            .find_map(|(c, _)| record_name(db, c));
        let by = choice.by.clone().unwrap_or_else(|| tr("Someone"));
        let title = match name {
            Some(name) => tr("%(who)s has also changed %(what)s")
                .replace("%(who)s", &by)
                .replace("%(what)s", &name),
            None => tr("%s has also changed this record").replace("%s", &by),
        };
        let rows = choice.conflicts.iter().enumerate().map(|(i, (c, theirs))| {
            let other = match hour_of_today(c.time) {
                Some(hour) => tr("%(who)s, at %(hour)s")
                    .replace("%(who)s", &by)
                    .replace("%(hour)s", &hour),
                None => by.clone(),
            };
            let version = |value| text(db, c, value).unwrap_or_else(|| tr("Another version"));
            let label = label(db, c);
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::INK))
                        .child(label.clone()),
                )
                .child(
                    div()
                        .id(("collaboration-conflict", i))
                        .role(AriaRole::RadioGroup)
                        .aria_label(label)
                        .flex()
                        .gap_3()
                        .child(card(i, false, !theirs, tr("You"), version(&c.mine), cx))
                        .child(card(i, true, *theirs, other, version(&c.theirs), cx)),
                )
        });
        let rows = div()
            .id("collaboration-conflicts")
            .max_h(px(380.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .children(rows);
        let back = crate::start::lock_dialog::button(
            "collaboration-cancel",
            tr("Back to what I typed"),
            false,
            false,
        );
        Some(dialog(
            title,
            tr(
                "Nothing is lost: choose what to keep. The rest of your changes and theirs is kept.",
            ),
            680.,
            vec![rows.into_any_element()],
            None,
            vec![
                back.on_click(show(cx, None)).into_any_element(),
                spacer(),
                main_button(tr("Save these choices"), cx),
            ],
        ))
    }
}

/// One of two versions: whose it is, and what it says.
fn card(
    index: usize,
    theirs: bool,
    chosen: bool,
    who: String,
    text: String,
    cx: &mut Context<Workspace>,
) -> impl IntoElement {
    let side = if theirs { "theirs" } else { "mine" };
    let id = format!("collaboration-keep-{side}-{index}");
    let (border, ground) = if chosen {
        (theme::ACCENT, 0xeef6f4)
    } else {
        (0xb9c1bb, theme::PANEL)
    };
    div()
        .id(gpui::SharedString::from(id.clone()))
        .debug_selector(move || id)
        .role(AriaRole::RadioButton)
        .aria_label(format!("{who}: {text}"))
        .aria_selected(chosen)
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap_3()
        .px_4()
        .py_3()
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(border))
        .bg(rgb(ground))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| this.choose(index, theirs, cx)))
        .child(
            div()
                .size(px(18.))
                .flex_none()
                .rounded_full()
                .border_1()
                .border_color(rgb(border))
                .flex()
                .items_center()
                .justify_center()
                .when(chosen, |d| {
                    d.child(div().size(px(10.)).rounded_full().bg(rgb(theme::ACCENT)))
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(who),
                )
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::INK))
                        .line_clamp(4)
                        .child(text),
                ),
        )
}
