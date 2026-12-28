//! The editor of a repository (D20).

use gpui::prelude::*;
use gpui::{Context, div};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;

use crate::i18n::{gramps, tr};
use crate::records::editor::choices::back_references;
use crate::records::editor::sections::{backref_section, ref_section};
use crate::records::record_editor::RecordEditor;
use crate::records::record_editor::cells::{add_address, add_url};
use crate::ui::form::label;

/// The tree's repositories with their names.
pub(super) fn repository_choices(db: &DbGeneric) -> Vec<(Handle, String)> {
    db.iter_repositories()
        .filter_map(Result::ok)
        .filter_map(|r| Some((r.handle.clone()?, r.get_name().to_owned())))
        .collect()
}

/// `SourceBackRefList` of a repository: the sources that hold a reference to it, "Title · call number".
pub(super) fn repository_holdings(db: &DbGeneric, handle: &str) -> Vec<(String, Handle, String)> {
    back_references(db, handle)
        .into_iter()
        .map(|(class, h, label)| {
            let number = db
                .get_source_from_handle(&h)
                .ok()
                .and_then(|s| {
                    s.reporef_list
                        .iter()
                        .find(|r| r.r#ref.as_deref() == Some(handle))
                        .map(|r| r.get_call_number().clone())
                })
                .filter(|n| !n.is_empty());
            let label = match number {
                Some(n) => format!("{label} · {n}"),
                None => label,
            };
            (class, h, label)
        })
        .collect()
}

impl RecordEditor {
    pub(super) fn render_repository(
        &mut self,
        cx: &mut Context<Self>,
    ) -> (gpui::AnyElement, gpui::AnyElement) {
        let left = self
            .render_fields(cx)
            .child(label(gramps("Addresses")))
            .child(self.addresses.render(
                "addresses",
                |this: &mut Self| &mut this.addresses,
                Some(add_address),
                cx,
            ))
            .child(label(gramps("Internet")))
            .child(
                self.urls
                    .render("urls", |this: &mut Self| &mut this.urls, Some(add_url), cx),
            )
            .child(self.tags.render(cx))
            .into_any_element();
        let mut right = div().flex().flex_col().gap_3();
        for (i, list) in self.refs.iter().enumerate() {
            right = right.child(ref_section(list, i, cx));
        }
        right = right.child(backref_section(
            "held",
            tr("Sources held"),
            &self.backrefs,
            self.open.contains("held"),
            |this: &mut Self| this.toggle("held"),
            cx,
        ));
        (left, right.into_any_element())
    }
}
