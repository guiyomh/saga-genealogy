//! The Reports section: the reports Saga makes, and the options of the report on screen (gramps/gui/plug/report/_reportdialog.py, `ReportDialog`, with the widgets of gramps/gui/plug/_guioptions.py).
//!
//! The rail's Reports entry lists the reports by category, as Gramps' Reports menu does (`crate::reports::model::grouped`); a report opens its screen beside the list: its name, its description, then a card per category of its menu, an option per line, as `ReportDialog` makes a tab per category with a line per option (`add_frame_option`). Each option type has its widget, as `make_gui_option` picks a class per type:
//! - `BooleanOption`: a tick box carrying the option's label (`GuiBooleanOption`, which has no label of its own);
//! - `EnumeratedListOption`, `FilterOption` and `StyleOption`: a row of choices when there are four or fewer, else a drop-down (`GuiEnumeratedListOption`'s combo box);
//! - `NumberOption`, `StringOption`, `ColorOption`: a field (`GuiNumberOption`'s spin button keeps the value between its bounds: a number outside them, or not a number, is not taken); the colour shows its swatch;
//! - `TextOption`: a text area, a line per item;
//! - `PersonOption`, `FamilyOption`, `MediaOption`: "Name (ID)" and Change, which opens a search among the tree's objects (`GuiPersonOption`'s "Select a different person");
//! - `PersonListOption`, `PlaceListOption`: the chosen ones, each with Remove, and Add;
//! - `SurnameColorOption`: the surnames and their colours, each with a colour field and Remove, and Add, which offers the tree's surnames, a new one white (`#ffffff`) as in Gramps;
//! - `BooleanListOption`: a tick box per item.
//!
//! The books are in the same section: see [`books`].
//!
//! An option the menu makes unavailable (`avail-changed`) is shown dimmed and cannot be changed. The help of an option is shown under it (Gramps shows it as a tooltip). Each change is given to the menu, then saved to `report_options.xml` (`crate::reports::model::ReportForm`). Deviations (`port/notes.md`, M8, report interface): Add in a list of people does not ask whether to add the person's spouses (`GuiPersonListOption.__add_person_clicked`); the document options (format, paper, style sheet, file) come with the export.

mod books;
mod export;
mod fields;
mod options;
mod overview;
mod pages;
mod picker;
mod values;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, Role, SharedString, WeakEntity, Window, div, px,
    rgb,
};
use gpui_component::input::{InputState, TextareaState};
use saga_calc::pyvalue::PyValue;
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_reports::menu::OptionKind;
use saga_reports::report::options::report_options_file;

use crate::failure::Failure;
use crate::i18n::tr;
use crate::records::editor::picker::Picker;
use crate::reports::components::form::{card, muted};
use crate::reports::model as reports;
use crate::reports::model::{Active, ReportForm};
use crate::reports::printing::Printer;
use crate::reports::view::picker::Picking;
use crate::reports::view::values::object_label_of_id;
use crate::shell::Workspace;
use crate::ui::form::{button, chip};
use crate::ui::{assets, fonts, theme};

/// The height of the mosaic's preview in the export card, kept while it is made.
const PREVIEW_HEIGHT: f32 = 420.0;

/// The Reports section.
pub struct ReportsView {
    workspace: WeakEntity<Workspace>,
    /// The report on screen, by id; `None` for the overview.
    pub screen: Option<&'static str>,
    pub form: Option<ReportForm>,
    /// The fields of the string, number and colour options, by option name.
    fields: HashMap<String, Entity<InputState>>,
    /// The fields of the colours of a `SurnameColorOption`, by option name and surname.
    surname_fields: HashMap<(String, String), Entity<InputState>>,
    /// The text areas of the text options.
    texts: HashMap<String, Entity<TextareaState>>,
    /// The option whose drop-down is open.
    open_menu: Option<String>,
    picking: Option<(Picking, Picker)>,
    /// The categories shown folded.
    folded: HashSet<String>,
    /// Why the options could not be saved.
    pub save_error: Option<String>,
    /// The file of the last export, or the error that stopped it.
    pub exported: Option<Result<String, Failure>>,
    /// The format, paper and mosaic of the export.
    pub choice: Option<reports::ExportChoice>,
    /// The mosaics suggested for the chart and the preview of the chosen one, or why they could not be made.
    pub layout: Option<Result<reports::Layout, Failure>>,
    /// The preview, as an image.
    preview: Option<std::sync::Arc<gpui::Image>>,
    /// The number of the latest layout asked for: an older one that comes back late is dropped.
    layout_asked: u64,
    /// A layout is being made.
    pub laying_out: bool,
    /// An export is being written.
    pub exporting: bool,
    /// The last export was for printing: a PDF in the temporary folder.
    pub printed: bool,
    /// The system's print dialog is open.
    pub printing: bool,
    /// What opens the print dialog; the tests put their own.
    pub printer: Printer,
    /// The file of the saved options (`report_options.xml`).
    pub options_file: String,
    /// The books, and the one on screen.
    pub books: books::BooksState,
    /// The tree the screen belongs to: another tree closes it.
    for_tree: Option<PathBuf>,
}

