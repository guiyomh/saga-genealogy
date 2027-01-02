//! The import and export screen of the D3 mockup: the import on the left (a file dropped on the zone, or chosen; into the open tree or into a new one; the formats Saga reads), the progress of the running job then the report of the last import in the middle (the new objects by type, then the messages to examine), the export on the right (format, content, the option box's filters). The tree's title is renamed at the top (`CLIDbManager.rename_database`).
//!
//! The work runs in the workspace (`crate::shell`), on a background thread; this view only shows its state and says what the user asked ([`ExchangeEvent`]). The mockup's "Find duplicates" button waits for gramps/gen/merge and the duplicates tool and is hidden in v1; the Gramps package (`.gpkg`), CSV and vCard formats are not ported and are not listed (`port/notes.md`, M7).

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    Context, Entity, EventEmitter, ExternalPaths, FontWeight, Role, SharedString, Window, div,
    prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputState};
use saga_model::baseobj::Handle;

use crate::i18n::{gramps, tr};
use crate::ui::form::{button, chip, label, link, text_input};
use crate::ui::{fonts, theme};
use saga_usecases::exchange::{
    COUNTED, Content, ExportChoice, ExportFormat, ExportReport, Format, GedcomVersion,
    ImportReport, Message, MessageKind, Progress, type_name,
};

/// What the screen asks of the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExchangeEvent {
    /// Choose a file to import, with the platform's dialog.
    ChooseImport,
    /// Import this file (dropped on the zone).
    Import(PathBuf),
    /// Stop the running import.
    Cancel,
    /// Export with these choices: the workspace asks where.
    Export(ExportChoice),
    /// Open the tree an import created.
    OpenTree(PathBuf),
    /// Give the open tree this title.
    Rename(String),
}

/// What runs.
#[derive(Debug, Clone)]
pub struct Job {
    /// The import or export, for the title.
    pub title: String,
    /// The file read or written.
    pub file: String,
    pub progress: Arc<Progress>,
    /// The job can be cancelled (imports, except GeneWeb, which reports no progress).
    pub cancellable: bool,
}

/// The messages shown before "Show all".
const SHOWN: usize = 8;

/// The import and export screen.
pub struct ExchangePanel {
    /// Import into a new tree rather than into the open one.
    pub into_new_tree: bool,
    /// A tree is open (the import can go into it, the export reads it).
    pub tree_open: bool,
    /// The copy of the open tree made before the last import into it.
    pub backup: Option<PathBuf>,
    pub job: Option<Job>,
    /// The report of the last import, and the new tree it went into, if any.
    pub report: Option<(ImportReport, Option<PathBuf>)>,
    /// What stopped the last import or export.
    pub failure: Option<Vec<Message>>,
    /// The last export.
    pub exported: Option<ExportReport>,
    pub show_all: bool,
    pub choice: ExportChoice,
    /// The people of the open tree, for "Whole tree (N people)".
    pub people: usize,
    /// The active person, for "Ancestors of".
    pub active: Option<(Handle, String)>,
    /// The user's custom person filters.
    pub filters: Vec<String>,
    title: Entity<InputState>,
}

impl EventEmitter<ExchangeEvent> for ExchangePanel {}

