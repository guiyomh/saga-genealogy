//! "Relationship with…" from the person sheet: the window of the Relationship Calculator (gramps/plugins/tool/relcalc.py, `RelCalc`), about the person of the sheet instead of the active person of a tool.
//!
//! Gramps' person tree is Saga's person list, filtered by name or ID (the first 200 matches); choosing a person computes the text, as `RelCalc.on_apply_clicked` does on each change of the selection. The result is `crate::person::relcalc`'s. Out of the Tools section by decision of the user (`port/notes.md`, M9).

use gpui::{
    Context, Entity, EventEmitter, FontWeight, Role, SharedString, WeakEntity, Window, div,
    prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputState};
use saga_calc::relationship::get_relationship_calculator;
use saga_calc::tool::ToolError;
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::person::relcalc::{self, RelResult};
use crate::records::editor::{label, text_input};
use crate::session::Tree;
use crate::shell::Workspace;
use crate::tools::view::{banner, card};
use crate::ui::{fonts, theme};

/// What the screen asks of the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelationshipEvent {
    /// Back to the sheet.
    Close,
    /// The sheet of a person of the result.
    Show(Handle),
}

/// The screen, for one person.
pub struct RelationshipView {
    workspace: WeakEntity<Workspace>,
    /// The person of the sheet, and their name.
    pub person: Handle,
    name: String,
    pub filter: Entity<InputState>,
    /// The people matching the filter, with the filter they match.
    matches: (String, Vec<(Handle, String)>),
    pub other: Option<Handle>,
    /// The relationships of the chosen person to the person of the sheet, or the error that stopped the search.
    pub result: Option<RelResult>,
    error: Option<String>,
}

impl EventEmitter<RelationshipEvent> for RelationshipView {}

impl RelationshipView {
    pub fn new(
        workspace: WeakEntity<Workspace>,
        person: Handle,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        RelationshipView {
            workspace,
            person,
            name,
            filter: text_input(window, cx, "", tr("Filter by name or ID")),
            matches: (String::from("\u{0}"), Vec::new()),
            other: None,
            result: None,
            error: None,
        }
    }

    /// `on_apply_clicked`: the relationships of `other` to the person of the sheet.
    pub fn choose(&mut self, other: Handle, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        let compute = |tree: &Tree| -> Result<RelResult, ToolError> {
            let person = tree.db.get_person_from_handle(&self.person)?;
            let other = tree.db.get_person_from_handle(&other)?;
            let mut calculator = get_relationship_calculator(false, None);
            relcalc::compute(&tree.db, &mut calculator, &person, &other)
        };
        let result = workspace.read(cx).tree().map(compute);
        (self.result, self.error) = match result {
            Some(Ok(result)) => (Some(result), None),
            Some(Err(error)) => {
                log::error!("relationship: {error}");
                (None, Some(error.to_string()))
            }
            None => (None, None),
        };
        self.other = Some(other);
        cx.notify();
    }

    /// Look for the people that match the filter, when it changed.
    fn update_matches(&mut self, cx: &mut Context<Self>) {
        let filter = crate::records::editor::value(&self.filter, cx).to_lowercase();
        if self.matches.0 == filter {
            return;
        }
        let people = self
            .workspace
            .upgrade()
            .and_then(|w| {
                w.read(cx).tree().map(|tree| {
                    tree.people
                        .iter()
                        .filter(|row| row.row.handle != self.person)
                        .filter(|row| row.matches(&filter))
                        .take(200)
                        .map(|row| {
                            (
                                row.row.handle.clone(),
                                format!("{} · {}", row.label, row.row.saga_id),
                            )
                        })
                        .collect()
                })
            })
            .unwrap_or_default();
        self.matches = (filter, people);
    }