impl ReportsView {
    pub fn new(workspace: WeakEntity<Workspace>) -> Self {
        ReportsView {
            workspace,
            screen: None,
            form: None,
            fields: HashMap::new(),
            surname_fields: HashMap::new(),
            texts: HashMap::new(),
            open_menu: None,
            picking: None,
            folded: HashSet::new(),
            save_error: None,
            exported: None,
            choice: None,
            layout: None,
            preview: None,
            layout_asked: 0,
            laying_out: false,
            exporting: false,
            printed: false,
            printing: false,
            printer: crate::reports::printing::system,
            options_file: report_options_file(),
            books: books::BooksState::default(),
            for_tree: None,
        }
    }

    /// The open tree's database and what is active, read from the workspace.
    fn with_tree<R>(&self, cx: &App, f: impl FnOnce(&DbGeneric, &Active) -> R) -> Option<R> {
        let workspace = self.workspace.upgrade()?;
        let workspace = workspace.read(cx);
        let tree = workspace.tree()?;
        let active = Active {
            person: workspace.selected().map(str::to_owned),
            family: workspace.family().map(|f| f.handle.clone()),
        };
        Some(f(&tree.db, &active))
    }

    fn close_form(&mut self) {
        self.form = None;
        self.fields.clear();
        self.surname_fields.clear();
        self.texts.clear();
        self.open_menu = None;
        self.picking = None;
        self.save_error = None;
        self.choice = None;
        self.layout = None;
        self.preview = None;
        self.laying_out = false;
    }