impl ExchangePanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        ExchangePanel {
            into_new_tree: true,
            tree_open: false,
            backup: None,
            job: None,
            report: None,
            failure: None,
            exported: None,
            show_all: false,
            choice: ExportChoice::default(),
            people: 0,
            active: None,
            filters: Vec::new(),
            title: text_input(window, cx, "", tr("Title of the tree")),
        }
    }

    /// What the screen shows of the open tree: whether one is open, its people and the active person; and the user's filters.
    pub fn set_tree(
        &mut self,
        people: Option<usize>,
        active: Option<(Handle, String)>,
        cx: &mut Context<Self>,
    ) {
        self.tree_open = people.is_some();
        self.people = people.unwrap_or_default();
        self.active = active;
        if let Content::Ancestors(handle) = &self.choice.content
            && self.active.as_ref().is_none_or(|(h, _)| h != handle)
        {
            self.choice.content = Content::Whole;
        }
        self.filters = saga_usecases::exchange::person_filters();
        cx.notify();
    }

    /// The open tree's title, in the rename field.
    pub fn set_title(&mut self, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.title.update(cx, |state, cx| {
            state.set_value(title.to_owned(), window, cx)
        });
    }

    /// The title typed in the field.
    pub fn title_text(&self, cx: &gpui::App) -> String {
        crate::ui::form::value(&self.title, cx)
    }

    /// Put the cursor in the title field (File > Rename Family Tree…).
    pub fn focus_title(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.title.update(cx, |state, cx| state.focus(window, cx));
    }

    /// A job started.
    pub fn start(&mut self, job: Job, cx: &mut Context<Self>) {
        self.job = Some(job);
        self.failure = None;
        cx.notify();
    }

    /// The running job's progress moved.
    pub fn tick(&mut self, cx: &mut Context<Self>) {
        cx.notify();
    }

    /// An import ended.
    pub fn imported(
        &mut self,
        result: Result<(ImportReport, Option<PathBuf>), Vec<Message>>,
        cx: &mut Context<Self>,
    ) {
        self.job = None;
        self.show_all = false;
        match result {
            Ok(report) => {
                self.report = Some(report);
                self.failure = None;
            }
            Err(messages) => self.failure = Some(messages),
        }
        cx.notify();
    }

    /// An export ended.
    pub fn exported(&mut self, result: Result<ExportReport, Vec<String>>, cx: &mut Context<Self>) {
        self.job = None;
        match result {
            Ok(report) => {
                self.exported = Some(report);
                self.failure = None;
            }
            Err(errors) => {
                self.failure = Some(
                    errors
                        .into_iter()
                        .map(|e| {
                            let (title, detail) = e.split_once('\n').unwrap_or((&e, ""));
                            Message {
                                kind: MessageKind::Error,
                                title: title.to_owned(),
                                detail: detail.to_owned(),
                            }
                        })
                        .collect(),
                )
            }
        }
        cx.notify();
    }

    fn render_import(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.job.is_some();
        let drop_zone =
            div()
                .id("import-drop")
                .role(Role::Button)
                .aria_label(tr("Drop a file here"))
                .p_6()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .rounded(px(14.))
                .border_2()
                .border_dashed()
                .border_color(rgb(0xb9c7c2))
                .bg(rgb(0xf7faf9))
                .drag_over::<ExternalPaths>(|style, _, _, _| style.bg(rgb(theme::ACCENT_TINT)))
                .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                    if this.job.is_none()
                        && let Some(path) = paths.paths().first()
                    {
                        cx.emit(ExchangeEvent::Import(path.clone()));
                    }
                }))
                .child(
                    div()
                        .text_size(px(26.))
                        .text_color(rgb(theme::ACCENT))
                        .child("⇪"),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(15.))
                        .child(tr("Drop a file here")),
                )
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .text_sm()
                        .text_color(rgb(theme::MUTED))
                        .child(tr("or"))
                        .child(link("import-browse", tr("browse the computer")).on_click(
                            cx.listener(move |this, _, _, cx| {
                                if this.job.is_none() {
                                    cx.emit(ExchangeEvent::ChooseImport);
                                }
                            }),
                        )),
                );
        let target = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                chip(
                    "import-into-new",
                    tr("Into a new tree"),
                    self.into_new_tree || !self.tree_open,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.into_new_tree = true;
                    cx.notify();
                })),
            )
            .when(self.tree_open, |d| {
                d.child(
                    chip(
                        "import-into-tree",
                        tr("Into this tree"),
                        !self.into_new_tree,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.into_new_tree = false;
                        cx.notify();
                    })),
                )
            })
            .when(self.tree_open && !self.into_new_tree, |d| {
                d.child(
                    div()
                        .id("import-into-tree-note")
                        .w_full()
                        .text_size(px(12.))
                        .text_color(rgb(theme::MUTED))
                        .child(tr(
                            "An import into the open tree cannot be undone. Saga makes a copy of the tree first.",
                        )),
                )
            });
        let mut formats = div().flex().flex_col();
        for format in Format::ALL {
            formats = formats.child(
                div()
                    .flex()
                    .justify_between()
                    .py_1()
                    .text_sm()
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_baseline()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(format.name()))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(theme::MUTED))
                                    .child(format.extension()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(theme::MUTED))
                            .child(format.note()),
                    ),
            );
        }
        card("import-card", tr("Import"))
            .w(px(330.))
            .when(busy, |d| d.opacity(0.6))
            .child(drop_zone)
            .child(target)
            .child(formats)
    }

    fn render_middle(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut middle = card("report-card", String::new()).flex_1().min_w_0();
        if let Some(job) = &self.job {
            let percent = job.progress.percent().clamp(0, 100);
            let text = job.progress.text();
            middle =
                middle
                    .child(title_line(job.title.clone()))
                    .child(muted(job.file.clone()))
                    .child(
                        div()
                            .id("progress")
                            .role(Role::ProgressIndicator)
                            .aria_label(format!("{percent}%"))
                            .h(px(10.))
                            .w_full()
                            .rounded_full()
                            .bg(rgb(theme::HOVER))
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .bg(rgb(theme::ACCENT))
                                    .w(gpui::relative(percent as f32 / 100.)),
                            ),
                    )
                    .child(muted(if text.is_empty() {
                        format!("{percent}%")
                    } else {
                        format!("{percent}% · {text}")
                    }))
                    .when(job.cancellable, |d| {
                        d.child(div().flex().child(
                            button("job-cancel", tr("Cancel"), false).on_click(
                                cx.listener(|_, _, _, cx| cx.emit(ExchangeEvent::Cancel)),
                            ),
                        ))
                    });
            return middle;
        }
        if let Some(messages) = &self.failure {
            middle = middle
                .child(title_line(tr("Not done")))
                .children(messages.iter().map(message_row));
        }
        if let Some(report) = &self.exported {
            middle = middle.child(
                div()
                    .id("export-done")
                    .role(Role::Status)
                    .p_3()
                    .rounded_md()
                    .bg(rgb(theme::ACCENT_TINT))
                    .text_sm()
                    .text_color(rgb(theme::ACCENT))
                    .child(
                        tr("Exported %d people to %s in %.1f s")
                            .replacen("%d", &report.people.to_string(), 1)
                            .replacen("%s", &report.path.display().to_string(), 1)
                            .replacen("%.1f", &seconds(report.took), 1),
                    ),
            );
        }
        let Some((report, new_tree)) = &self.report else {
            if self.failure.is_none() && self.exported.is_none() {
                middle = middle.child(muted(tr(
                    "Import a file to see here what it brought, and what to examine.",
                )));
            }
            return middle;
        };
        let name = report
            .file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut stats = div().flex().flex_wrap().gap_3();
        for key in COUNTED {
            let n = report.count(key);
            if n == 0 && !COUNTED[..5].contains(&key) {
                continue;
            }
            stats = stats.child(
                div()
                    .min_w(px(110.))
                    .p_3()
                    .rounded(px(12.))
                    .bg(rgb(0xf7f8f6))
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(23.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(n.to_string()),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(theme::MUTED))
                            .child(type_name(key)),
                    ),
            );
        }
        let total = report.messages.len();
        let shown = if self.show_all {
            total
        } else {
            total.min(SHOWN)
        };
        middle = middle
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_3()
                    .child(title_line(name))
                    .child(
                        div()
                            .id("import-done")
                            .role(Role::Status)
                            .px_3()
                            .py_1()
                            .rounded_full()
                            .bg(rgb(theme::ACCENT_TINT))
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::ACCENT))
                            .child(tr("Imported in %.1f s").replace("%.1f", &seconds(report.took))),
                    ),
            )
            .child(muted(report.format.name()))
            .when_some(
                self.backup.as_ref().filter(|_| new_tree.is_none()),
                |d, copy| {
                    d.child(
                        div().id("import-backup").child(muted(
                            tr("Your tree as it was before the import is kept in %s.")
                                .replace("%s", &copy.display().to_string()),
                        )),
                    )
                },
            )
            .child(stats)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(label(format!("{} · {total}", tr("To examine"))))
                    .when(total > SHOWN, |d| {
                        d.child(
                            link(
                                "issues-all",
                                if self.show_all {
                                    tr("Show fewer")
                                } else {
                                    tr("Show all")
                                },
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_all = !this.show_all;
                                cx.notify();
                            })),
                        )
                    }),
            )
            .child(
                div()
                    .id("issues")
                    .role(Role::List)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .overflow_y_scroll()
                    .children(report.messages[..shown].iter().map(message_row)),
            );
        if let Some(path) = new_tree.clone() {
            middle = middle.child(div().flex().gap_2().child(
                button("open-imported", tr("Open the imported tree"), true).on_click(
                    cx.listener(move |_, _, _, cx| cx.emit(ExchangeEvent::OpenTree(path.clone()))),
                ),
            ));
        }
        middle
    }

    fn render_export(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let choice = &self.choice;
        let busy = self.job.is_some() || !self.tree_open;
        let format_chip = |id: &'static str, text: String, format: ExportFormat| {
            let chip = chip(id, text, choice.format == format).debug_selector(|| id.to_owned());
            chip.on_click(cx.listener(move |this, _, _, cx| {
                this.choice.format = format;
                cx.notify();
            }))
        };
        let version_chip = |version: GedcomVersion| {
            let id = match version {
                GedcomVersion::V551 => "export-version-551",
                GedcomVersion::V70 => "export-version-70",
            };
            chip(id, version.name().to_owned(), choice.version == version)
                .debug_selector(|| id.to_owned())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.choice.version = version;
                    cx.notify();
                }))
        };
        let toggle = |id: &'static str, text: String, on: bool, set: fn(&mut ExportChoice)| {
            chip(id, format!("{} {text}", if on { "☑" } else { "☐" }), on)
                .role(Role::CheckBox)
                .debug_selector(|| id.to_owned())
                .on_click(cx.listener(move |this, _, _, cx| {
                    set(&mut this.choice);
                    cx.notify();
                }))
        };
        let mut contents = div().flex().flex_col().gap_1().child(
            chip(
                "content-whole",
                tr("Whole tree (%d people)").replace("%d", &self.people.to_string()),
                choice.content == Content::Whole,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.choice.content = Content::Whole;
                cx.notify();
            })),
        );
        if let Some((handle, name)) = self.active.clone() {
            let on = choice.content == Content::Ancestors(handle.clone());
            contents = contents.child(
                chip(
                    "content-ancestors",
                    tr("Ancestors of %s").replace("%s", &name),
                    on,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.choice.content = Content::Ancestors(handle.clone());
                    cx.notify();
                })),
            );
        }
        for (i, name) in self.filters.iter().enumerate() {
            let on = choice.content == Content::Filter(name.clone());
            let name = name.clone();
            contents = contents.child(
                chip(
                    SharedString::from(format!("content-filter-{i}")),
                    format!("{} {name}", tr("Filter:")),
                    on,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.choice.content = Content::Filter(name.clone());
                    cx.notify();
                })),
            );
        }
        // In a low window, the choices scroll above the button.
        let choices = div()
            .id("export-choices")
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(label(gramps("Format")))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(format_chip(
                        "export-gedcom",
                        Format::Gedcom.name(),
                        ExportFormat::Gedcom,
                    ))
                    .child(format_chip(
                        "export-xml",
                        Format::GrampsXml.name(),
                        ExportFormat::GrampsXml,
                    )),
            )
            .when(choice.format == ExportFormat::GrampsXml, |d| {
                d.child(toggle(
                    "export-compress",
                    tr("Compressed (gzip)"),
                    choice.compress,
                    |c| c.compress = !c.compress,
                ))
            })
            .when(choice.format == ExportFormat::Gedcom, |d| {
                let is_old = choice.version == GedcomVersion::V551;
                d.child(label(tr("Version of GEDCOM")))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .children(GedcomVersion::ALL.map(version_chip)),
                    )
                    .child(div().id("export-version-note").child(muted(if is_old {
                        tr("Read by almost every program and site.")
                    } else {
                        tr("More complete, but few programs read it yet: check that the other one accepts it.")
                    })))
                    .when(is_old, |d| {
                        d.child(toggle(
                            "export-witnesses",
                            tr("Witnesses as associations (Geneanet)"),
                            choice.witnesses,
                            |c| c.witnesses = !c.witnesses,
                        ))
                    })
            })
            .child(label(tr("Content")))
            .child(contents)
            .child(toggle(
                "export-living",
                tr("Do not include living people"),
                choice.hide_living,
                |c| c.hide_living = !c.hide_living,
            ))
            .child(toggle(
                "export-private",
                tr("Do not include records marked private"),
                choice.private,
                |c| c.private = !c.private,
            ))
            .child(
                div()
                    .p_3()
                    .rounded(px(12.))
                    .bg(rgb(0xf7f8f6))
                    .text_size(px(13.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr(
                        "For Geneanet: GEDCOM 5.5.1, witnesses as associations, living people left out.",
                    )),
            );
        card("export-card", tr("Export"))
            .w(px(320.))
            .when(busy, |d| d.opacity(0.6))
            .child(choices)
            .child(
                button("export-run", tr("Export…"), true).on_click(cx.listener(
                    move |this, _, _, cx| {
                        if this.job.is_none() && this.tree_open {
                            cx.emit(ExchangeEvent::Export(this.choice.clone()));
                        }
                    },
                )),
            )
    }
}