    /// A person of the result, as a card with the gender's edge; a click opens their sheet.
    fn person_card(
        &self,
        id: String,
        person: &crate::person::sheet::model::PersonCard,
        strong: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let handle = person.handle.clone();
        div()
            .id(SharedString::from(id))
            .role(Role::Link)
            .aria_label(format!("{} {}", person.name, person.years))
            .w(px(250.))
            .flex_none()
            .flex()
            .flex_col()
            .px_3()
            .py_1p5()
            .rounded(px(10.))
            .bg(rgb(if strong {
                theme::ACCENT_TINT
            } else {
                crate::person::sheet::view::colors::SUBTLE
            }))
            .border_l_3()
            .border_color(rgb(theme::gender_color(person.gender)))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .on_click(
                cx.listener(move |_, _, _, cx| cx.emit(RelationshipEvent::Show(handle.clone()))),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::INK))
                    .line_clamp(2)
                    .child(person.name.clone()),
            )
            .when(!person.years.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(theme::MUTED))
                        .child(person.years.clone()),
                )
            })
    }

    /// The result: for each relationship, the relationship in large, Gramps' sentence, then the two lines of ancestors meeting at the common ancestor (a Saga addition).
    fn render_result(&self, active_name: &str, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(result) = &self.result else {
            return div()
                .id("relcalc-result")
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .py_10()
                .text_color(rgb(theme::MUTED))
                .child(div().text_size(px(34.)).child("⚯"))
                .child(
                    div().text_size(px(14.)).child(
                        tr("Choose a person in the list to see how they are related to %s.")
                            .replace("%s", active_name),
                    ),
                )
                .into_any_element();
        };
        let mut body = div().id("relcalc-result").flex().flex_col().gap_6().pt_2();
        if result.lines.is_empty() {
            body = body.child(
                div()
                    .text_size(px(15.))
                    .text_color(rgb(theme::INK))
                    .child(result.text.trim().to_owned()),
            );
        }
        let sentences: Vec<&str> = result.text.lines().collect();
        for (i, line) in result.lines.iter().enumerate() {
            let mut relationship = line.relationship.clone();
            if let Some(first) = relationship.chars().next() {
                relationship = first
                    .to_uppercase()
                    .chain(relationship.chars().skip(1))
                    .collect();
            }
            let mut block = div()
                .flex()
                .flex_col()
                .gap_3()
                .when(i > 0, |d| {
                    d.pt_5().border_t_1().border_color(rgb(theme::LINE))
                })
                .child(
                    div()
                        .id(SharedString::from(format!("relcalc-relationship-{i}")))
                        .font_family(fonts::TITLE)
                        .text_size(px(26.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::ACCENT))
                        .child(relationship),
                )
                .children(sentences.get(i).map(|sentence| {
                    div()
                        .text_size(px(14.))
                        .text_color(rgb(crate::person::sheet::view::colors::TEXT_2))
                        .child(sentence.trim().to_owned())
                }));
            if let Some(ancestor) = line.line_a.last() {
                let generations = |n: usize| {
                    if n == 1 {
                        tr("1 generation")
                    } else {
                        tr("%d generations").replace("%d", &n.to_string())
                    }
                };
                let column = |key: &str,
                              people: &[crate::person::sheet::model::PersonCard],
                              cx: &mut Context<Self>| {
                    let mut column = div().flex().flex_col().items_center();
                    // From just below the common ancestor down to the person.
                    for (g, person) in people.iter().rev().skip(1).enumerate() {
                        column = column
                            .child(div().w(px(2.)).h(px(14.)).bg(rgb(theme::LINE)))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .w(px(28.))
                                            .text_right()
                                            .text_size(px(11.))
                                            .text_color(rgb(theme::MUTED))
                                            .child(format!("+{}", g + 1)),
                                    )
                                    .child(self.person_card(
                                        format!("relcalc-{i}-{key}-{g}"),
                                        person,
                                        g + 2 == people.len(),
                                        cx,
                                    ))
                                    .child(div().w(px(28.))),
                            );
                    }
                    column
                };
                let ends = div()
                    .flex()
                    .justify_center()
                    .gap_2()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(
                        [
                            (line.line_a.len() > 1).then(|| {
                                format!(
                                    "{} : {}",
                                    result.active.name,
                                    generations(line.line_a.len() - 1)
                                )
                            }),
                            (line.line_b.len() > 1).then(|| {
                                format!(
                                    "{} : {}",
                                    result.other.name,
                                    generations(line.line_b.len() - 1)
                                )
                            }),
                        ]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" · "),
                    );
                let direct = line.line_a.len() == 1 || line.line_b.len() == 1;
                block = block.child(
                    div()
                        .id(SharedString::from(format!("relcalc-lines-{i}")))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .p_4()
                        .rounded(px(12.))
                        .border_1()
                        .border_color(rgb(theme::LINE))
                        .child(label(if direct {
                            tr("Direct line")
                        } else if line.common.len() > 1 {
                            tr("Common ancestors")
                        } else {
                            tr("Common ancestor")
                        }))
                        .child(
                            div()
                                .pt_1()
                                .flex()
                                .gap_2()
                                .children(line.common.iter().enumerate().map(|(k, person)| {
                                    self.person_card(
                                        format!("relcalc-{i}-common-{k}"),
                                        person,
                                        true,
                                        cx,
                                    )
                                }))
                                .when(line.common.is_empty(), |d| {
                                    d.child(self.person_card(
                                        format!("relcalc-{i}-common-0"),
                                        ancestor,
                                        true,
                                        cx,
                                    ))
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_center()
                                .items_start()
                                .gap_8()
                                .child(column("a", &line.line_a, cx))
                                .child(column("b", &line.line_b, cx)),
                        )
                        .child(div().pt_2().child(ends)),
                );
            }
            body = body.child(block);
        }
        body.into_any_element()
    }
}

impl Render for RelationshipView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.update_matches(cx);
        let mut people = div()
            .id("relcalc-people")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        for (index, (handle, text)) in self.matches.1.iter().enumerate() {
            let selected = self.other.as_ref() == Some(handle);
            let handle = handle.clone();
            people = people.child(
                div()
                    .id(SharedString::from(format!("relcalc-person-{index}")))
                    .debug_selector(move || format!("relcalc-person-{index}"))
                    .role(Role::Button)
                    .aria_label(text.clone())
                    .px_2()
                    .py_1()
                    .rounded(px(6.))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .when(selected, |d| d.bg(rgb(theme::ACCENT_TINT)))
                    .when(!selected, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                    .on_click(cx.listener(move |this, _, _, cx| this.choose(handle.clone(), cx)))
                    .child(text.clone()),
            );
        }
        let title = tr("Relationship with %(person_name)s").replace("%(person_name)s", &self.name);
        div()
            .id("relationship")
            .role(Role::Main)
            .aria_label(title.clone())
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap_4()
            .px_8()
            .py_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_1()
                    .child(
                        crate::records::editor::link(
                            "relationship-back",
                            format!("‹ {}", self.name),
                        )
                        .debug_selector(|| "relationship-back".to_owned())
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(RelationshipEvent::Close))),
                    )
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(26.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    ),
            )
            .children(
                self.error
                    .clone()
                    .map(|error| banner(true, Some(tr("The tool stopped on an error")), error)),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_4()
                    .child(
                        card("relcalc-list")
                            .w(px(360.))
                            .flex_none()
                            .child(label(tr("Select a person to determine the relationship")))
                            .child(Input::new(&self.filter))
                            .child(people),
                    )
                    .child(
                        card("relcalc-text")
                            .flex_1()
                            .min_w_0()
                            .overflow_y_scroll()
                            .child(self.render_result(&self.name, cx)),
                    ),
            )
    }
}