    /// Open a report's screen: its options, with their last values and the active person.
    pub fn open(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pdata) = reports::report(id) else {
            return;
        };
        self.close_form();
        self.close_book();
        self.exported = None;
        let file = self.options_file.clone();
        self.form = self
            .with_tree(cx, |db, active| ReportForm::open(db, pdata, active, &file))
            .flatten();
        self.screen = Some(pdata.id);
        self.choice = self.form.as_ref().map(reports::ExportChoice::of);
        self.make_fields(window, cx);
        self.refresh_layout(cx);
        cx.notify();
    }

    /// The path of the tree on screen.
    fn tree_path(&self, cx: &App) -> Option<PathBuf> {
        let workspace = self.workspace.upgrade()?;
        let workspace = workspace.read(cx);
        Some(workspace.tree()?.path.clone())
    }

    /// Whether the report can be written: not while an export runs, nor, for a chart, before its mosaic is chosen (the first suggestion, once the suggestions come): without one, a chart is laid out as Gramps lays it, which for a large tree is a hundred pages.
    pub fn ready(&self) -> bool {
        let (Some(form), Some(choice)) = (&self.form, &self.choice) else {
            return false;
        };
        !self.exporting && (!reports::takes_mosaic(form.pdata) || choice.mosaic.is_some())
    }

    /// Set an option of the report on screen, as its widget does.
    pub fn set_option(&mut self, name: &str, value: PyValue, cx: &mut Context<Self>) {
        if self.form.as_ref().is_some_and(|f| f.option(name).is_some()) {
            self.apply(name, value, cx);
        }
    }

    /// Choose the export's format, paper, orientation or mosaic; the preview follows.
    pub fn choose(
        &mut self,
        change: impl FnOnce(&mut reports::ExportChoice),
        cx: &mut Context<Self>,
    ) {
        let Some(choice) = self.choice.as_mut() else {
            return;
        };
        let before = choice.clone();
        change(choice);
        if *choice != before {
            if choice.paper != before.paper {
                crate::preferences::settings::set_paper_chosen(true);
            }
            self.keep_book_paper(cx);
            self.refresh_layout(cx);
            cx.notify();
        }
    }

    /// Make the suggestions and the preview again, away from the window, from the options on screen: after a pause, so that a run of changes makes one layout.
    pub fn refresh_layout(&mut self, cx: &mut Context<Self>) {
        let tree_path = self.tree_path(cx);
        let (Some(form), Some(choice), Some(tree_path)) =
            (self.form.as_mut(), self.choice.clone(), tree_path)
        else {
            return;
        };
        if !reports::takes_mosaic(form.pdata) {
            return;
        }
        self.layout_asked += 1;
        let asked = self.layout_asked;
        self.laying_out = true;
        let pdata = form.pdata;
        let values = form.values();
        let options_file = self.options_file.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(300))
                .await;
            if this
                .update(cx, |this, _| this.layout_asked != asked)
                .unwrap_or(true)
            {
                return;
            }
            let result = cx
                .background_spawn(async move {
                    let (db, mut form) =
                        reports::reopen(&tree_path, pdata, &values, &options_file)?;
                    form.layout(&db, &choice)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.layout_asked == asked {
                    this.laid_out(result, cx);
                }
            });
        })
        .detach();
    }

    /// A layout made: with no mosaic chosen yet, the one sheet suggested, whose preview is made next.
    fn laid_out(&mut self, result: Result<reports::Layout, Failure>, cx: &mut Context<Self>) {
        self.laying_out = false;
        self.preview = result
            .as_ref()
            .ok()
            .and_then(|l| l.preview.as_ref())
            .map(|svg| {
                std::sync::Arc::new(gpui::Image::from_bytes(
                    gpui::ImageFormat::Svg,
                    svg.clone().into_bytes(),
                ))
            });
        let first = result
            .as_ref()
            .ok()
            .and_then(|l| l.suggestions.first().copied());
        self.layout = Some(result);
        if let (Some(choice), Some(first)) = (self.choice.as_ref(), first) {
            if choice.mosaic.is_none() {
                self.choose(|c| c.mosaic = Some(reports::mosaic_choice(&first)), cx);
            }
        }
        cx.notify();
    }

    // ---- Rendering ------------------------------------------------------

    fn render_form(&self, labels: &HashMap<String, String>, cx: &mut Context<Self>) -> AnyElement {
        let Some(form) = &self.form else {
            return muted(tr("This report cannot be made on this tree.")).into_any_element();
        };
        let of_book = self.books.item.is_some();
        // In Saga's list the report bears the name of its entry, and the entry's other reports are a choice under it; in a book, and for a report the list does not have, Gramps' name.
        let listed = reports::entry_of(form.pdata.id).filter(|_| !of_book);
        let place = match (self.books.name(), &listed) {
            (Some(book), _) => format!("{} › {book}", tr("Books")),
            (None, Some((shelf, _))) => tr(shelf.label),
            (None, None) => reports::grouped()
                .into_iter()
                .find(|g| g.category == form.pdata.category)
                .map(|g| g.label)
                .unwrap_or_default(),
        };
        let title = match &listed {
            Some((_, entry)) => tr(entry.name),
            None => reports::wording(&form.pdata.name()),
        };
        let variants = listed
            .as_ref()
            .filter(|(_, entry)| entry.variants.len() > 1)
            .map(|(_, entry)| {
                let mut line = div()
                    .id("report-variants")
                    .debug_selector(|| "report-variants".to_owned())
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .pt_1();
                for (choice, id) in entry.variants.clone() {
                    let selector = format!("report-variant-{id}");
                    line = line.child(
                        chip(selector.clone(), tr(choice), form.pdata.id == id)
                            .debug_selector(move || selector.clone())
                            .on_click(
                                cx.listener(move |this, _, window, cx| this.open(id, window, cx)),
                            ),
                    );
                }
                line
            });
        let mut body =
            div().flex().flex_col().gap_4().max_w(px(820.)).child(
                div()
                    .id("reports-heading")
                    .debug_selector(|| "reports-heading".to_owned())
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(240.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(muted(format!("{} › {place}", tr("Reports"))))
                            .child(
                                div()
                                    .font_family(fonts::TITLE)
                                    .text_size(px(26.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(muted(reports::wording(&form.pdata.description())))
                            .children(variants),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .gap_2()
                            .child(button("reports-reset", tr("Reset"), false).on_click(
                                cx.listener(|this, _, window, cx| this.reset(window, cx)),
                            ))
                            .when(of_book, |d| d.child(self.back_to_book(cx)))
                            .when(!of_book, |d| {
                                d.child(
                                    button("reports-print", tr("Print…"), false)
                                        .when(!self.ready(), |d| d.opacity(0.45).cursor_default())
                                        .on_click(cx.listener(|this, _, _, cx| this.print(cx))),
                                )
                                .child(
                                    button("reports-export", tr("Export…"), true)
                                        .when(!self.ready(), |d| d.opacity(0.45).cursor_default())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.ask_export(window, cx)
                                        })),
                                )
                            }),
                    ),
            );
        if !of_book {
            body = body.children(self.render_exported());
        }
        for message in form.messages.iter().chain(self.save_error.iter()) {
            body = body.child(
                div()
                    .p_3()
                    .rounded(px(12.))
                    .text_size(px(13.))
                    .bg(rgb(0xfbefdf))
                    .child(message.clone()),
            );
        }
        if !of_book {
            body = body.child(self.render_export(cx));
        }
        for (category, names) in form.categories() {
            let folded = self.folded.contains(&category);
            let key = category.clone();
            let mut card = card(format!("category-{category}")).child(
                div()
                    .id(SharedString::from(format!("category-head-{category}")))
                    .role(Role::Button)
                    .aria_label(reports::wording(&category))
                    .flex()
                    .items_center()
                    .gap_2()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.folded.remove(&key) {
                            this.folded.insert(key.clone());
                        }
                        cx.notify();
                    }))
                    .child(
                        gpui::svg()
                            .path(assets::icon(if folded { "expand" } else { "chevron-down" }))
                            .size(px(14.))
                            .text_color(rgb(theme::MUTED)),
                    )
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(reports::wording(&category)),
                    ),
            );
            if !folded {
                for name in names {
                    if let Some(option) = form.option(&name) {
                        card = card.child(self.render_option(&name, option, labels, cx));
                    }
                }
            }
            body = body.child(card);
        }
        body.into_any_element()
    }

    /// The labels of the options that name objects: "Name (ID)" and the like, by option name (and by option name and ID for the lists).
    fn labels(&self, cx: &App) -> HashMap<String, String> {
        let Some(form) = &self.form else {
            return HashMap::new();
        };
        self.with_tree(cx, |db, _| {
            let mut labels = HashMap::new();
            for (_, names) in form.categories() {
                for name in names {
                    let Some(option) = form.option(&name) else {
                        continue;
                    };
                    let value = option.get_value().py_str();
                    let label = match option.kind {
                        OptionKind::Person => reports::person_label(db, &value),
                        OptionKind::Family => reports::family_label(db, &value),
                        OptionKind::Media => object_label_of_id(db, ObjKey::Media, &value),
                        OptionKind::Note => object_label_of_id(db, ObjKey::Note, &value),
                        OptionKind::PersonList | OptionKind::PlaceList => {
                            for gid in reports::id_list(option.get_value()) {
                                let label = if matches!(option.kind, OptionKind::PersonList) {
                                    reports::person_label(db, &gid)
                                } else {
                                    object_label_of_id(db, ObjKey::Place, &gid)
                                };
                                if let Some(label) = label {
                                    labels.insert(format!("{name}\u{0}{gid}"), label);
                                }
                            }
                            None
                        }
                        _ => None,
                    };
                    if let Some(label) = label {
                        labels.insert(name, label);
                    }
                }
            }
            labels
        })
        .unwrap_or_default()
    }
}

