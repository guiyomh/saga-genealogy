//! What the window draws: the rail, the list, the map overlay and the page of the person.
//!
//! A part of [`Workspace`], the main window (`shell.rs`), which says what it follows of Gramps; moved here whole.

use super::*;

impl Workspace {
    /// The width of the rail, folded or not.
    pub fn rail_width(&self) -> f32 {
        if self.rail_collapsed {
            RAIL_FOLDED
        } else {
            RAIL_WIDTH
        }
    }

    /// The width left to the view at the right of the rail and of the people list: what the sheet and the family view lay themselves out in.
    pub fn content_width(&self) -> f32 {
        let list = if self.section == Section::Person {
            if self.list_collapsed {
                LIST_FOLDED
            } else {
                LIST_WIDTH
            }
        } else {
            0.
        };
        self.viewport_width - self.rail_width() - list
    }

    /// Fold the rail to its icons, or unfold it.
    pub fn toggle_rail(&mut self, cx: &mut Context<Self>) {
        self.rail_collapsed = !self.rail_collapsed;
        cx.notify();
    }

    pub fn rail_collapsed(&self) -> bool {
        self.rail_collapsed
    }

    /// Fold the people list into a strip, or unfold it.
    pub fn toggle_list(&mut self, cx: &mut Context<Self>) {
        self.list_collapsed = !self.list_collapsed;
        cx.notify();
    }

    pub fn list_collapsed(&self) -> bool {
        self.list_collapsed
    }

