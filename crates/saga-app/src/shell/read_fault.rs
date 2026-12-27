//! What the window says when the open tree could not be read.
//!
//! A Saga addition, not a port. The reads of `saga_db::DbGeneric` that have no error to return (the counts, the lists of handles, the settings of the tree) give an empty value when the storage fails, and the database keeps the error (`DbGeneric::take_storage_error`). Until Saga showed it, the user saw a shorter list and learnt why only when the tree was closed (`port/notes.md`, M9).

use super::*;

impl Workspace {
    /// Take the error the tree kept of a read that failed since the window was last drawn, to show it.
    pub(super) fn note_read_fault(&mut self) {
        let Some(tree) = &mut self.tree else {
            self.read_fault = None;
            return;
        };
        if let Some(error) = tree.db.take_storage_error() {
            log::error!("{}: {error}", tree.path.display());
            // The first error is the cause; those that follow are often its echo, and a band the user hid stays hidden for this tree.
            if !matches!(&self.read_fault, Some((path, _, _)) if *path == tree.path) {
                self.read_fault = Some((tree.path.clone(), error.to_string().into(), true));
            }
        }
    }

    /// The error of a failed read of the open tree, while its band is shown.
    pub fn read_fault(&self) -> Option<&SharedString> {
        let (path, error, shown) = self.read_fault.as_ref()?;
        (*shown && self.tree.as_ref()?.path == *path).then_some(error)
    }

    /// The band that says the tree could not be read, with the error and a button that hides it.
    pub(super) fn render_read_fault(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let error = self.read_fault()?.clone();
        let title = tr("Saga could not read all of this tree");
        let text = tr(
            "What is shown may be incomplete. Close the tree and open it again; if this comes back, go back to a backup.",
        );
        Some(
            div()
                .id("read-fault")
                .debug_selector(|| "read-fault".to_owned())
                .role(Role::Alert)
                .aria_label(format!("{title}. {text} {error}"))
                .flex_none()
                .flex()
                .items_center()
                .gap_2p5()
                .px_4()
                .py_1p5()
                .bg(rgb(theme::DANGER))
                .text_size(px(14.))
                .text_color(rgb(theme::PANEL))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(
                    div()
                        .id("read-fault-text")
                        .flex_1()
                        .min_w_0()
                        .pl_2()
                        .truncate()
                        .tooltip({
                            let error = error.clone();
                            move |window, cx| Tooltip::new(error.clone()).build(window, cx)
                        })
                        .child(format!("{text} ({error})")),
                )
                .child(
                    div()
                        .id("read-fault-hide")
                        .debug_selector(|| "read-fault-hide".to_owned())
                        .role(Role::Button)
                        .aria_label(tr("Hide"))
                        .px_2p5()
                        .py_0p5()
                        .rounded(px(7.))
                        .border_1()
                        .border_color(rgb(theme::PANEL))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some((_, _, shown)) = &mut this.read_fault {
                                *shown = false;
                            }
                            cx.notify();
                        }))
                        .child(tr("Hide")),
                )
                .into_any_element(),
        )
    }
}
