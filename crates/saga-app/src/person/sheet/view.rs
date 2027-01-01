//! The person sheet, drawn: one page on one panel, in the order of the design the user approved on 2026-12-25 ("D"; `port/notes.md`, M9). Who the person is, with the light of their records; what is to be found or finished about them; their family up to the grandparents; their life on a line of time; their places; their photos and records; their link with the home person; their names, associations and notes. Every person on it is a link to their sheet.

use gpui::{AnyElement, Role, canvas, div, prelude::*, px, rgb};
use saga_model::baseobj::Handle;

use crate::person::sheet::components::actions::{SheetEdit, SheetFrame};
use crate::person::sheet::components::families::render_families;
use crate::person::sheet::components::home_link::render_home_link;
use crate::person::sheet::components::identity::{
    render_attributes, render_identity, render_portrait,
};
use crate::person::sheet::components::life::render_life;
use crate::person::sheet::components::media::{MediaNav, render_media};
use crate::person::sheet::components::menus::render_actions;
use crate::person::sheet::components::names::{render_associations, render_names, render_notes};
use crate::person::sheet::components::pinned::{render_pinned, watch_name};
use crate::person::sheet::components::places::render_places;
use crate::person::sheet::components::todo::render_todo;
use crate::person::sheet::model::PersonSheet;
use crate::ui::click::Navigate;
use crate::ui::selectable::selection_page;
use crate::ui::{colors, theme};

/// The content width from which the sheet has two columns: the families side by side, the places beside their map, the light at the right of the name; under it, they go one below the other.
pub const TWO_COLUMNS: f32 = 920.;

/// The sheet; `nav` opens a person's sheet, `family_nav` a family's view.
pub fn render(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    family_nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<&SheetEdit>,
    media: Option<&MediaNav>,
    mut frame: SheetFrame,
) -> AnyElement {
    let wide = frame.width >= TWO_COLUMNS;
    let actions = render_actions(sheet, &mut frame, edit).into_any_element();
    let link_in_tree = (frame.in_tree)();
    let SheetFrame {
        name_form,
        tags,
        association_form,
        map,
        todo,
        with_family,
        toggle_family,
        history,
        search,
        scroll,
        associations,
        pinned,
        ..
    } = frame;
    let identity = div()
        .flex()
        .gap_x_7()
        .gap_y_5()
        .when(!wide, |d| d.flex_col())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .gap_7()
                .child(render_portrait(sheet, media, edit))
                .child(div().flex_1().min_w_0().child(render_identity(
                    sheet,
                    tags,
                    watch_name(scroll, pinned),
                ))),
        )
        .child(
            div()
                .when(wide, |d| d.w(px(280.)).flex_none())
                .child(actions),
        );
    let page = div()
        .id("sheet")
        .role(Role::Main)
        .aria_label(sheet.card.name.clone())
        .size_full()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .flex()
        .flex_col()
        .px_7()
        .py_5()
        .child(
            div()
                .debug_selector(|| "sheet-page".to_owned())
                .flex_none()
                .flex()
                .flex_col()
                .gap_9()
                .px_8()
                .pt_7()
                .pb_9()
                .rounded(px(14.))
                .bg(rgb(theme::PANEL))
                .child(identity.pb_8().border_b_1().border_color(rgb(colors::RULE)))
                .children(render_todo(&sheet.todo, todo))
                .child(render_families(sheet, nav, family_nav, edit, wide))
                .children(render_attributes(sheet))
                .child(render_life(
                    sheet,
                    nav,
                    media,
                    edit,
                    (with_family, toggle_family),
                    history,
                    search,
                ))
                .children(render_places(sheet, map, wide))
                .children(render_media(sheet, media, edit))
                .child(render_home_link(sheet, nav, link_in_tree))
                .child(render_names(sheet, edit, name_form))
                .children(
                    render_associations(sheet, nav, edit, association_form).map(|part| {
                        let drawn = associations.clone();
                        part.relative().child(
                            canvas(move |bounds, _, _| drawn.set(bounds), |_, _, _, _| {})
                                .absolute()
                                .size_full(),
                        )
                    }),
                )
                .children(render_notes(sheet, edit)),
        );
    div()
        .relative()
        .flex_1()
        .h_full()
        .min_w_0()
        .child(selection_page("sheet-selection", page))
        .when(pinned.passed.get(), |d| {
            d.child(render_pinned(sheet, scroll, pinned, associations))
        })
        .into_any_element()
}
