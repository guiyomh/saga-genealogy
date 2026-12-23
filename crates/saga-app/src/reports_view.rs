//! The Reports section: the reports Saga makes, and the options of the report on screen (gramps/gui/plug/report/_reportdialog.py, `ReportDialog`, with the widgets of gramps/gui/plug/_guioptions.py).
//!
//! The rail's Reports entry lists the reports by category, as Gramps' Reports menu does (`crate::reports::grouped`); a report opens its screen beside the list: its name, its description, then a card per category of its menu, an option per line, as `ReportDialog` makes a tab per category with a line per option (`add_frame_option`). Each option type has its widget, as `make_gui_option` picks a class per type:
//! - `BooleanOption`: a tick box carrying the option's label (`GuiBooleanOption`, which has no label of its own);
//! - `EnumeratedListOption`, `FilterOption` and `StyleOption`: a row of choices when there are four or fewer, else a drop-down (`GuiEnumeratedListOption`'s combo box);
//! - `NumberOption`, `StringOption`, `ColorOption`: a field (`GuiNumberOption`'s spin button keeps the value between its bounds: a number outside them, or not a number, is not taken); the colour shows its swatch;
//! - `TextOption`: a text area, a line per item;
//! - `PersonOption`, `FamilyOption`, `MediaOption`: "Name (ID)" and Change, which opens a search among the tree's objects (`GuiPersonOption`'s "Select a different person");
//! - `PersonListOption`, `PlaceListOption`: the chosen ones, each with Remove, and Add;
//! - `SurnameColorOption`: the surnames and their colours, each with a colour field and Remove, and Add, which offers the tree's surnames, a new one white (`#ffffff`) as in Gramps;
//! - `BooleanListOption`: a tick box per item.
//!
//! An option the menu makes unavailable (`avail-changed`) is shown dimmed and cannot be changed. The help of an option is shown under it (Gramps shows it as a tooltip). Each change is given to the menu, then saved to `report_options.xml` (`crate::reports::ReportForm`). Deviations (`port/notes.md`, M8, report interface): Add in a list of people does not ask whether to add the person's spouses (`GuiPersonListOption.__add_person_clicked`); the document options (format, paper, style sheet, file) come with the export.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, Role, SharedString, WeakEntity, Window, anchored,
    deferred, div, prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use saga_calc::pyvalue::PyValue;
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::surnamebase::SurnameBase;
use saga_reports::menu::{MenuOption, OptionKind};
use saga_reports::report::options::report_options_file;

use crate::editor::{Picker, button, chip, link, object_choices};
use crate::i18n::tr;
use crate::reports::{self, Active, ReportForm};
use crate::shell::Workspace;
use crate::{fonts, theme};

/// What a search of the report screen adds to.
#[derive(Debug, Clone, PartialEq)]
enum Picking {
    /// A person, family or media option: the object replaces the value.
    One(String),
    /// A list of people or places: the object is added.
    Add(String),
    /// The surnames of a `SurnameColorOption`.
    Surname(String),
}