impl Render for ReportsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tree = self
            .workspace
            .upgrade()
            .and_then(|w| w.read(cx).tree().map(|t| t.path.clone()));
        if tree != self.for_tree {
            if self.for_tree.is_some() {
                self.close_form();
                self.close_book();
                self.screen = None;
            }
            self.for_tree = tree;
            self.books.stale = true;
        }
        if self.books.stale {
            self.read_books(cx);
        }
        let main = if self.books.name().is_some() && self.books.item.is_none() {
            self.render_book(cx)
        } else if self.screen.is_some() || self.books.item.is_some() {
            let labels = self.labels(cx);
            self.render_form(&labels, cx)
        } else {
            self.render_overview(cx)
        };
        div()
            .id("reports")
            .role(Role::Main)
            .aria_label(tr("Reports"))
            .flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .child(self.render_list(cx))
            .child(
                div()
                    // An id for each screen, which so opens at its top and not where another was scrolled to.
                    .id(SharedString::from(format!(
                        "reports-main-{}-{}-{}",
                        self.screen.unwrap_or_default(),
                        self.books
                            .name_field
                            .as_ref()
                            .map_or(0, |f| f.entity_id().as_u64()),
                        self.books.item.map_or(0, |i| i + 1)
                    )))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .px_8()
                    .py_6()
                    .overflow_y_scroll()
                    .child(main),
            )
    }
}

// ---- Helpers ------------------------------------------------------------
