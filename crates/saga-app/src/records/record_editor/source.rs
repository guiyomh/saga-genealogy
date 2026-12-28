//! The editor of a source (D19).

use gpui::prelude::*;
use gpui::{Context, div};
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::records::editor::sections::{backref_section, ref_section, section_card};
use crate::records::record_editor::cells::add_data;
use crate::records::record_editor::{NewRepository, RecordEditor};
use crate::ui::form::{label, link};

impl RecordEditor {
    pub(super) fn render_source(
        &mut self,
        cx: &mut Context<Self>,
    ) -> (gpui::AnyElement, gpui::AnyElement) {
        let skip: Vec<Handle> = self
            .reporefs
            .items(cx)
            .into_iter()
            .filter_map(|r| r.r#ref)
            .collect();
        let left = self
            .render_fields(cx)
            .child(label(tr("Repositories where to find it")))
            .child(
                self.reporefs
                    .render("reporefs", |this: &mut Self| &mut this.reporefs, None, cx),
            )
            .child(self.repositories.render(
                "repository",
                &skip,
                |this: &mut Self, choice, window, cx| this.set_link(Some(choice), window, cx),
                cx,
            ))
            .child(
                link("record-new-repository", tr("New repository…"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(NewRepository))),
            )
            .child(self.tags.render(cx))
            .into_any_element();
        let data = self
            .data
            .render("data", |this: &mut Self| &mut this.data, Some(add_data), cx);
        let mut right = div().flex().flex_col().gap_3().child(section_card(
            "data",
            tr("Data"),
            self.data.summary(cx),
            self.data.len(),
            self.open.contains("data"),
            |this: &mut Self| this.toggle("data"),
            Some(data),
            cx,
        ));
        for (i, list) in self.refs.iter().enumerate() {
            right = right.child(ref_section(list, i, cx));
        }
        right = right.child(backref_section(
            "used-by",
            tr("Used by"),
            &self.backrefs,
            self.open.contains("used-by"),
            |this: &mut Self| this.toggle("used-by"),
            cx,
        ));
        (left, right.into_any_element())
    }
}
