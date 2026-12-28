//! The editor of a place (D18).

use gpui::prelude::*;
use gpui::{Context, Role, div, px, rgb};
use gpui_component::input::Input;
use saga_model::baseobj::Handle;

use crate::i18n::{gramps, tr};
use crate::records::editor::choices::date_text;
use crate::records::editor::sections::{backref_section, ref_section, section_card};
use crate::records::record_editor::cells::{add_alt_name, add_url};
use crate::records::record_editor::{PlaceChanged, RecordEditor};
use crate::ui::form::label;
use crate::ui::theme;

impl RecordEditor {
    pub(super) fn render_place(
        &mut self,
        cx: &mut Context<Self>,
    ) -> (gpui::AnyElement, gpui::AnyElement) {
        // `update_title`: the workspace computes the title when the name or the enclosing places change.
        let key = format!(
            "{}|{}",
            self.field("name", cx),
            self.enclosed_by
                .items(cx)
                .iter()
                .map(|r| format!("{:?}{}", r.r#ref, date_text(&r.date)))
                .collect::<Vec<_>>()
                .join(";")
        );
        if self.preview_key.as_ref() != Some(&key) {
            self.preview_key = Some(key);
            cx.emit(PlaceChanged);
        }
        let skip: Vec<Handle> = self
            .enclosed_by
            .items(cx)
            .into_iter()
            .filter_map(|r| r.r#ref)
            .collect();
        let left = self
            .render_fields(cx)
            .child(label(tr("Paste coordinates")))
            .child(Input::new(&self.paste))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr("Paste “latitude, longitude” copied from a map site.")),
            )
            .child(label(tr("Enclosed By")))
            .child(self.enclosed_by.render(
                "enclosed-by",
                |this: &mut Self| &mut this.enclosed_by,
                None,
                cx,
            ))
            .child(self.places.render(
                "enclosing",
                &skip,
                |this: &mut Self, choice, window, cx| this.set_link(Some(choice), window, cx),
                cx,
            ))
            .child(label(tr("Displayed title")))
            .child(
                div()
                    .id("place-title")
                    .role(Role::Status)
                    .aria_label(self.title_preview.clone())
                    .text_sm()
                    .child(self.title_preview.clone()),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr("computed, by the place format")),
            )
            .child(label(tr("Alternative Names")))
            .child(self.alt_names.render(
                "alt-names",
                |this: &mut Self| &mut this.alt_names,
                Some(add_alt_name),
                cx,
            ))
            .child(self.tags.render(cx))
            .into_any_element();
        let enclosed: Vec<(String, Handle, String)> = self
            .backrefs
            .iter()
            .filter(|(c, _, _)| c == "Place")
            .cloned()
            .collect();
        let used: Vec<(String, Handle, String)> = self
            .backrefs
            .iter()
            .filter(|(c, _, _)| c != "Place")
            .cloned()
            .collect();
        let mut right = div().flex().flex_col().gap_3().child(backref_section(
            "enclosed",
            tr("Places enclosed"),
            &enclosed,
            self.open.contains("enclosed"),
            |this: &mut Self| this.toggle("enclosed"),
            cx,
        ));
        for (i, list) in self.refs.iter().enumerate() {
            right = right.child(ref_section(list, i, cx));
        }
        let urls = self
            .urls
            .render("urls", |this: &mut Self| &mut this.urls, Some(add_url), cx);
        right = right
            .child(section_card(
                "urls",
                gramps("Internet"),
                self.urls.summary(cx),
                self.urls.len(),
                self.open.contains("urls"),
                |this: &mut Self| this.toggle("urls"),
                Some(urls),
                cx,
            ))
            .child(backref_section(
                "used-by",
                tr("Used by"),
                &used,
                self.open.contains("used-by"),
                |this: &mut Self| this.toggle("used-by"),
                cx,
            ));
        (left, right.into_any_element())
    }
}