    pub(super) fn render_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let folded = self.rail_collapsed;
        let toggle_label = if folded {
            tr("Show the menu")
        } else {
            tr("Fold the menu")
        };
        let mut rail = div()
            .id("rail")
            .role(Role::Navigation)
            .aria_label(tr("Views"))
            .w(px(self.rail_width()))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .when(folded, |d| d.px_2().items_center())
            .bg(rgb(theme::PANEL))
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .when(!folded, |d| d.justify_between().pl_2())
                    .when(folded, |d| d.flex_col().gap_2().pb_4())
                    // The logo of the splash screen (D0), with the name when the rail is open.
                    .child(
                        div()
                            .id("rail-logo")
                            .debug_selector(|| "rail-logo".to_owned())
                            .when(folded, |d| {
                                d.tooltip(|window, cx| {
                                    let checkout = build_label::checkout();
                                    Tooltip::new(build_label::full(&checkout)).build(window, cx)
                                })
                            })
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                gpui::img(crate::start::splash::logo())
                                    .size(px(30.))
                                    .flex_none()
                                    .aria_label("Saga"),
                            )
                            .when(!folded, |d| {
                                d.child(
                                    div()
                                        .font_family(fonts::TITLE)
                                        .text_xl()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme::ACCENT))
                                        .child("Saga"),
                                )
                            }),
                    )
                    .child(
                        fold_button(
                            "rail-toggle",
                            toggle_label,
                            if folded { "expand" } else { "collapse" },
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_rail(cx))),
                    ),
            )
            // Which Saga is open: the version, or the branch and the worktree of a development build. The end of a long branch name is what tells it from another, so the middle is cut.
            .when(!folded, |d| {
                let checkout = build_label::checkout();
                let full = SharedString::from(build_label::full(&checkout));
                let tip = full.clone();
                d.child(
                    div()
                        .id("rail-build")
                        .debug_selector(|| "rail-build".to_owned())
                        .aria_label(full)
                        .w_full()
                        .pl_2()
                        .pb_4()
                        .text_size(px(11.))
                        .text_color(rgb(theme::MUTED))
                        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                        .children(build_label::lines(&checkout).into_iter().map(|line| {
                            div()
                                .w_full()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis_middle()
                                .child(line)
                        })),
                )
            });
        for section in Section::ALL {
            if section.after_gap() {
                rail = rail.child(div().h(px(18.)));
            }
            let shown = self.tree.is_some() || section.without_tree();
            let active = self.section == section && shown;
            let enabled = self.section_enabled(section)
                && shown
                && (!self.busy() || section == Section::Exchange);
            let color = if active {
                theme::ACCENT
            } else if enabled {
                theme::INK
            } else {
                theme::LINE
            };
            rail = rail.child(
                div()
                    .id(SharedString::from(format!("rail-{section:?}")))
                    .debug_selector(move || format!("rail-{section:?}"))
                    .role(Role::Button)
                    .aria_label(section.label())
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .when(folded, |d| {
                        d.py_1p5().tooltip(move |window, cx| {
                            Tooltip::new(section.label()).build(window, cx)
                        })
                    })
                    .rounded_md()
                    .text_sm()
                    .when(active, |d| {
                        d.bg(rgb(theme::ACCENT_TINT)).text_color(rgb(theme::ACCENT))
                    })
                    .when(!active && enabled, |d| {
                        d.text_color(rgb(theme::INK))
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                    })
                    .when(!enabled, |d| d.text_color(rgb(theme::LINE)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if enabled {
                            this.set_section(section, cx);
                        }
                    }))
                    .child(
                        svg()
                            .path(section.icon())
                            .size(px(if folded { 20. } else { 16. }))
                            .flex_none()
                            .text_color(rgb(color)),
                    )
                    .when(!folded, |d| d.child(section.label())),
            );
        }
        rail.child(div().flex_1().min_h(px(18.)))
            .child(self.render_collaboration_box(folded, cx))
            .child(self.render_rail_foot(cx))
    }

    /// The foot of the rail: Undo, Redo and a menu with the Preferences, the tree's name, Close and About. On Linux and Windows Saga has no menu bar, so these were reachable by their shortcuts only (a Saga addition, `port/notes.md`, M9).
    fn render_rail_foot(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let folded = self.rail_collapsed;
        let (undo, redo) = self.undo_labels();
        let step = |id: &'static str, icon: &str, label: Option<String>, fallback: String| {
            let enabled = label.is_some();
            let label = label.unwrap_or(fallback).replace('_', "");
            let tip = label.clone();
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(label)
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .size(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(rgb(theme::HOVER)))
                })
                .child(
                    svg()
                        .path(crate::ui::assets::icon(icon))
                        .size(px(16.))
                        .text_color(rgb(if enabled { theme::INK } else { theme::LINE })),
                )
        };
        let item = |id: &'static str, text: String, enabled: bool| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::MenuItem)
                .aria_label(text.clone())
                .px_3()
                .py_1p5()
                .rounded(px(8.))
                .text_size(px(14.))
                .text_color(rgb(if enabled { theme::INK } else { theme::LINE }))
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(rgb(theme::HOVER)))
                })
                .child(text)
        };
        let can_rename = self.tree.as_ref().is_some_and(|t| !t.readonly) && !self.busy();
        let has_tree = self.tree.is_some();
        let menu =
            self.rail_menu_open.then(|| {
                let menu =
                    div()
                        .id("rail-menu")
                        .debug_selector(|| "rail-menu".to_owned())
                        .occlude()
                        .role(Role::Menu)
                        .w(px(240.))
                        .p_1p5()
                        .flex()
                        .flex_col()
                        .rounded(px(12.))
                        .bg(rgb(theme::PANEL))
                        .border_1()
                        .border_color(rgb(theme::LINE))
                        .shadow_lg()
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            this.rail_menu_open = false;
                            cx.notify();
                        }))
                        .child(
                            item("rail-menu-preferences", tr("Preferences…"), true).on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.rail_menu_open = false;
                                    this.open_preferences(window, cx);
                                }),
                            ),
                        )
                        .child(
                            item("rail-menu-rename", tr("Rename Family Tree…"), can_rename)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if can_rename {
                                        this.rail_menu_open = false;
                                        this.rename_dialog(window, cx);
                                    }
                                })),
                        )
                        .child(
                            item("rail-menu-close", tr("Close the tree"), has_tree).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    if has_tree {
                                        this.rail_menu_open = false;
                                        this.close_tree(cx);
                                    }
                                }),
                            ),
                        )
                        .child(div().my_1().h(px(1.)).bg(rgb(theme::LINE)))
                        .child(item("rail-menu-about", tr("About Saga"), true).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.rail_menu_open = false;
                                this.show_about(cx);
                            }),
                        ));
                div().absolute().bottom_full().left_0().child(
                    deferred(
                        anchored()
                            .anchor(gpui::Anchor::BottomLeft)
                            .snap_to_window()
                            .child(div().mb_1().child(menu)),
                    )
                    .with_priority(1),
                )
            });
        div()
            .id("rail-foot")
            .w_full()
            .flex()
            .when(folded, |d| d.flex_col())
            .items_center()
            .gap_1()
            .child(
                step("rail-undo", "undo", undo, tr("Undo"))
                    .on_click(cx.listener(|this, _, window, cx| this.undo(window, cx))),
            )
            .child(
                step("rail-redo", "redo", redo, tr("Redo"))
                    .on_click(cx.listener(|this, _, window, cx| this.redo(window, cx))),
            )
            .when(!folded, |d| d.child(div().flex_1()))
            .child(
                div()
                    .relative()
                    .child(
                        step(
                            "rail-more",
                            "more",
                            Some(tr("Preferences, tree, About")),
                            String::new(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.rail_menu_open = !this.rail_menu_open;
                            cx.notify();
                        })),
                    )
                    .children(menu),
            )
    }

    /// The tree being opened on a background thread, if any.
    pub fn opening(&self) -> Option<&PathBuf> {
        self.opening.as_ref()
    }

    /// The status line's text.
    pub fn status(&self) -> &SharedString {
        &self.status
    }

    pub(super) fn render_list(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.list_collapsed {
            return div()
                .id("people")
                .role(Role::List)
                .aria_label(gramps("People"))
                .w(px(LIST_FOLDED))
                .flex_none()
                .h_full()
                .pt_4()
                .flex()
                .flex_col()
                .items_center()
                .bg(rgb(0xfbfbf9))
                .border_r_1()
                .border_color(rgb(theme::LINE))
                .child(
                    fold_button("list-toggle", tr("Show the list"), "expand")
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_list(cx))),
                )
                .into_any_element();
        }
        div()
            .id("people")
            .role(Role::List)
            .aria_label(gramps("People"))
            .w(px(LIST_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(0xfbfbf9))
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .px_4()
                    .pt_4()
                    .pb_3()
                    .border_b_1()
                    .border_color(rgb(theme::LINE))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_baseline()
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::INK))
                                    .child(gramps("People")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .text_color(rgb(theme::MUTED))
                                            .child(self.filtered.len().to_string()),
                                    )
                                    .child(
                                        fold_button("list-toggle", tr("Fold the list"), "collapse")
                                            .on_click(
                                                cx.listener(|this, _, _, cx| this.toggle_list(cx)),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        Input::new(&self.filter)
                            .prefix(div().text_color(rgb(theme::MUTED)).child("⌕")),
                    )
                    .child(self.render_sourcing_filter(cx)),
            )
            .when(self.items.is_empty() && self.tree.is_some(), |d| {
                d.child(
                    div()
                        .id("people-no-result")
                        .debug_selector(|| "people-no-result".to_owned())
                        .px_4()
                        .pt_6()
                        .text_color(rgb(theme::MUTED))
                        .child(tr("No result")),
                )
            })
            .child(
                uniform_list(
                    "people-list",
                    self.items.len(),
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.render_rows(range, cx)
                    }),
                )
                .track_scroll(&self.list_scroll)
                .px_2()
                .flex_1(),
            )
            .into_any_element()
    }

    /// The caption "Records" over the one-line segmented filter of D1: Complete, Partial, Without source, each with its light. It is also the legend of the list's lights.
    fn render_sourcing_filter(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.sourcing_filter;
        let segment = |sourcing: Sourcing, label: String, first: bool| {
            let on = current == Some(sourcing);
            div()
                .id(SharedString::from(format!("sourcing-{sourcing:?}")))
                .debug_selector(move || format!("sourcing-{sourcing:?}"))
                .role(Role::RadioButton)
                .aria_label(label.clone())
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .gap_1()
                .py_1()
                .cursor_pointer()
                .when(!first, |d| d.border_l_1().border_color(rgb(theme::LINE)))
                .when(on, |d| {
                    d.bg(rgb(theme::ACCENT_TINT))
                        .text_color(rgb(theme::ACCENT))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let next = (this.sourcing_filter != Some(sourcing)).then_some(sourcing);
                    this.set_sourcing_filter(next, cx);
                }))
                .child(
                    div()
                        .size(px(8.))
                        .flex_none()
                        .rounded_full()
                        .bg(rgb(sourcing_color(sourcing))),
                )
                .child(label)
        };
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::MUTED))
                    .child(tr("Records").to_uppercase()),
            )
            .child(
                div()
                    .id("sourcing-filter")
                    .role(Role::RadioGroup)
                    .aria_label(tr("Records"))
                    .flex()
                    .rounded(px(9.))
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .bg(rgb(theme::PANEL))
                    .overflow_hidden()
                    .text_size(px(12.))
                    .text_color(rgb(theme::INK))
                    .child(segment(Sourcing::Complete, tr("Complete"), true))
                    .child(segment(Sourcing::Partial, tr("Partly"), false))
                    .child(segment(Sourcing::None, tr("Without source"), false)),
            )
    }

    /// The list rows in `range`; the years and sourcing of the people drawn are computed then, and kept.
    fn render_rows(
        &mut self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let locks = self.others_locks();
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let mut rows = Vec::with_capacity(range.len());
        for ix in range {
            let row = match &self.items[ix] {
                ListItem::Group { surname, count } => {
                    let surname = if surname.is_empty() {
                        crate::preferences::get_text("preferences.no-surname-text")
                    } else {
                        surname.clone()
                    };
                    div()
                        .id(ix)
                        .role(Role::Heading)
                        .aria_label(format!("{surname}, {count}"))
                        .h(px(ROW_HEIGHT))
                        .px_2p5()
                        .flex()
                        .items_end()
                        .pb_1()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::MUTED))
                        .child(format!("{} · {count}", surname.to_uppercase()))
                        .into_any_element()
                }
                ListItem::Person(i) => {
                    let row = &tree.people[*i];
                    let handle = row.row.handle.clone();
                    let (years, sourcing) = self
                        .extras
                        .entry(handle.clone())
                        .or_insert_with(|| sheet::list_extras(&tree.db, &handle))
                        .clone();
                    let is_selected = self.selected.as_deref() == Some(handle.as_str());
                    let lock = locks.iter().find(|lock| lock.handles.contains(&handle));
                    let mark = lock.map(|lock| self.lock_mark(lock, 18.));
                    let given = if row.row.given_name.is_empty() {
                        row.label.clone()
                    } else {
                        row.row.given_name.clone()
                    };
                    div()
                        .id(ix)
                        .role(Role::ListItem)
                        .aria_label(format!(
                            "{}, {years}, {}, {}",
                            row.label,
                            row.row.saga_id,
                            sourcing_label(sourcing)
                        ))
                        .h(px(ROW_HEIGHT))
                        .px_2p5()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(9.))
                        .text_size(px(14.))
                        .cursor_pointer()
                        .when(is_selected, |d| {
                            d.bg(rgb(theme::ACCENT_TINT))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0x0b4f49))
                        })
                        .when(!is_selected, |d| {
                            d.text_color(rgb(theme::INK))
                                .hover(|d| d.bg(rgb(theme::HOVER)))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| this.select(&handle, cx)))
                        .child(
                            div()
                                .size(px(8.))
                                .flex_none()
                                .rounded_full()
                                .bg(rgb(sourcing_color(sourcing))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(given),
                        )
                        .children(mark)
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::NORMAL)
                                .text_color(rgb(theme::MUTED))
                                .child(years),
                        )
                        .into_any_element()
                }
            };
            rows.push(row);
        }
        rows
    }

    /// Close the large map.
    pub fn close_map_overlay(&mut self, cx: &mut Context<Self>) {
        if self.person_map_large.take().is_some() {
            cx.notify();
        }
    }

    /// The sheet's map, larger, over the window: closed by its cross or Escape.
    pub(super) fn render_map_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let map = self.person_map_large.clone()?;
        let title = self
            .sheet
            .as_ref()
            .map(|s| tr("Map of %s").replace("%s", &s.card.name))
            .unwrap_or_default();
        Some(
            div()
                .id("map-overlay-scrim")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgba(0x1d252166))
                .child(
                    div()
                        .id("map-overlay")
                        .debug_selector(|| "map-overlay".to_owned())
                        .track_focus(&self.map_overlay_focus)
                        .role(Role::Dialog)
                        .aria_label(title.clone())
                        .w(gpui::relative(0.9))
                        .h(gpui::relative(0.88))
                        .flex()
                        .flex_col()
                        .rounded(px(14.))
                        .bg(rgb(theme::PANEL))
                        .shadow_lg()
                        .overflow_hidden()
                        .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                            if event.keystroke.key == "escape" {
                                this.close_map_overlay(cx);
                            }
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .px_6()
                                .py_3()
                                .border_b_1()
                                .border_color(rgb(theme::LINE))
                                .child(
                                    div()
                                        .flex_1()
                                        .font_family(crate::ui::fonts::TITLE)
                                        .text_xl()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme::INK))
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .id("map-overlay-close")
                                        .debug_selector(|| "map-overlay-close".to_owned())
                                        .role(Role::Button)
                                        .aria_label(tr("Close"))
                                        .px_2()
                                        .rounded_md()
                                        .text_size(px(20.))
                                        .text_color(rgb(theme::MUTED))
                                        .cursor_pointer()
                                        .hover(|d| {
                                            d.bg(rgb(theme::HOVER)).text_color(rgb(theme::INK))
                                        })
                                        .child("×")
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.close_map_overlay(cx)
                                            }),
                                        ),
                                ),
                        )
                        .child(div().flex_1().min_h_0().flex().child(map)),
                )
                .into_any_element(),
        )
    }

    /// Close the two menus of the sheet's header.
    pub(super) fn close_sheet_menus(&mut self) {
        self.sheet_add_open = false;
        self.sheet_more_open = false;
    }

    pub(super) fn render_person(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let locked = match (self.section, &self.family, &self.sheet) {
            (Section::Family, Some(family), _) => {
                self.edited_by(&EditorKey::Family(family.handle.clone()))
            }
            (Section::Family | Section::Tree, ..) => None,
            (_, _, Some(sheet)) => {
                self.edited_by(&EditorKey::Person(Some(sheet.card.handle.clone())))
            }
            _ => None,
        };
        if let Some(sheet) = &self.sheet {
            let places = sheet.places.clone();
            self.person_map.update(cx, |map, cx| {
                if map.places() != places.as_slice() {
                    map.set_places(places, None, cx);
                }
            });
        }
        let (back, forward) = self.can_go();
        let name_form = self.render_name_form(cx);
        let association_form = self.render_association_form(cx);
        let nav_button = |id: &'static str, label: String, glyph: &'static str, enabled: bool| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .px_3()
                .py_1()
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(0xd5dadf))
                .bg(rgb(theme::PANEL))
                .text_color(rgb(if enabled { theme::INK } else { theme::LINE }))
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(rgb(theme::HOVER)))
                })
                .child(glyph)
        };
        let title = self
            .tree
            .as_ref()
            .map(|t| t.title.clone())
            .unwrap_or_default();
        let navigate = |handle: Handle| -> Navigate {
            Box::new(cx.listener(move |this: &mut Self, _, _, cx| {
                this.section = Section::Person;
                this.select(&handle, cx);
            }))
        };
        let family_navigate = |handle: Handle| -> Navigate {
            Box::new(cx.listener(move |this: &mut Self, _, _, cx| this.show_family(&handle, cx)))
        };
        let paths = self.tree.as_ref().map(|t| MediaPaths::of(&t.db));
        let thumbs = self.thumbs.clone();
        let thumb = move |line: &sheet::MediaLine| {
            paths
                .as_ref()
                .and_then(|p| document::thumb(p, &thumbs, line))
        };
        let toolbar = div()
            .h(px(56.))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .px_7()
            .child(
                nav_button("go-back", menu_label("_Back"), "‹", back)
                    .on_click(cx.listener(|this, _, _, cx| this.go_back(cx))),
            )
            .child(
                nav_button("go-forward", menu_label("_Forward"), "›", forward)
                    .on_click(cx.listener(|this, _, _, cx| this.go_forward(cx))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(theme::MUTED))
                    .child(title),
            );
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(toolbar)
            .children(
                locked
                    .as_ref()
                    .map(|lock| self.render_locked(lock).into_any_element()),
            )
            .child(match self.section {
                Section::Family => match &self.family {
                    Some(family) => {
                        let handle = family.handle.clone();
                        let writable =
                            self.tree.as_ref().is_some_and(|t| !t.readonly) && locked.is_none();
                        let edit: Option<(Navigate, Navigate, Navigate)> = writable.then(|| {
                            let other = handle.clone();
                            let merging = handle.clone();
                            let edit: Navigate =
                                Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                    this.edit_family(Some(handle.clone()), window, cx)
                                }));
                            let delete: Navigate =
                                Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                    this.delete_family(&other, window, cx)
                                }));
                            let merge: Navigate =
                                Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                    this.merge_with(PickerKind::Family, &merging, window, cx)
                                }));
                            (edit, delete, merge)
                        });
                        let open = Self::media_open(|i| (family.media.clone(), i), None, cx);
                        let media = MediaNav {
                            thumb: &thumb,
                            open: &open,
                        };
                        let tags = self.tag_marks(TagOwner::Family(family.handle.clone()), cx);
                        family_view::render(
                            family,
                            &navigate,
                            &family_navigate,
                            edit,
                            Some(&media),
                            tags,
                            self.content_width(),
                        )
                    }
                    None => div()
                        .flex_1()
                        .p_8()
                        .text_color(rgb(theme::MUTED))
                        .child(tr("No family."))
                        .into_any_element(),
                },
                Section::Tree => self.tree_view.clone().into_any_element(),
                _ => match &self.sheet {
                    Some(sheet) => {
                        let person = sheet.card.handle.clone();
                        let edit_event = |event: Option<Handle>| -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.edit_event_of(&person, event.clone(), window, cx)
                            }))
                        };
                        let edit_person = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.edit_person(Some(person.clone()), window, cx)
                            }))
                        };
                        let edit_family = |what: FamilyEdit| -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                match &what {
                                    FamilyEdit::Family(h) => {
                                        this.edit_family(Some(h.clone()), window, cx)
                                    }
                                    FamilyEdit::Event(h, event) => {
                                        this.edit_family_event(h, event, window, cx)
                                    }
                                    FamilyEdit::Parents => {
                                        this.add_parents(&person, window, cx);
                                    }
                                    FamilyEdit::Spouse => {
                                        this.add_spouse(&person, window, cx);
                                    }
                                    FamilyEdit::Reorder => this.reorder(&person, window, cx),
                                }
                            }))
                        };
                        let merge_person = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.merge_with(PickerKind::Person, &person, window, cx)
                            }))
                        };
                        let add_media = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.add_person_media(&person, window, cx)
                            }))
                        };
                        let association = |index: Option<usize>| -> Navigate {
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                if this.sheet_add_open {
                                    let mut offset = this.sheet_scroll.offset();
                                    offset.y += this.sheet_scroll.bounds().top()
                                        - this.sheet_associations.get().top();
                                    this.sheet_scroll.set_offset(offset);
                                }
                                this.close_sheet_menus();
                                this.open_association_form(index, window, cx)
                            }))
                        };
                        let delete = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.ask_delete_person(person.clone(), window, cx)
                            }))
                        };
                        let set_home = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, _, cx| {
                                this.close_sheet_menus();
                                this.set_home_person(&person, cx)
                            }))
                        };
                        let name = |index: Option<usize>| -> Navigate {
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.open_name_form(index, window, cx)
                            }))
                        };
                        let toggle_add = || -> Navigate {
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                let open = !this.sheet_add_open;
                                this.close_sheet_menus();
                                this.sheet_add_open = open;
                                cx.notify();
                            }))
                        };
                        let close_add = || -> MouseDownOut {
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                this.sheet_add_open = false;
                                cx.notify();
                            }))
                        };
                        let edit = SheetEdit {
                            event: &edit_event,
                            person: &edit_person,
                            family: &edit_family,
                            merge: &merge_person,
                            set_home: &set_home,
                            delete: &delete,
                            add_media: &add_media,
                            association: &association,
                            name: &name,
                            add_open: self.sheet_add_open,
                            toggle_add: &toggle_add,
                            close_add: &close_add,
                        };
                        let in_tree = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, _, cx| {
                                this.close_sheet_menus();
                                this.select(&person, cx);
                                this.set_section(Section::Tree, cx);
                            }))
                        };
                        let reports = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, _, cx| {
                                this.close_sheet_menus();
                                this.select(&person, cx);
                                this.set_section(Section::Reports, cx);
                                this.reports.update(cx, |view, cx| view.show_overview(cx));
                            }))
                        };
                        let relationship = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.open_relationship(&person, window, cx)
                            }))
                        };
                        let search = |event: Option<Handle>| -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.open_web_search(&person, event.as_deref(), window, cx)
                            }))
                        };
                        let toggle_more = || -> Navigate {
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                let open = !this.sheet_more_open;
                                this.close_sheet_menus();
                                this.sheet_more_open = open;
                                cx.notify();
                            }))
                        };
                        let more = self.sheet_more_open.then(|| -> MouseDownOut {
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                this.sheet_more_open = false;
                                cx.notify();
                            }))
                        });
                        let writable =
                            self.tree.as_ref().is_some_and(|t| !t.readonly) && locked.is_none();
                        let todo_act = |what: Do, item: &Item| -> Option<Navigate> {
                            if !writable && what != Do::Search {
                                return None;
                            }
                            let (person, item) = (person.clone(), item.clone());
                            Some(Box::new(cx.listener(
                                move |this: &mut Self, _, window, cx| {
                                    this.todo_do(what, &person, &item, window, cx)
                                },
                            )))
                        };
                        let todo_add = writable.then(|| -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.new_search(&person, window, cx)
                            }))
                        });
                        let toggle_todo: Navigate = Box::new(
                            cx.listener(|this: &mut Self, _, _, cx| this.toggle_sheet_todo(cx)),
                        );
                        let toggle_family: Navigate =
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                this.sheet_with_family = !this.sheet_with_family;
                                cx.notify();
                            }));
                        let toggle_history: Navigate =
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                this.set_sheet_with_history(!this.sheet_with_history, cx);
                            }));
                        let open_history = |id: String| -> Navigate {
                            Box::new(cx.listener(move |this: &mut Self, _, _, cx| {
                                this.history_open =
                                    (this.history_open.as_deref() != Some(&id)).then(|| id.clone());
                                cx.notify();
                            }))
                        };
                        let hide_history = |id: String| -> Navigate {
                            Box::new(cx.listener(move |this: &mut Self, _, _, cx| {
                                this.hide_history(&id, cx);
                            }))
                        };
                        let search_history = |again: bool| -> Navigate {
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.search_history(again, window, cx);
                            }))
                        };
                        let stop_history = || -> Navigate {
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                this.stop_history(cx);
                            }))
                        };
                        let history_searching = self
                            .history_job
                            .as_ref()
                            .map(|job| (job.progress(), job.stopping()));
                        let paths = self.tree.as_ref().map(|t| MediaPaths::of(&t.db));
                        let thumb = |line: &sheet::MediaLine| {
                            document::sheet_thumb(paths.as_ref()?, &self.thumbs, line)
                        };
                        let open = Self::media_open(|i| sheet.viewer(i), Some(person.clone()), cx);
                        let media = MediaNav {
                            thumb: &thumb,
                            open: &open,
                        };
                        let tags = self.tag_marks(TagOwner::Person(sheet.card.handle.clone()), cx);
                        sheet_view::render(
                            sheet,
                            &navigate,
                            &family_navigate,
                            writable.then_some(&edit),
                            Some(&media),
                            SheetFrame {
                                in_tree: &in_tree,
                                reports: &reports,
                                relationship: &relationship,
                                search: sheet.searchable.then_some(&search),
                                toggle_more: &toggle_more,
                                more,
                                locked: locked.is_some(),
                                todo: TodoFrame {
                                    open: self.sheet_todo_open,
                                    toggle: toggle_todo,
                                    act: &todo_act,
                                    add: todo_add,
                                },
                                with_family: self.sheet_with_family,
                                toggle_family,
                                history: HistoryFrame {
                                    shown: self.sheet_with_history,
                                    toggle: toggle_history,
                                    data: self.sheet_history.as_ref(),
                                    open: self.history_open.as_deref(),
                                    open_line: &open_history,
                                    hide: &hide_history,
                                    search: &search_history,
                                    searching: history_searching,
                                    stop: &stop_history,
                                    error: self.history_error.clone(),
                                },
                                scroll: &self.sheet_scroll,
                                associations: &self.sheet_associations,
                                name_form,
                                tags,
                                association_form,
                                width: self.content_width(),
                                map: Some(self.person_map.clone().into_any_element()),
                            },
                        )
                    }
                    None if crate::ui::empty_state::is_empty_tree(self) => {
                        crate::ui::empty_state::render_empty_tree(self, cx)
                    }
                    None => div()
                        .flex_1()
                        .p_8()
                        .text_color(rgb(theme::MUTED))
                        .child(tr("No person is selected."))
                        .into_any_element(),
                },
            })
    }
}
