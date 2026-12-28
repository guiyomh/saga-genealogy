//! Choosing the people, families or records an option asks for.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Window, div, px};
use saga_calc::pyvalue::PyValue;
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_reports::menu::OptionKind;

use crate::i18n::tr;
use crate::records::editor::picker::Picker;
use crate::reports::model as reports;
use crate::reports::view::ReportsView;
use crate::reports::view::values::{id_choices, surname_choices};
use crate::ui::form::link;

/// What a click on an entry of a drop-down does.
pub(super) type Pick = std::rc::Rc<dyn Fn(&mut ReportsView, &mut Context<ReportsView>)>;

/// What a search of the report screen adds to.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Picking {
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

impl ReportsView {
    /// Open the search of an option.
    pub(super) fn start_picking(
        &mut self,
        picking: Picking,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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

    /// Whether the search of a person, family or other object is open.
    pub fn is_picking(&self) -> bool {
        self.picking.is_some()
    }

    /// The search found an object: it is the option's value, or is added to it.
    pub(super) fn picked(&mut self, gid: Handle, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn remove_from_list(&mut self, name: &str, gid: &str, cx: &mut Context<Self>) {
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

    /// The search of an option, when it is open.
    pub(super) fn render_picker(&self, name: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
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
}