impl Picking {
    fn option(&self) -> &str {
        match self {
            Picking::One(name) | Picking::Add(name) | Picking::Surname(name) => name,
        }
    }
}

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
    pub exported: Option<Result<String, String>>,
    /// The file of the saved options (`report_options.xml`).
    pub options_file: String,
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
            options_file: report_options_file(),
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

    /// Back to the list of reports.
    pub fn overview(&mut self, cx: &mut Context<Self>) {
        self.close_form();
        self.screen = None;
        cx.notify();
    }

    fn close_form(&mut self) {
        self.form = None;
        self.fields.clear();
        self.surname_fields.clear();
        self.texts.clear();
        self.open_menu = None;
        self.picking = None;
        self.save_error = None;
    }

    /// Open a report's screen: its options, with their last values and the active person.
    pub fn open(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pdata) = reports::report(id) else {
            return;
        };
        self.close_form();
        self.exported = None;
        let file = self.options_file.clone();
        self.form = self
            .with_tree(cx, |db, active| ReportForm::open(db, pdata, active, &file))
            .flatten();
        self.screen = Some(pdata.id);
        self.make_fields(window, cx);
        cx.notify();
    }

    /// "Export as PDF…": the file asked for, then the report written to it (`ReportDialog.on_ok_clicked`) and opened in the system's viewer.
    pub fn ask_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.form else {
            return;
        };
        let name = reports::wording(&form.pdata.name()).replace('/', "-");
        let directory = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let path = cx.prompt_for_new_path(&directory, Some(&format!("{name}.pdf")));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = path.await {
                let _ = this.update(cx, |this, cx| {
                    if this.export(&path.to_string_lossy(), cx) {
                        cx.open_with_system(&path);
                    }
                });
            }
        })
        .detach();
    }

    /// The report written to `filename`; whether it was.
    pub fn export(&mut self, filename: &str, cx: &mut Context<Self>) -> bool {
        let Some(mut form) = self.form.take() else {
            return false;
        };
        let result = self
            .with_tree(cx, |db, _| form.export(db, filename))
            .unwrap_or_else(|| Err(tr("No tree is open.")));
        self.form = Some(form);
        let done = result.is_ok();
        self.exported = Some(result.map(|()| filename.to_owned()));
        cx.notify();
        done
    }

    /// "Reset": the defaults again, then saved.
    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut form) = self.form.take() else {
            return;
        };
        self.with_tree(cx, |db, active| form.reset(db, active));
        self.form = Some(form);
        self.fields.clear();
        self.surname_fields.clear();
        self.texts.clear();
        self.make_fields(window, cx);
        self.save(cx);
        cx.notify();
    }

    /// The fields of the options typed in.
    fn make_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.form else {
            return;
        };
        let mut fields = Vec::new();
        let mut texts = Vec::new();
        let mut surnames = Vec::new();
        for (_, names) in form.categories() {
            for name in names {
                let Some(option) = form.option(&name) else {
                    continue;
                };
                match option.kind {
                    OptionKind::String | OptionKind::Number { .. } | OptionKind::Color => {
                        fields.push((name, number_text(option.get_value())));
                    }
                    OptionKind::Text => texts.push((name, reports::text_lines(option.get_value()))),
                    OptionKind::SurnameColor => {
                        for (surname, color) in reports::surname_colors(option.get_value()) {
                            surnames.push((name.clone(), surname, color));
                        }
                    }
                    _ => {}
                }
            }
        }
        for (name, text) in fields {
            let state = cx.new(|cx| InputState::new(window, cx).default_value(text));
            let key = name.clone();
            cx.subscribe(&state, move |this, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    this.field_changed(&key, cx);
                }
            })
            .detach();
            self.fields.insert(name, state);
        }
        for (name, text) in texts {
            let state = cx.new(|cx| TextareaState::new(window, cx).rows(4).default_value(text));
            let key = name.clone();
            cx.subscribe(&state, move |this, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    let text = state.read(cx).value().to_string();
                    this.apply(&key, reports::text_value(&text), cx);
                }
            })
            .detach();
            self.texts.insert(name, state);
        }
        for (name, surname, color) in surnames {
            self.add_surname_field(&name, &surname, &color, window, cx);
        }
    }

    fn add_surname_field(
        &mut self,
        name: &str,
        surname: &str,
        color: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = cx.new(|cx| InputState::new(window, cx).default_value(color.to_owned()));
        let key = (name.to_owned(), surname.to_owned());
        let event_key = key.clone();
        cx.subscribe(&state, move |this, state, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                let text = state.read(cx).value().to_string();
                if crate::preferences::parse_hex(&text).is_some() {
                    this.set_surname_color(&event_key.0, &event_key.1, &text, cx);
                }
            }
        })
        .detach();
        self.surname_fields.insert(key, state);
    }

    /// A field changed: its value, if the option takes it.
    fn field_changed(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(state) = self.fields.get(name) else {
            return;
        };
        let text = state.read(cx).value().to_string();
        let Some(option) = self.form.as_ref().and_then(|f| f.option(name)) else {
            return;
        };
        let value = match &option.kind {
            OptionKind::String => Some(PyValue::Str(text)),
            OptionKind::Color => {
                crate::preferences::parse_hex(&text).map(|v| PyValue::Str(format!("#{v:06x}")))
            }
            OptionKind::Number { min, max, .. } => {
                parse_number(&text, option.get_value(), min, max)
            }
            _ => None,
        };
        if let Some(value) = value {
            self.apply(name, value, cx);
        }
    }

    /// Give an option a value, then save.
    pub fn apply(&mut self, name: &str, value: PyValue, cx: &mut Context<Self>) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        if form
            .option(name)
            .is_some_and(|o| o.get_value().py_eq(&value))
        {
            return;
        }
        form.set_value(name, value);
        self.save(cx);
        cx.notify();
    }

    fn save(&mut self, _cx: &mut Context<Self>) {
        if let Some(form) = self.form.as_mut() {
            self.save_error = form
                .save()
                .err()
                .map(|e| format!("{}: {e}", self.options_file));
        }
    }

    fn set_surname_color(
        &mut self,
        name: &str,
        surname: &str,
        color: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(option) = self.form.as_ref().and_then(|f| f.option(name)) else {
            return;
        };
        let mut pairs = reports::surname_colors(option.get_value());
        for pair in pairs.iter_mut().filter(|(s, _)| s == surname) {
            pair.1 = color.to_owned();
        }
        self.apply(name, reports::surname_colors_value(&pairs), cx);
    }

    /// Open the search of an option.
    fn start_picking(&mut self, picking: Picking, window: &mut Window, cx: &mut Context<Self>) {
        let choices = self
            .with_tree(cx, |db, _| {
                let Some(option) = self.form.as_ref().and_then(|f| f.option(picking.option()))
                else {
                    return Vec::new();
                };
                match (&picking, &option.kind) {
                    (Picking::Surname(_), _) => surname_choices(db),
                    (_, OptionKind::Family) => reports::family_choices(db),
                    (_, OptionKind::Media) => id_choices(db, ObjKey::Media),
                    (_, OptionKind::PlaceList) => id_choices(db, ObjKey::Place),
                    _ => reports::person_choices(db),
                }
            })
            .unwrap_or_default();
        self.picking = Some((picking, Picker::new(choices, tr("Search"), window, cx)));
        cx.notify();
    }

    /// The search found an object: it is the option's value, or is added to it.
    fn picked(&mut self, gid: Handle, window: &mut Window, cx: &mut Context<Self>) {
        let Some((picking, _)) = self.picking.take() else {
            return;
        };
        let name = picking.option().to_owned();
        let Some(option) = self.form.as_ref().and_then(|f| f.option(&name)) else {
            return;
        };
        match picking {
            Picking::One(_) => self.apply(&name, PyValue::Str(gid), cx),
            Picking::Add(_) => {
                let mut ids = reports::id_list(option.get_value());
                if !ids.contains(&gid) {
                    ids.push(gid);
                }
                self.apply(&name, PyValue::Str(ids.join(" ")), cx);
            }
            Picking::Surname(_) => {
                let mut pairs = reports::surname_colors(option.get_value());
                if !pairs.iter().any(|(s, _)| *s == gid) {
                    pairs.push((gid.clone(), "#ffffff".to_owned()));
                    self.add_surname_field(&name, &gid, "#ffffff", window, cx);
                }
                self.apply(&name, reports::surname_colors_value(&pairs), cx);
            }
        }
        cx.notify();
    }

    fn remove_from_list(&mut self, name: &str, gid: &str, cx: &mut Context<Self>) {
        let Some(option) = self.form.as_ref().and_then(|f| f.option(name)) else {
            return;
        };
        let value = match option.kind {
            OptionKind::SurnameColor => {
                let pairs: Vec<(String, String)> = reports::surname_colors(option.get_value())
                    .into_iter()
                    .filter(|(s, _)| s != gid)
                    .collect();
                self.surname_fields
                    .remove(&(name.to_owned(), gid.to_owned()));
                reports::surname_colors_value(&pairs)
            }
            _ => {
                let ids: Vec<String> = reports::id_list(option.get_value())
                    .into_iter()
                    .filter(|id| id != gid)
                    .collect();
                PyValue::Str(ids.join(" "))
            }
        };
        self.apply(name, value, cx);
    }

    // ---- Rendering ------------------------------------------------------

    fn render_list(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let mut list = div()
            .id("reports-list")
            .role(Role::Navigation)
            .aria_label(tr("Reports"))
            .w(px(270.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_5()
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(0xfbfbf9))
            .overflow_y_scroll()
            .child(
                div()
                    .id("reports-title")
                    .px_2()
                    .pb_3()
                    .font_family(fonts::TITLE)
                    .text_size(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| this.overview(cx)))
                    .child(tr("Reports")),
            );
        for group in reports::grouped() {
            list = list.child(
                div()
                    .px_2()
                    .pt_3()
                    .pb_1()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::MUTED))
                    .child(
                        gpui::svg()
                            .path(crate::assets::icon(reports::group_icon(group.category)))
                            .size(px(14.))
                            .flex_none()
                            .text_color(rgb(theme::MUTED)),
                    )
                    .child(group.label.to_uppercase()),
            );
            for pdata in group.reports {
                let id = pdata.id;
                let active = self.screen == Some(id);
                list = list.child(
                    div()
                        .id(SharedString::from(format!("report-{id}")))
                        .debug_selector(move || format!("report-{id}"))
                        .role(Role::Button)
                        .aria_label(pdata.name())
                        .ml(px(22.))
                        .px_2()
                        .py_1()
                        .rounded(px(8.))
                        .text_size(px(14.))
                        .cursor_pointer()
                        .when(active, |d| {
                            d.bg(rgb(theme::ACCENT_TINT))
                                .text_color(rgb(theme::ACCENT))
                                .font_weight(FontWeight::SEMIBOLD)
                        })
                        .when(!active, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                        .on_click(cx.listener(move |this, _, window, cx| this.open(id, window, cx)))
                        .child(pdata.name()),
                );
            }
        }
        list
    }

    fn render_overview(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut body = div().flex().flex_col().gap_4().max_w(px(820.));
        for group in reports::grouped() {
            let mut card = card(format!("overview-{}", group.category))
                .gap_2()
                .child(crate::editor::label(group.label.clone()));
            for pdata in group.reports {
                let id = pdata.id;
                card = card.child(
                    div()
                        .id(SharedString::from(format!("overview-{id}")))
                        .role(Role::Button)
                        .aria_label(pdata.name())
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .p_2()
                        .rounded(px(8.))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |this, _, window, cx| this.open(id, window, cx)))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(pdata.name()),
                        )
                        .child(muted(reports::wording(&pdata.description()))),
                );
            }
            body = body.child(card);
        }
        body.into_any_element()
    }

    fn render_form(&self, labels: &HashMap<String, String>, cx: &mut Context<Self>) -> AnyElement {
        let Some(form) = &self.form else {
            return muted(tr("This report cannot be made on this tree.")).into_any_element();
        };
        let category = reports::grouped()
            .into_iter()
            .find(|g| g.category == form.pdata.category)
            .map(|g| g.label)
            .unwrap_or_default();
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
                            .child(muted(format!("{} › {category}", tr("Reports"))))
                            .child(
                                div()
                                    .font_family(fonts::TITLE)
                                    .text_size(px(26.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(reports::wording(&form.pdata.name())),
                            )
                            .child(muted(reports::wording(&form.pdata.description()))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .gap_2()
                            .child(button("reports-reset", tr("Reset"), false).on_click(
                                cx.listener(|this, _, window, cx| this.reset(window, cx)),
                            ))
                            .child(
                                button("reports-export", tr("Export as PDF…"), true).on_click(
                                    cx.listener(|this, _, window, cx| this.ask_export(window, cx)),
                                ),
                            ),
                    ),
            );
        match &self.exported {
            Some(Ok(file)) => {
                body = body.child(
                    div()
                        .id("reports-exported")
                        .p_3()
                        .rounded(px(12.))
                        .text_size(px(13.))
                        .bg(rgb(0xe3f1ea))
                        .child(tr("Saved to %s").replace("%s", file)),
                );
            }
            Some(Err(message)) => {
                body = body.child(
                    div()
                        .id("reports-export-error")
                        .p_3()
                        .rounded(px(12.))
                        .text_size(px(13.))
                        .bg(rgb(0xfbe3df))
                        .child(message.clone()),
                );
            }
            None => {}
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
                            .path(crate::assets::icon(if folded {
                                "expand"
                            } else {
                                "chevron-down"
                            }))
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

    fn render_option(
        &self,
        name: &str,
        option: &MenuOption,
        labels: &HashMap<String, String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let available = option.get_available();
        let widget =
            match &option.kind {
                OptionKind::Boolean => {
                    let on = option.get_value().truth();
                    let key = name.to_owned();
                    return row(
                        None,
                        check(
                            format!("option-{name}"),
                            reports::wording(option.get_label()),
                            on,
                        )
                        .when(available, |d| {
                            d.on_click(cx.listener(move |this, _, _, cx| {
                                this.apply(&key, PyValue::Bool(!on), cx)
                            }))
                        })
                        .into_any_element(),
                        &reports::wording(option.get_help()),
                        available,
                    );
                }
                OptionKind::EnumeratedList(_)
                | OptionKind::Filter { .. }
                | OptionKind::Style { .. } => self.render_choices(name, option, available, cx),
                OptionKind::String | OptionKind::Number { .. } => self.render_field(name),
                OptionKind::Color => div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .size(px(22.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(rgb(theme::LINE))
                            .bg(rgb(crate::preferences::parse_hex(
                                &option.get_value().py_str(),
                            )
                            .unwrap_or(0xffffff))),
                    )
                    .child(self.render_field(name))
                    .into_any_element(),
                OptionKind::Text => div()
                    .w_full()
                    .children(self.texts.get(name).map(Textarea::new))
                    .into_any_element(),
                OptionKind::Person | OptionKind::Family | OptionKind::Media | OptionKind::Note => {
                    let text = labels
                        .get(name)
                        .cloned()
                        .unwrap_or_else(|| option.get_value().py_str());
                    let key = name.to_owned();
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(div().text_size(px(14.)).child(text))
                                .when(available, |d| {
                                    d.child(
                                        link(format!("option-{name}-change"), tr("Change"))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.start_picking(
                                                    Picking::One(key.clone()),
                                                    window,
                                                    cx,
                                                )
                                            })),
                                    )
                                }),
                        )
                        .children(self.render_picker(name, cx))
                        .into_any_element()
                }
                OptionKind::PersonList | OptionKind::PlaceList | OptionKind::SurnameColor => {
                    self.render_list_option(name, option, labels, available, cx)
                }
                OptionKind::BooleanList { descriptions } => {
                    let ticks = reports::boolean_list(option.get_value(), descriptions.len());
                    let mut line = div().flex().flex_col().gap_1();
                    for (i, description) in descriptions.iter().enumerate() {
                        let key = name.to_owned();
                        let ticks = ticks.clone();
                        line = line.child(
                            check(format!("option-{name}-{i}"), description.clone(), ticks[i])
                                .when(available, |d| {
                                    d.on_click(cx.listener(move |this, _, _, cx| {
                                        let mut ticks = ticks.clone();
                                        ticks[i] = !ticks[i];
                                        this.apply(&key, reports::boolean_list_value(&ticks), cx)
                                    }))
                                }),
                        );
                    }
                    line.into_any_element()
                }
                OptionKind::Destination { .. } => self.render_field(name),
            };
        row(
            Some(reports::wording(option.get_label())),
            widget,
            &reports::wording(option.get_help()),
            available,
        )
    }

    fn render_field(&self, name: &str) -> AnyElement {
        div()
            .w(px(260.))
            .children(self.fields.get(name).map(Input::new))
            .into_any_element()
    }

    /// A row of choices, or a drop-down when there are more than four.
    fn render_choices(
        &self,
        name: &str,
        option: &MenuOption,
        available: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let items: Vec<(PyValue, String)> = option.get_items(false).to_vec();
        let value = option.get_value();
        if items.len() <= 4 {
            let mut line = div().flex().flex_wrap().gap_2();
            for (i, (item, text)) in items.into_iter().enumerate() {
                let on = item.py_eq(value);
                let key = name.to_owned();
                line = line.child(chip(format!("option-{name}-{i}"), text, on).when(
                    available,
                    |d| {
                        d.on_click(
                            cx.listener(move |this, _, _, cx| this.apply(&key, item.clone(), cx)),
                        )
                    },
                ));
            }
            return line.into_any_element();
        }
        let current = items
            .iter()
            .find(|(item, _)| item.py_eq(value))
            .map(|(_, text)| text.clone())
            .unwrap_or_else(|| value.py_str());
        let open = self.open_menu.as_deref() == Some(name);
        let key = name.to_owned();
        let id = format!("option-{name}");
        let selector = id.clone();
        let button = div()
            .id(SharedString::from(id))
            .debug_selector(move || selector.clone())
            .role(Role::ComboBox)
            .aria_label(current.clone())
            .w(px(320.))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .h(px(36.))
            .px_3()
            .rounded_md()
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .text_size(px(14.))
            .when(available, |d| {
                d.cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_menu = if this.open_menu.as_deref() == Some(key.as_str()) {
                            None
                        } else {
                            Some(key.clone())
                        };
                        cx.notify();
                    }))
            })
            .child(div().truncate().child(current))
            .child(
                gpui::svg()
                    .path(crate::assets::icon("chevron-down"))
                    .size(px(14.))
                    .flex_none()
                    .text_color(rgb(theme::MUTED)),
            );
        let mut anchor = div().relative().child(button);
        if open {
            let mut list = div()
                .id(SharedString::from(format!("option-{name}-menu")))
                .occlude()
                .min_w(px(320.))
                .max_h(px(360.))
                .overflow_y_scroll()
                .p_1()
                .flex()
                .flex_col()
                .rounded(px(10.))
                .bg(rgb(theme::PANEL))
                .border_1()
                .border_color(rgb(theme::LINE))
                .shadow_lg()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.open_menu = None;
                    cx.notify();
                }));
            for (i, (item, text)) in items.into_iter().enumerate() {
                let on = item.py_eq(value);
                let key = name.to_owned();
                let id = format!("option-{name}-item-{i}");
                let selector = id.clone();
                list = list.child(
                    div()
                        .id(SharedString::from(id))
                        .debug_selector(move || selector.clone())
                        .role(Role::ListBoxOption)
                        .aria_label(text.clone())
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .text_size(px(14.))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_menu = None;
                            this.apply(&key, item.clone(), cx)
                        }))
                        .child(
                            div()
                                .w(px(14.))
                                .text_color(rgb(theme::ACCENT))
                                .child(if on { "✓" } else { "" }),
                        )
                        .child(text),
                );
            }
            anchor = anchor.child(
                div().absolute().top_full().left_0().child(
                    deferred(
                        anchored()
                            .anchor(gpui::Anchor::TopLeft)
                            .snap_to_window()
                            .child(div().mt_1().child(list)),
                    )
                    .with_priority(1),
                ),
            );
        }
        anchor.into_any_element()
    }

    /// The search of an option, when it is open.
    fn render_picker(&self, name: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (picking, picker) = self.picking.as_ref()?;
        if picking.option() != name {
            return None;
        }
        let skip: Vec<Handle> = Vec::new();
        Some(
            div()
                .w(px(360.))
                .flex()
                .flex_col()
                .gap_1()
                .child(picker.render(
                    &format!("option-{name}-pick"),
                    &skip,
                    |this: &mut ReportsView, (gid, _), window, cx| this.picked(gid, window, cx),
                    cx,
                ))
                .child(
                    link(format!("option-{name}-cancel"), tr("Cancel")).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.picking = None;
                            cx.notify();
                        },
                    )),
                )
                .into_any_element(),
        )
    }

    fn render_list_option(
        &self,
        name: &str,
        option: &MenuOption,
        labels: &HashMap<String, String>,
        available: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let surnames = matches!(option.kind, OptionKind::SurnameColor);
        let items: Vec<(String, String)> = if surnames {
            reports::surname_colors(option.get_value())
        } else {
            reports::id_list(option.get_value())
                .into_iter()
                .map(|gid| {
                    let label = labels
                        .get(&format!("{name}\u{0}{gid}"))
                        .cloned()
                        .unwrap_or_else(|| gid.clone());
                    (gid, label)
                })
                .collect()
        };
        let mut list = div().flex().flex_col().gap_1();
        for (i, (key_text, text)) in items.into_iter().enumerate() {
            let key = name.to_owned();
            let item = key_text.clone();
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().text_size(px(14.)).child(if surnames {
                        key_text.clone()
                    } else {
                        text.clone()
                    }))
                    .when(surnames, |d| {
                        d.child(
                            div()
                                .size(px(18.))
                                .rounded(px(5.))
                                .border_1()
                                .border_color(rgb(theme::LINE))
                                .bg(rgb(crate::preferences::parse_hex(&text).unwrap_or(0xffffff))),
                        )
                        .child(
                            div().w(px(120.)).children(
                                self.surname_fields
                                    .get(&(name.to_owned(), key_text.clone()))
                                    .map(Input::new),
                            ),
                        )
                    })
                    .when(available, |d| {
                        d.child(
                            link(format!("option-{name}-remove-{i}"), tr("Remove")).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.remove_from_list(&key, &item, cx)
                                }),
                            ),
                        )
                    }),
            );
        }
        let key = name.to_owned();
        list.when(available, |d| {
            d.child(
                link(format!("option-{name}-add"), tr("Add")).on_click(cx.listener(
                    move |this, _, window, cx| {
                        let picking = if surnames {
                            Picking::Surname(key.clone())
                        } else {
                            Picking::Add(key.clone())
                        };
                        this.start_picking(picking, window, cx)
                    },
                )),
            )
        })
        .children(self.render_picker(name, cx))
        .into_any_element()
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
                self.screen = None;
            }
            self.for_tree = tree;
        }
        let main = if self.screen.is_some() {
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
                    .id("reports-main")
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

/// The text of a value in a field: a whole float without its ".0" stays a float to Python, so it keeps it.
fn number_text(value: &PyValue) -> String {
    value.py_str()
}

/// A number typed in a `NumberOption`'s field: of the type of its value, between its bounds (`GuiNumberOption`'s spin button).
fn parse_number(text: &str, value: &PyValue, min: &PyValue, max: &PyValue) -> Option<PyValue> {
    let text = text.trim();
    let number = match value {
        PyValue::Int(_) => PyValue::Int(text.parse::<i64>().ok()?),
        _ => PyValue::Float(text.parse::<f64>().ok().filter(|f| f.is_finite())?),
    };
    let as_f64 = |v: &PyValue| match v {
        PyValue::Int(i) => Some(*i as f64),
        PyValue::Float(f) => Some(*f),
        _ => None,
    };
    let n = as_f64(&number)?;
    if as_f64(min).is_some_and(|m| n < m) || as_f64(max).is_some_and(|m| n > m) {
        return None;
    }
    Some(number)
}

/// The objects of a kind for a search, by Gramps ID.
fn id_choices(db: &DbGeneric, key: ObjKey) -> Vec<(Handle, String)> {
    object_choices(db, key)
        .into_iter()
        .filter_map(|(handle, label)| {
            let gid = gramps_id_of(db, key, &handle)?;
            Some((gid, label))
        })
        .collect()
}

fn gramps_id_of(db: &DbGeneric, key: ObjKey, handle: &str) -> Option<String> {
    match key {
        ObjKey::Media => db.get_media_from_handle(handle).ok()?.gramps_id,
        ObjKey::Place => db.get_place_from_handle(handle).ok()?.gramps_id,
        ObjKey::Note => db.get_note_from_handle(handle).ok()?.gramps_id,
        _ => None,
    }
}

fn object_label_of_id(db: &DbGeneric, key: ObjKey, gid: &str) -> Option<String> {
    let handle = match key {
        ObjKey::Media => db.get_media_from_gramps_id(gid).ok()??.handle?,
        ObjKey::Place => db.get_place_from_gramps_id(gid).ok()??.handle?,
        ObjKey::Note => db.get_note_from_gramps_id(gid).ok()??.handle?,
        _ => return None,
    };
    let label = crate::editor::object_label(db, crate::editor::class_of(key), &handle)?;
    Some(format!("{label} ({gid})"))
}

/// The surnames of the tree's people, sorted, for `SurnameColorOption`'s Add (`LastNameDialog`).
fn surname_choices(db: &DbGeneric) -> Vec<(Handle, String)> {
    let mut surnames: Vec<String> = db
        .iter_people()
        .filter_map(Result::ok)
        .map(|p| p.get_primary_name().get_surname())
        .filter(|s| !s.is_empty())
        .collect();
    surnames.sort();
    surnames.dedup();
    surnames.into_iter().map(|s| (s.clone(), s)).collect()
}

fn card(id: impl Into<SharedString>) -> gpui::Stateful<gpui::Div> {
    let id = id.into();
    let selector = id.to_string();
    div()
        .id(gpui::ElementId::Name(id))
        .debug_selector(move || selector.clone())
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .rounded(px(14.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::LINE))
}

fn muted(text: String) -> gpui::Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

/// An option's line: its label on the left (none for a tick box), its widget, its help under it; dimmed when unavailable.
fn row(label: Option<String>, widget: AnyElement, help: &str, available: bool) -> AnyElement {
    div()
        .flex()
        .items_start()
        .gap(px(18.))
        .py(px(8.))
        .border_t_1()
        .border_color(rgb(0xeef0ed))
        .when(!available, |d| d.opacity(0.45))
        .child(
            div()
                .w(px(210.))
                .flex_none()
                .pt(px(6.))
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .children(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(widget)
                .when(!help.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(rgb(theme::MUTED))
                            .child(help.to_owned()),
                    )
                }),
        )
        .into_any_element()
}

/// A tick box with its label.
fn check(id: String, label: String, on: bool) -> gpui::Stateful<gpui::Div> {
    let selector = id.clone();
    div()
        .id(gpui::ElementId::Name(id.into()))
        .debug_selector(move || selector.clone())
        .role(Role::CheckBox)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .gap_2p5()
        .text_size(px(14.))
        .cursor_pointer()
        .child(
            div()
                .size(px(16.))
                .flex_none()
                .rounded(px(4.))
                .border_1()
                .border_color(rgb(if on { theme::ACCENT } else { 0xb8bfbb }))
                .bg(rgb(if on { theme::ACCENT } else { theme::PANEL }))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.))
                .text_color(rgb(theme::PANEL))
                .when(on, |d| d.child("✓")),
        )
        .child(label)
}
