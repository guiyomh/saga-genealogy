//! What the window draws: the rail, the list, the map overlay and the page of the person.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::*;

use gpui::ExternalPaths;
use saga_calc::records::Act;

use crate::ui::click::DropFiles;

impl Workspace {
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

    /// The tree being opened on a background thread, if any.
    pub fn opening(&self) -> Option<&PathBuf> {
        self.opening.as_ref()
    }

    /// The status line's text.
    pub fn status(&self) -> &SharedString {
        &self.status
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
        let thumb = move |line: &crate::records::lines::MediaLine| {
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
                        let add_record = |event: Handle| -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.add_record(&person, &event, window, cx)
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
                        let add_portrait = || -> Navigate {
                            let person = person.clone();
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.close_sheet_menus();
                                this.ask_portrait(&person, window, cx)
                            }))
                        };
                        let drop_portrait = || -> DropFiles {
                            let person = person.clone();
                            Box::new(cx.listener(
                                move |this: &mut Self, files: &ExternalPaths, window, cx| {
                                    if let Some(file) = files.paths().first() {
                                        this.add_portrait(&person, file, window, cx);
                                    }
                                },
                            ))
                        };
                        let association = |index: Option<usize>| -> Navigate {
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                if this.sheet_add_open {
                                    let mut offset = this.sheet_scroll.offset();
                                    offset.y += this.sheet_scroll.bounds().top()
                                        - this.sheet_associations.get().top();
                                    this.sheet_scroll.set_offset(offset);
                                    this.sheet_pinned.clear_associations.set(true);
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
                        let is_record = |citation: Handle, act: Act, is: bool| -> Navigate {
                            Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                                this.set_is_record(&citation, act, is, window, cx)
                            }))
                        };
                        let edit = SheetEdit {
                            event: &edit_event,
                            record: &add_record,
                            is_record: &is_record,
                            person: &edit_person,
                            family: &edit_family,
                            merge: &merge_person,
                            set_home: &set_home,
                            delete: &delete,
                            add_media: &add_media,
                            add_portrait: &add_portrait,
                            drop_portrait: &drop_portrait,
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
                                this.new_task(&person, window, cx)
                            }))
                        });
                        let toggle_todo: Navigate = Box::new(
                            cx.listener(|this: &mut Self, _, _, cx| this.toggle_sheet_todo(cx)),
                        );
                        let toggle_tasks_done: Navigate =
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                this.toggle_sheet_tasks_done(cx)
                            }));
                        let toggle_names: Navigate =
                            Box::new(cx.listener(|this: &mut Self, _, _, cx| {
                                this.sheet_names_open = !this.sheet_names_open;
                                cx.notify();
                            }));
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
                        let thumb = |line: &crate::records::lines::MediaLine| {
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
                                    done_shown: self.sheet_tasks_done,
                                    toggle_done: toggle_tasks_done,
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
                                pinned: &self.sheet_pinned,
                                names: NamesFrame {
                                    form: name_form,
                                    open: self.sheet_names_open,
                                    toggle: toggle_names,
                                },
                                tags,
                                association_form,
                                width: self.content_width(),
                                map: Some(self.person_map.clone().into_any_element()),
                            },
                        )
                    }
                    None if crate::shell::empty_tree::is_empty_tree(self) => {
                        crate::shell::empty_tree::render_empty_tree(self, cx)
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
