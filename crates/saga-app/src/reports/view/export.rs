//! Making the file of a report, printing it, and the paper it is made for.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Role, Window, div, px, rgb};
use saga_chart::page::Orientation;
use saga_reports::docgen::DocFormat;
use saga_reports::drawreport::output::MosaicChoice;

use crate::failure::Failure;
use crate::i18n::tr;
use crate::reports::components::form::{card, choice_line, muted};
use crate::reports::model as reports;
use crate::reports::view::picker::Pick;
use crate::reports::view::values::mosaic_label;
use crate::reports::view::{PREVIEW_HEIGHT, ReportsView};
use crate::ui::form::{chip, link};
use crate::ui::picture::spinner;
use crate::ui::theme;

impl ReportsView {
    /// "Export…": the file asked for, in the chosen format, then the report written to it away from the window (`ReportDialog.on_ok_clicked`) and opened in the system's viewer.
    pub fn ask_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ready() {
            return;
        }
        let (Some(form), Some(choice)) = (&self.form, &self.choice) else {
            return;
        };
        let name = saga_model::path::file_name(&reports::wording(&form.pdata.name()));
        let directory = crate::session::dirs_home();
        let path = cx.prompt_for_new_path(&directory, Some(&format!("{name}.{}", choice.format)));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = path.await {
                let _ = this.update(cx, |this, cx| this.export(path, true, cx));
            }
        })
        .detach();
    }

    /// Write the report to `path` away from the window, with the options on screen and the export's choice; then open it in the system's viewer if `open`.
    pub fn export(&mut self, path: PathBuf, open: bool, cx: &mut Context<Self>) {
        let choice = self.choice.clone();
        self.printed = false;
        self.write(path, choice, open, cx);
    }

    /// "Print…": GPUI cannot print, so the report is written as a PDF in the temporary folder, on which the system's print dialog is opened ([`Self::hand_over`]).
    pub fn print(&mut self, cx: &mut Context<Self>) {
        if !self.ready() || self.printing {
            return;
        }
        let (Some(form), Some(choice)) = (&self.form, &self.choice) else {
            return;
        };
        let name = reports::wording(&form.pdata.name());
        let mut choice = choice.clone();
        choice.format = DocFormat::Pdf;
        if let Some(path) = self.print_file(&name, cx) {
            self.write(path, Some(choice), true, cx);
        }
    }

    /// A document just written, given to the system: the print dialog when it is for printing, else the viewer of its format. Without a print dialog, the PDF viewer, from which it is printed.
    pub(super) fn hand_over(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !self.printed {
            cx.open_with_system(&saga_model::path::to_system(&path));
            return;
        }
        self.printing = true;
        let printer = self.printer;
        cx.spawn(async move |this, cx| {
            let file = path.clone();
            let shown = cx.background_spawn(async move { printer(&file) }).await;
            let _ = this.update(cx, |this, cx| {
                this.printing = false;
                if !shown {
                    cx.open_with_system(&saga_model::path::to_system(&path));
                } else if this.printed {
                    // Printed or not, the system's dialog has said it.
                    this.exported = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The file a document called `name` is printed from, in the temporary folder.
    pub(super) fn print_file(&mut self, name: &str, cx: &mut Context<Self>) -> Option<PathBuf> {
        let folder = std::env::temp_dir().join("saga-print");
        if let Err(error) = std::fs::create_dir_all(&folder) {
            self.exported = Some(Err(Failure::new(format!("{}: {error}", folder.display()))));
            cx.notify();
            return None;
        }
        self.printed = true;
        Some(folder.join(format!("{}.pdf", saga_model::path::file_name(name))))
    }

    /// Write the report to `path` as `choice` says, away from the window.
    pub(super) fn write(
        &mut self,
        path: PathBuf,
        choice: Option<reports::ExportChoice>,
        open: bool,
        cx: &mut Context<Self>,
    ) {
        let tree_path = self.tree_path(cx);
        let (Some(form), Some(choice), Some(tree_path)) = (self.form.as_mut(), choice, tree_path)
        else {
            self.exported = Some(Err(tr("No tree is open.").into()));
            cx.notify();
            return;
        };
        self.exporting = true;
        self.exported = None;
        let pdata = form.pdata;
        let values = form.values();
        let options_file = self.options_file.clone();
        let filename = saga_model::path::text(&path);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let file = filename.clone();
            let result = cx
                .background_spawn(async move {
                    let (db, mut form) =
                        reports::reopen(&tree_path, pdata, &values, &options_file)?;
                    form.export(&db, &choice, &file)?;
                    // Gramps saves the options, the paper with them, when the report is made.
                    let _ = form.save();
                    Ok(())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.exporting = false;
                if result.is_ok() && open {
                    this.hand_over(path, cx);
                }
                this.exported = Some(result.map(|()| filename));
                cx.notify();
            });
        })
        .detach();
    }

    /// What the last export did: being written, saved to its file, or why it could not be.
    pub(super) fn render_exported(&self) -> Vec<AnyElement> {
        let mut parts = Vec::new();
        if self.exporting {
            let text = match (self.books.name().is_some(), self.printed) {
                (true, false) => tr("The book is being made…"),
                (true, true) => tr("The book is being made; the print window will then open…"),
                (false, false) => tr("The report is being made…"),
                (false, true) => tr("The report is being made; the print window will then open…"),
            };
            parts.push(
                div()
                    .id("reports-exporting")
                    .debug_selector(|| "reports-exporting".to_owned())
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .p_3()
                    .rounded(px(12.))
                    .text_size(px(13.))
                    .bg(rgb(theme::ACCENT_TINT))
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(spinner("reports-exporting-spinner", 18.))
                    .child(div().flex_1().min_w_0().child(text))
                    .into_any_element(),
            );
        }
        match &self.exported {
            Some(Ok(file)) => {
                parts.push(
                    div()
                        .id("reports-exported")
                        .p_3()
                        .rounded(px(12.))
                        .text_size(px(13.))
                        .bg(rgb(0xe3f1ea))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(div().flex_1().min_w_0().child(if self.printing {
                            tr("The print window is open.")
                        } else if self.printed {
                            tr("Opened in the PDF viewer: print it from there.")
                        } else {
                            tr("Saved to %s").replace("%s", &saga_model::path::shown(file))
                        }))
                        .child({
                            let path = PathBuf::from(file);
                            link("reports-open-exported", tr("Open"))
                                .debug_selector(|| "reports-open-exported".to_owned())
                                .flex_none()
                                .font_weight(FontWeight::SEMIBOLD)
                                .on_click(move |_, _, cx| {
                                    cx.open_with_system(&saga_model::path::to_system(&path))
                                })
                        })
                        .into_any_element(),
                );
            }
            Some(Err(message)) => {
                parts.push(
                    div()
                        .id("reports-export-error")
                        .p_3()
                        .rounded(px(12.))
                        .text_size(px(13.))
                        .bg(rgb(0xfbe3df))
                        .child(message.0.clone())
                        .into_any_element(),
                );
            }
            None => {}
        }
        parts
    }

    /// The export card: the format, the paper, and for a chart the mosaics Saga suggests and the preview of the chosen one; for another report, the orientation.
    pub(super) fn render_export(&self, cx: &mut Context<Self>) -> AnyElement {
        let (Some(form), Some(choice)) = (&self.form, &self.choice) else {
            return div().into_any_element();
        };
        let mut card =
            card("reports-export-card").child(crate::ui::form::label(tr("Print and export")));
        let formats = reports::formats(form.pdata)
            .iter()
            .map(|(format, _)| {
                let format = *format;
                let ext = format.extension();
                chip(
                    format!("export-format-{ext}"),
                    ext.to_uppercase(),
                    choice.format == format,
                )
                .debug_selector(move || format!("export-format-{ext}"))
                .on_click(cx.listener(move |this, _, _, cx| this.choose(|c| c.format = format, cx)))
                .into_any_element()
            })
            .collect();
        card = card.child(choice_line(tr("Format"), formats));
        card = card.child(self.paper_line(&reports::PAPERS, choice, cx));
        if !reports::takes_mosaic(form.pdata) {
            card = card.child(self.orientation_line(choice, cx));
            return card.into_any_element();
        }
        // The lines of the sheets are there from the start, empty and dimmed until the suggestions come, so that nothing moves when they do.
        let no_suggestions = Vec::new();
        let (suggestions, error) = match &self.layout {
            Some(Ok(layout)) => (&layout.suggestions, None),
            Some(Err(message)) => (&no_suggestions, Some(message.clone())),
            None => (&no_suggestions, None),
        };
        {
            {
                let chosen = |mosaic: &saga_chart::tile::Mosaic| {
                    choice.mosaic.as_ref().is_some_and(|m| {
                        (m.columns, m.rows, m.orientation)
                            == (mosaic.columns, mosaic.rows, mosaic.orientation)
                    })
                };
                let current = match (&choice.mosaic, suggestions.iter().find(|m| chosen(m))) {
                    (_, Some(mosaic)) => mosaic_label(mosaic),
                    (Some(m), None) => mosaic_label(&saga_chart::tile::Mosaic {
                        columns: m.columns,
                        rows: m.rows,
                        orientation: m.orientation,
                        scale: 0.0,
                        fill: -1.0,
                    }),
                    (None, None) => "…".to_owned(),
                };
                let entries = suggestions
                    .iter()
                    .map(|mosaic| {
                        let on = chosen(mosaic);
                        let mosaic = *mosaic;
                        let pick: Pick = std::rc::Rc::new(move |this, cx| {
                            this.choose(|c| c.mosaic = Some(reports::mosaic_choice(&mosaic)), cx)
                        });
                        (mosaic_label(&mosaic), on, pick)
                    })
                    .collect();
                let available = !suggestions.is_empty();
                card = card.child(choice_line(
                    tr("Sheets"),
                    vec![self.drop_down("export-mosaic", current, entries, available, cx)],
                ));
                let by_hand = match &choice.mosaic {
                    Some(mosaic) => self.mosaic_by_hand(mosaic, cx),
                    None => vec![
                        div()
                            .opacity(0.45)
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(self.mosaic_by_hand(
                                &MosaicChoice {
                                    columns: 1,
                                    rows: 1,
                                    orientation: Orientation::Portrait,
                                    texts: Default::default(),
                                },
                                cx,
                            ))
                            .into_any_element(),
                    ],
                };
                card = card.child(choice_line(tr("By hand"), by_hand));
            }
        }
        if let Some(Failure(message)) = error {
            card = card.child(muted(message));
        }
        // The preview keeps its room while it is made: the last one, dimmed, under the word that it is being made, so that nothing below moves.
        let computing = self.laying_out || (self.preview.is_none() && self.layout.is_none());
        card = card.child(
            div()
                .id("export-preview")
                .debug_selector(|| "export-preview".to_owned())
                .relative()
                .w_full()
                .h(px(PREVIEW_HEIGHT))
                .rounded(px(10.))
                .bg(rgb(0xeceee9))
                .p_3()
                .flex()
                .items_center()
                .justify_center()
                .children(self.preview.clone().map(|image| {
                    gpui::img(image)
                        .max_w_full()
                        .max_h_full()
                        .object_fit(gpui::ObjectFit::Contain)
                        .when(computing, |d| d.opacity(0.35))
                }))
                .when(computing, |d| {
                    d.child(
                        div()
                            .id("export-preview-computing")
                            .debug_selector(|| "export-preview-computing".to_owned())
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .px_3()
                                    .py_1()
                                    .rounded_full()
                                    .bg(rgb(theme::PANEL))
                                    .text_size(px(13.))
                                    .text_color(rgb(theme::MUTED))
                                    .child(tr("Computing the preview…")),
                            ),
                    )
                }),
        );
        card.into_any_element()
    }

    /// The papers of an export, by name.
    pub(super) fn paper_line(
        &self,
        names: &[&str],
        choice: &reports::ExportChoice,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let papers = names
            .iter()
            .map(|paper| {
                let paper = paper.to_string();
                let selector = format!("export-paper-{paper}");
                chip(
                    format!("export-paper-{paper}"),
                    paper.clone(),
                    choice.paper == paper,
                )
                .debug_selector(move || selector.clone())
                .on_click(
                    cx.listener(move |this, _, _, cx| this.choose(|c| c.paper = paper.clone(), cx)),
                )
                .into_any_element()
            })
            .collect();
        choice_line(tr("Paper"), papers)
    }

    /// The orientation of the pages of an export.
    pub(super) fn orientation_line(
        &self,
        choice: &reports::ExportChoice,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let orientations = [
            (saga_reports::docgen::PAPER_PORTRAIT, tr("Portrait")),
            (saga_reports::docgen::PAPER_LANDSCAPE, tr("Landscape")),
        ]
        .into_iter()
        .map(|(value, text)| {
            chip(
                format!("export-orientation-{value}"),
                text,
                choice.orientation == value,
            )
            .on_click(cx.listener(move |this, _, _, cx| this.choose(|c| c.orientation = value, cx)))
            .into_any_element()
        })
        .collect();
        choice_line(tr("Orientation"), orientations)
    }

    /// The mosaic set by hand: its columns and rows, each with − and +, and the orientation of its sheets.
    fn mosaic_by_hand(&self, mosaic: &MosaicChoice, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let step = |id: &'static str,
                    text: &'static str,
                    change: fn(&mut MosaicChoice),
                    cx: &mut Context<Self>| {
            chip(id, text.to_owned(), false)
                .debug_selector(move || id.to_owned())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.choose(
                        |c| {
                            if let Some(m) = c.mosaic.as_mut() {
                                change(m);
                            }
                        },
                        cx,
                    )
                }))
                .into_any_element()
        };
        let count = |text: String| {
            div()
                .pt_1()
                .text_size(px(13.))
                .child(text)
                .into_any_element()
        };
        let mut items = vec![
            step(
                "mosaic-columns-less",
                "−",
                |m| m.columns = m.columns.saturating_sub(1).max(1),
                cx,
            ),
            count(tr("%d columns").replace("%d", &mosaic.columns.to_string())),
            step(
                "mosaic-columns-more",
                "+",
                |m| m.columns = (m.columns + 1).min(reports::MAX_SIDE),
                cx,
            ),
            step(
                "mosaic-rows-less",
                "−",
                |m| m.rows = m.rows.saturating_sub(1).max(1),
                cx,
            ),
            count(tr("%d rows").replace("%d", &mosaic.rows.to_string())),
            step(
                "mosaic-rows-more",
                "+",
                |m| m.rows = (m.rows + 1).min(reports::MAX_SIDE),
                cx,
            ),
        ];
        for (orientation, text) in [
            (Orientation::Portrait, tr("portrait")),
            (Orientation::Landscape, tr("landscape")),
        ] {
            let on = mosaic.orientation == orientation;
            items.push(
                chip(format!("mosaic-{orientation:?}"), text, on)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choose(
                            |c| {
                                if let Some(m) = c.mosaic.as_mut() {
                                    m.orientation = orientation;
                                }
                            },
                            cx,
                        )
                    }))
                    .into_any_element(),
            );
        }
        items
    }
}