/// A white card of D3, with its caption.
fn card(id: &'static str, caption: String) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .rounded(px(14.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::LINE))
        .when(!caption.is_empty(), |d| d.child(label(caption)))
}

fn title_line(text: String) -> impl IntoElement {
    div()
        .flex_1()
        .font_family(fonts::TITLE)
        .text_size(px(24.))
        .font_weight(FontWeight::MEDIUM)
        .child(text)
}

fn muted(text: String) -> impl IntoElement {
    div()
        .text_size(px(13.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

fn seconds(took: std::time::Duration) -> String {
    format!("{:.1}", took.as_secs_f64())
}

/// A message of the report: a dot, the title and detail, the kind.
fn message_row(message: &Message) -> impl IntoElement {
    let (colour, kind) = match message.kind {
        MessageKind::Warning => (0xb7791f, tr("To check")),
        MessageKind::Error => (0xc2410c, tr("Error")),
    };
    div()
        .flex()
        .gap_3()
        .items_start()
        .py_2()
        .border_t_1()
        .border_color(rgb(0xeef0ed))
        .child(
            div()
                .mt(px(7.))
                .size(px(8.))
                .flex_none()
                .rounded_full()
                .bg(rgb(colour)),
        )
        .child(
            div()
                .flex_1()
                .text_sm()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(message.title.clone()),
                )
                .when(!message.detail.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(theme::MUTED))
                            .child(message.detail.clone()),
                    )
                }),
        )
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colour))
                .child(kind),
        )
}

