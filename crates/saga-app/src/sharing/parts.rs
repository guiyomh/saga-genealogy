//! The parts a shared tree is drawn with (`crate::sharing::collaboration`): the people, the fields, the notes and the frame of the dialogs, which `crate::shell::sharing::dialogs` puts together. The mock-ups are the user's choice (`port/notes.md`, M9).

use gpui::{
    AnyElement, Div, Entity, FontWeight, Role as AriaRole, Stateful, div, prelude::*, px, rgb, svg,
};
use gpui_component::input::{Input, InputState};

use crate::i18n::{current_language, tr};
use crate::sharing::collaboration::{Sharing, Visiting};
use crate::start::lock_dialog::frame;
use crate::ui::assets::icon;
use crate::ui::{fonts, theme};

/// The band and the frame of a tree that is on another computer.
pub(crate) const REMOTE: u32 = 0x274c77;
/// The same while the connection is lost, and the ground and ink of its box.
pub(crate) const CUT: u32 = 0x8a5208;
pub(crate) const CUT_TINT: u32 = 0xfbf1dd;
/// The colours of the people, in their order; the owner has the first.
const PEOPLE: [u32; 6] = [
    theme::ACCENT,
    0x7a4f9e,
    0x2f6690,
    0x8a5a12,
    0xb26b45,
    0x56627a,
];
pub(crate) const OFFLINE: u32 = 0xa3aaa5;

/// `text` with a person's name in place of `%s`, and in French the elision before a vowel: "l'arbre d'Anne".
pub(crate) fn with_name(text: &str, name: &str) -> String {
    let vowel = name
        .chars()
        .next()
        .is_some_and(|c| "aeiouyhàâäéèêëîïôöùûüœæ".contains(c.to_lowercase().next().unwrap_or(c)));
    if vowel && current_language().starts_with("fr") {
        return text.replace("de %s", "d'%s").replace("%s", name);
    }
    text.replace("%s", name)
}

/// The round mark of a person: the first letter of their name.
pub(crate) fn avatar(name: &str, color: u32, size: f32) -> Div {
    let letter = name.chars().next().map(|c| c.to_uppercase().to_string());
    div()
        .size(px(size))
        .flex_none()
        .rounded_full()
        .bg(rgb(color))
        .text_color(rgb(theme::PANEL))
        .text_size(px(size * 0.45))
        .font_weight(FontWeight::SEMIBOLD)
        .flex()
        .items_center()
        .justify_center()
        .child(letter.unwrap_or_default())
}

pub(crate) fn person_color(index: usize) -> u32 {
    PEOPLE[index % PEOPLE.len()]
}

pub(crate) fn picture(name: &str, color: u32, size: f32) -> impl IntoElement {
    svg()
        .path(icon(name))
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

/// A button of the box: the width of the rail.
pub(crate) fn side_button(id: &'static str, text: String, image: Option<&str>) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(AriaRole::Button)
        .aria_label(text.clone())
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .gap_1p5()
        .px_2()
        .py_1()
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(0xc9cfca))
        .bg(rgb(theme::PANEL))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::INK))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .children(image.map(|name| picture(name, theme::INK, 14.)))
        .child(text)
}

/// A field with its label, and a word under it.
pub(crate) fn field(label: String, state: &Entity<InputState>, help: Option<String>) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::INK))
                .child(label.clone()),
        )
        .child(Input::new(state).aria_label(label))
        .children(help.map(|help| {
            div()
                .text_size(px(12.))
                .text_color(rgb(theme::MUTED))
                .child(help)
        }))
}

/// A remark in a dialog.
pub(crate) fn note(text: String, warning: bool) -> Div {
    let (ground, ink) = if warning {
        (CUT_TINT, CUT)
    } else {
        (theme::BG, theme::MUTED)
    };
    div()
        .flex()
        .gap_2p5()
        .px(px(14.))
        .py_3()
        .rounded(px(10.))
        .bg(rgb(ground))
        .text_size(px(14.))
        .text_color(rgb(theme::INK))
        .child(div().pt_0p5().child(picture("info", ink, 18.)))
        .child(div().flex_1().min_w_0().child(text))
}

/// The shape of every dialog of the collaboration: a title, a sentence, the content, the buttons.
pub(crate) fn dialog(
    title: String,
    lead: String,
    width: f32,
    content: Vec<AnyElement>,
    error: Option<String>,
    buttons: Vec<AnyElement>,
) -> AnyElement {
    let body = div()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .font_family(fonts::TITLE)
                        .text_size(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(title.clone()),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(rgb(theme::MUTED))
                        .child(lead),
                ),
        )
        .children(content)
        .children(error.map(|error| {
            div()
                .id("collaboration-error")
                .debug_selector(|| "collaboration-error".to_owned())
                .role(AriaRole::Alert)
                .text_size(px(14.))
                .text_color(rgb(0xa3302a))
                .child(error)
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2p5()
                .pt_1()
                .children(buttons),
        );
    frame("collaboration-dialog", title, AriaRole::Dialog, width, body).into_any_element()
}

pub(crate) fn spacer() -> AnyElement {
    div().flex_1().into_any_element()
}

pub(crate) fn ended_title(revoked: bool, host: &str) -> String {
    if revoked {
        with_name(&tr("You are not in the tree of %s any more"), host)
    } else {
        tr("%s has stopped sharing").replace("%s", host)
    }
}

/// The people of a shared tree on its owner's computer: the owner, then the guests who are there.
pub(crate) fn sharing_people(sharing: &Sharing) -> Vec<(String, u32)> {
    let me = sharing.host.people().into_iter().next();
    let guests = sharing.host.guests();
    let there = guests.into_iter().enumerate().filter(|(_, g)| g.online);
    me.map(|name| (name, person_color(0)))
        .into_iter()
        .chain(there.map(|(i, g)| (g.name, person_color(i + 1))))
        .collect()
}

pub(crate) fn visitors(visit: &Visiting) -> Vec<(String, u32)> {
    let people = visit.people.iter().cloned().enumerate();
    people.map(|(i, name)| (name, person_color(i))).collect()
}

pub(crate) fn person_line(name: &str, color: u32, title: String, text: String) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(avatar(name, color, 34.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_size(px(15.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::INK))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(text),
                ),
        )
}
