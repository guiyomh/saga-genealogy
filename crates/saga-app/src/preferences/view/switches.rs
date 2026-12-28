//! The check boxes: the import, the warnings.

use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px};
use gpui_component::input::Input;

use crate::i18n::tr;
use crate::preferences::components::form::{check, heading, hint, row};
use crate::preferences::panels::WARNINGS;
use crate::preferences::settings::{get_bool, set};
use crate::preferences::view::{Preferences, PreferencesEvent};

impl Preferences {
    /// A checkbox of the preferences: `add_checkbox`, the key turned over at each click.
    pub fn toggle(&mut self, key: &'static str, cx: &mut Context<Self>) {
        set(key, !get_bool(key));
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    pub(super) fn checkbox(
        &self,
        key: &'static str,
        label: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = format!("pref-{}", key.replace('.', "-"));
        check(id, tr(label), get_bool(key))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(key, cx)))
    }

    pub(super) fn render_import(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tagging = get_bool("preferences.tag-on-import");
        let tag = self.field("preferences.tag-on-import-format").cloned();
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Import")))
            .child(row(
                tr("Tag Records"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.checkbox("preferences.tag-on-import", "Add tag on import", cx))
                    .child(
                        div()
                            .w(px(320.))
                            .children(tag.map(|state| Input::new(&state).disabled(!tagging))),
                    )
                    .child(hint(tr(
                        "Specified tag will be added to all records on import.\nClear to set default value.",
                    ))),
            ))
            .child(row(
                tr("Source GEDCOM import"),
                self.checkbox(
                    "preferences.default-source",
                    "Add default source on GEDCOM import",
                    cx,
                ),
            ))
            .into_any_element()
    }

    pub(super) fn render_warnings(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div().flex().flex_col().gap_3();
        for (label, key) in WARNINGS {
            list = list.child(self.checkbox(key, label, cx));
        }
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Warnings")))
            .child(row(tr("Warnings and Error dialogs"), list))
            .into_any_element()
    }
}