impl Render for ExchangePanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rename = div()
            .flex()
            .items_center()
            .gap_2()
            .when(self.tree_open, |d| {
                d.child(div().w(px(260.)).child(Input::new(&self.title)))
                    .child(
                        button("rename-tree", tr("Rename"), false).on_click(cx.listener(
                            |this, _, _, cx| {
                                let text = this.title_text(cx);
                                cx.emit(ExchangeEvent::Rename(text));
                            },
                        )),
                    )
            });
        div()
            .id("exchange")
            .role(Role::Main)
            .aria_label(tr("Import and export"))
            .flex_1()
            .flex()
            .flex_col()
            .gap_5()
            .px_8()
            .py_6()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap_4()
                    .child(
                        div().flex_1().child(label(tr("Exchanges"))).child(
                            div()
                                .font_family(fonts::TITLE)
                                .text_size(px(34.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(tr("Import and export")),
                        ),
                    )
                    .child(rename),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_5()
                    .child(self.render_import(cx))
                    .child(self.render_middle(cx))
                    .child(self.render_export(cx)),
            )
    }
}

/// The failed import of D29, as a dialog over the window: the importer's error and what became of the tree (`DbLoader.import_file` shows the error in an `ErrorDialog`), the first lines of the file, what may have happened, then Copy the details, Close and Choose another file….
pub fn render_failed(
    failed: &saga_usecases::exchange::FailedImport,
    copy: crate::start::lock_dialog::Action,
    close: crate::start::lock_dialog::Action,
    choose: crate::start::lock_dialog::Action,
) -> impl IntoElement {
    use crate::start::lock_dialog::{button, frame, heading};
    let text = div()
        .flex()
        .flex_col()
        .gap_1()
        .text_size(px(14.))
        .text_color(rgb(0x3d474f))
        .child(failed.reason())
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(failed.outcome()),
        )
        .into_any_element();
    let lines = div()
        .id("import-failed-lines")
        .flex()
        .flex_col()
        .gap_1p5()
        .child(caption(tr("Start of the file")))
        .child(
            div()
                .flex()
                .flex_col()
                .px_4()
                .py_3()
                .rounded(px(12.))
                .bg(rgb(0x1f2a30))
                .text_color(rgb(0xe9efed))
                .text_size(px(12.))
                .children(failed.first_lines.iter().enumerate().map(|(i, line)| {
                    div()
                        .flex()
                        .gap_3()
                        .child(
                            div()
                                .w(px(18.))
                                .flex_none()
                                .text_color(rgb(0x8d9a97))
                                .child((i + 1).to_string()),
                        )
                        .child(div().flex_1().min_w_0().child(line.clone()))
                })),
        );
    let hints = failed.hints();
    let body = div()
        .flex()
        .flex_col()
        .gap_4()
        .child(heading("⚠", 0xfbe9e4, 0xa3302a, failed.title(), text))
        .when(!failed.first_lines.is_empty(), |d| d.child(lines))
        .when(!hints.is_empty(), |d| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(caption(tr("What may have happened")))
                    .children(hints.into_iter().map(|hint| {
                        div()
                            .text_size(px(14.))
                            .text_color(rgb(0x3d474f))
                            .child(format!("· {hint}"))
                    })),
            )
        })
        .child(
            div()
                .flex()
                .gap_2p5()
                .items_center()
                .pt_1()
                .child(
                    button("import-failed-copy", tr("Copy the details"), false, false)
                        .on_click(copy),
                )
                .child(div().flex_1())
                .child(button("import-failed-close", tr("Close"), false, false).on_click(close))
                .child(
                    button(
                        "import-failed-choose",
                        tr("Choose another file…"),
                        true,
                        false,
                    )
                    .on_click(choose),
                ),
        );
    frame(
        "import-failed",
        failed.title(),
        Role::AlertDialog,
        620.,
        body,
    )
}

/// A small upper-case caption.
fn caption(text: String) -> impl IntoElement {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::MUTED))
        .child(text.to_uppercase())
}
