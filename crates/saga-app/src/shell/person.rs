//! The window's page of a person: the pages put aside, the names, associations and tags edited on the sheet.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::shell::open_editor::Saved;

impl Workspace {
    /// Open the page that edits a person of the tree, or a new one (`EditPerson`).
    pub fn edit_person(
        &mut self,
        person: Option<Handle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let object = match &person {
            Some(handle) => self
                .tree
                .as_ref()
                .and_then(|t| t.db.get_person_from_handle(handle).ok()),
            None => {
                // A new person put aside comes back, as the draft of a person of the tree does.
                let key = EditorKey::Person(None);
                if let Some(draft) = self.drafts.get(&key).cloned() {
                    return self.show_editor(key, draft, cx);
                }
                Some(edit::empty_person())
            }
        };
        if let Some(object) = object {
            self.open_person(object, Return::None, window, cx);
        }
    }

    /// Edit an event of a person from their sheet: on the page of the person for one the page shows (birth, baptism, death, burial), in the event editor for the others.
    pub fn edit_event_of(
        &mut self,
        person: &Handle,
        event: Option<Handle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let block = event
            .as_ref()
            .zip(self.tree.as_ref())
            .and_then(|(event, t)| {
                let object = t.db.get_person_from_handle(person).ok()?;
                crate::person::person_editor::block_of(&t.db, &object, event)
            });
        let Some(block) = block else {
            return self.edit_event(EventTarget::Person(person.clone()), event, window, cx);
        };
        self.edit_person(Some(person.clone()), window, cx);
        if let Some(OpenEditor::Person(editor)) = self.editor().cloned() {
            editor.update(cx, |e, cx| {
                e.go_to(crate::person::person_editor::section_of(block), cx)
            });
        }
    }

    /// The number of pages among the editors: a person or a union, which takes the place of what is shown, and over a union the new person made for it.
    pub(super) fn page_count(&self) -> usize {
        let mut editors = self.editors.iter();
        match editors.next() {
            Some((_, OpenEditor::Person(_) | OpenEditor::Family(_), Return::None)) => {}
            _ => return 0,
        }
        match editors.next() {
            Some((_, OpenEditor::Person(_), Return::Slot(..))) => 2,
            _ => 1,
        }
    }

    /// Something else is shown in place of the pages: the first one is kept as a draft, with the new person over it.
    pub(super) fn put_page_aside(&mut self, cx: &mut Context<Self>) {
        let pages = self.page_count();
        if pages > 0 {
            self.editors.truncate(pages);
            if self
                .editors
                .iter()
                .any(|(_, editor, _)| self.data_has_changed(editor, cx))
            {
                self.tell_not_saved(cx);
            }
            if pages == 2
                && let Some(over) = self.editors.pop()
            {
                self.drafts_over.insert(self.editors[0].0.clone(), over);
            }
            self.close_editor(true, cx);
        }
    }

    /// The keyboard goes to the page shown, for Escape and ⌘↵.
    pub(super) fn focus_page(&self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = match self.editor() {
            Some(OpenEditor::Person(e)) => e.read(cx).focus.clone(),
            Some(OpenEditor::Family(e)) => e.read(cx).focus.clone(),
            _ => return,
        };
        window.focus(&focus, cx);
    }

    /// What the link of a page says: where it goes back.
    pub(super) fn back_label(&self) -> String {
        if self.section == Section::Person {
            tr("‹ Back to the sheet")
        } else {
            tr("‹ Back")
        }
    }

    /// Open the person editor on `person`, new (a guessed father, mother or child) or of the tree.
    pub(super) fn open_person(
        &mut self,
        person: saga_model::person::Person,
        back: Return,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let key = EditorKey::Person(person.handle.clone());
        if !self.hold_for(&key, window, cx) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        if person.handle.is_some()
            && matches!(back, Return::None)
            && let Some(draft) = self.drafts.get(&key).cloned()
        {
            self.show_editor(key, draft, cx);
            return self.focus_page(window, cx);
        }
        let title = if person.handle.is_some() {
            tr("Edit %s").replace("%s", &full_name(&person))
        } else {
            tr("New Person")
        };
        let db = &tree.db;
        let people = people_choices(tree);
        let another =
            person.handle.is_none() && matches!(back, Return::None | Return::Slot(_, Slot::Child));
        let back_label = match &back {
            Return::Slot(..) => tr("‹ Back to the union"),
            _ if person.handle.is_some() => self.back_label(),
            _ => tr("‹ Back"),
        };
        let pictures = (Self::open_tree(cx), self.thumbs.clone());
        let entity = cx.new(|cx| {
            let mut editor = PersonEditor::new(db, person, people, title, pictures, window, cx);
            editor.another = another;
            editor.back = back_label;
            // Escape and ⌘↵ reach the page as soon as it opens.
            window.focus(&editor.focus, cx);
            editor
        });
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| {
                this.person_editor_event(editor, *event, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &OpenEvent, window, cx| {
                if let Some(handle) = editor.read(cx).handle() {
                    let back = Return::PersonEvents(editor.clone());
                    this.open_event(
                        EventTarget::Person(handle),
                        event.0.clone(),
                        back,
                        window,
                        cx,
                    );
                }
            },
        )
        .detach();
        self.follow_images(&entity, window, cx);
        self.follow_portrait(&entity, window, cx);
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, note: &OpenNote, window, cx| {
                let object = this
                    .tree
                    .as_ref()
                    .and_then(|t| t.db.get_note_from_handle(&note.0).ok());
                if let Some(object) = object {
                    this.open_record(
                        Record::Note(object),
                        Return::Notes(editor.clone()),
                        window,
                        cx,
                    );
                }
            },
        )
        .detach();
        self.push_editor(key, OpenEditor::Person(entity), back, cx);
    }

    fn person_editor_event(
        &mut self,
        editor: &Entity<PersonEditor>,
        event: EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let another = match event {
            EditorEvent::Cancel | EditorEvent::Dismiss => {
                return self.leave_editor(event, window, cx);
            }
            EditorEvent::Save { another } => another,
        };
        self.start_save(&OpenEditor::Person(editor.clone()), cx);
        let Some(tree) = &self.tree else {
            return;
        };
        if let Some((block, title, text)) = editor.read(cx).unfinished_block(cx) {
            return editor.update(cx, |e, cx| {
                e.set_error(title, text, cx);
                e.go_to(crate::person::person_editor::section_of(block), cx);
            });
        }
        let mut person = editor.read(cx).person(cx);
        if let Err(error) = edit::check_person(&tree.db, &mut person) {
            return self.refused(&OpenEditor::Person(editor.clone()), error, window, cx);
        }
        if edit::needs_gender_dialog(&person) {
            let (title, text, buttons) = edit::gender_dialog();
            let labels: Vec<&str> = buttons.iter().map(|(l, _)| l.as_str()).collect();
            let answer = window.prompt(PromptLevel::Info, &title, Some(&text), &labels, cx);
            let genders: Vec<Gender> = buttons.iter().map(|(_, g)| *g).collect();
            let editor = editor.clone();
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(index) = answer.await {
                    let _ = this.update_in(cx, |this, window, cx| {
                        editor.update(cx, |e, cx| e.set_gender(genders[index], cx));
                        this.save_person_now(&editor, another, window, cx);
                    });
                }
            })
            .detach();
            return;
        }
        self.save_person_now(editor, another, window, cx);
    }

    /// Save everything the person editor holds, in one transaction.
    pub fn save_person_now(
        &mut self,
        editor: &Entity<PersonEditor>,
        another: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        editor.update(cx, |editor, _| editor.refresh_media(&tree.db));
        let form = editor.read(cx).form(cx);
        let (handle, result) = saga_usecases::person_form::save(&mut tree.db, form);
        if let Err(error) = result {
            return self.refused(&OpenEditor::Person(editor.clone()), error, window, cx);
        }
        let Some(handle) = handle else {
            return;
        };
        let back = self.editor_saved(Saved::Person(handle.clone()), window, cx);
        if !self.saved(result, window, cx) {
            return;
        }
        match back {
            Return::None => {
                self.select(&handle, cx);
                if another {
                    self.edit_person(None, window, cx);
                }
            }
            Return::Slot(family, Slot::Child) if another => {
                self.new_family_member(&family, Slot::Child, window, cx);
            }
            _ => {}
        }
    }

    /// The sheet's name form, drawn in place of the name it edits (D1): the type, the given name, the surname, the date; Delete for an alternate name, Cancel, Save.
    pub(super) fn render_name_form(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<(Option<usize>, AnyElement)> {
        use crate::ui::form::{button, chip, label};
        use saga_model::sagatype::SagaType;
        let form = self.name_form.as_ref()?;
        let mut kinds = div().flex().flex_wrap().items_center().gap_2();
        for code in crate::person::name_form::TYPES {
            kinds = kinds.child(
                chip(
                    format!("name-kind-{code}"),
                    saga_model::nametype::NameType::from_value(code).to_string(),
                    form.kind == Some(code),
                )
                .debug_selector(move || format!("name-kind-{code}"))
                .on_click(
                    cx.listener(move |this, _, _, cx| this.set_name_form_kind(Some(code), cx)),
                ),
            );
        }
        kinds = kinds.child(
            chip("name-kind-custom", tr("Other"), form.kind.is_none())
                .on_click(cx.listener(|this, _, _, cx| this.set_name_form_kind(None, cx))),
        );
        if form.kind.is_none() {
            kinds = kinds.child(div().w(px(200.)).child(Input::new(&form.custom)));
        }
        let field = |title: String, state: &Entity<InputState>| {
            div()
                .flex_1()
                .min_w(px(140.))
                .flex()
                .flex_col()
                .gap_1()
                .child(label(title))
                .child(Input::new(state))
        };
        let removable = form.index.is_some_and(|i| i > 0);
        let element = div()
            .id("name-form")
            .debug_selector(|| "name-form".to_owned())
            .flex()
            .flex_col()
            .gap_3()
            .my_1()
            .p_4()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .shadow_md()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label(crate::i18n::gramps("Type")))
                    .child(kinds),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(field(tr("Given name"), &form.given))
                    .child(field(tr("Surname"), &form.surname)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label(crate::i18n::gramps("Date")))
                    .child(form.date.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(removable, |d| {
                        d.child(
                            button("name-form-delete", tr("Delete"), false)
                                .text_color(rgb(0xb42318))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_name_form(true, window, cx)
                                })),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        button("name-form-cancel", tr("Cancel"), false)
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_name_form(cx))),
                    )
                    .child(button("name-form-save", tr("Save"), true).on_click(
                        cx.listener(|this, _, window, cx| this.save_name_form(false, window, cx)),
                    )),
            )
            .into_any_element();
        Some((form.index, element))
    }

    /// The sheet's association form, drawn in place of the association it edits (D1): the relation, the person chosen by a search; Delete for an association of the tree, Cancel, Save.
    pub(super) fn render_association_form(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<(Option<usize>, AnyElement)> {
        use crate::records::editor::choices::matches;
        use crate::ui::form::{button, label};
        let form = self.association_form.as_ref()?;
        let query = crate::ui::form::value(&form.query, cx);
        let mut choices = div().flex().flex_col();
        for (i, (handle, name)) in matches(&form.people, &query, 6).into_iter().enumerate() {
            let choice = (handle.clone(), name.clone());
            choices = choices.child(
                div()
                    .id(("association-person", i))
                    .debug_selector(move || format!("association-person-{i}"))
                    .role(Role::ListBoxOption)
                    .aria_label(name.clone())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_association_person(Some(choice.clone()), window, cx)
                    }))
                    .child(name.clone()),
            );
        }
        let element = div()
            .id("association-form")
            .debug_selector(|| "association-form".to_owned())
            .flex()
            .flex_col()
            .gap_3()
            .my_1()
            .p_4()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .shadow_md()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label(tr("Association")))
                    .child(Input::new(&form.relation)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label(crate::i18n::gramps("Person")))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(if form.person.is_some() {
                                theme::INK
                            } else {
                                theme::MUTED
                            }))
                            .child(
                                form.person
                                    .as_ref()
                                    .map_or_else(|| tr("No person selected"), |(_, n)| n.clone()),
                            ),
                    )
                    .child(Input::new(&form.query))
                    .child(choices),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(form.index.is_some(), |d| {
                        d.child(
                            button("association-form-delete", tr("Delete"), false)
                                .text_color(rgb(0xb42318))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_association_form(true, window, cx)
                                })),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        button("association-form-cancel", tr("Cancel"), false).on_click(
                            cx.listener(|this, _, _, cx| this.cancel_association_form(cx)),
                        ),
                    )
                    .child(button("association-form-save", tr("Save"), true).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.save_association_form(false, window, cx)
                        }),
                    )),
            )
            .into_any_element();
        Some((form.index, element))
    }

    /// Open the sheet's association form on an association of the selected person (by index in their list), or on a new one.
    pub fn open_association_form(
        &mut self,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let held = self.selected.clone().into_iter().collect();
        if !self.hold(held, window, cx) {
            return;
        }
        let Some(person) = self.selected_person() else {
            return;
        };
        let Some(tree) = &self.tree else {
            return;
        };
        let db = &tree.db;
        let form =
            crate::person::association_form::AssociationForm::new(db, &person, index, window, cx);
        cx.observe(&form.query, |_, _, cx| cx.notify()).detach();
        self.association_form = Some(form);
        cx.notify();
    }

    pub fn association_form(&self) -> Option<&crate::person::association_form::AssociationForm> {
        self.association_form.as_ref()
    }

    /// Type in the association form's person search.
    pub fn set_association_query(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = &self.association_form {
            form.query
                .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        }
        cx.notify();
    }

    /// Choose the person of the association form.
    pub fn set_association_person(
        &mut self,
        person: Option<(Handle, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = &mut self.association_form {
            form.person = person;
            form.query
                .update(cx, |s, cx| s.set_value(String::new(), window, cx));
        }
        cx.notify();
    }

    /// Close the association form without saving.
    pub fn cancel_association_form(&mut self, cx: &mut Context<Self>) {
        self.association_form = None;
        cx.notify();
    }

    /// Save the association form into the person, in one undoable transaction ("Edit Person"), or remove its association when `remove` is set.
    pub fn save_association_form(
        &mut self,
        remove: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = &self.association_form else {
            return;
        };
        let Some(mut person) = self.selected_person() else {
            return;
        };
        if remove {
            match form.index {
                Some(index) if crate::person::association_form::remove(&mut person, index) => {}
                _ => return,
            }
        } else if let Err(error) = form.apply(&mut person, cx) {
            // `EditPersonRef.save`: no person, an error and the form stays open.
            self.saved(Err(error), window, cx);
            return;
        }
        let Some(tree) = &mut self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let result = edit::save_person(&mut tree.db, &mut person);
        if self.saved(result, window, cx) {
            self.association_form = None;
            if let Some(handle) = person.handle.clone() {
                self.show(&handle, cx);
            }
        }
    }

    /// "+ Document" of the sheet: the platform's file dialog, then the files in the person's gallery.
    pub fn add_person_media(&mut self, person: &str, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(SharedString::from(tr("Add"))),
        });
        let person = person.to_owned();
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.add_person_files(&person, &paths, window, cx)
                });
            }
        })
        .detach();
    }

    /// Add files to a person's gallery, in one undoable transaction, then show the person again.
    pub fn add_person_files(
        &mut self,
        person: &str,
        files: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tree.as_ref().is_none_or(|t| t.readonly) {
            return;
        }
        let person = person.to_owned();
        self.with_files(
            files.to_vec(),
            None,
            window,
            cx,
            move |this, files, window, cx| {
                let Some(tree) = &mut this.tree else {
                    return;
                };
                let files: Vec<PathBuf> = files.into_iter().map(RecordFile::into_path).collect();
                let known = known_files(&tree.db, files.iter().map(PathBuf::as_path));
                let result = saga_usecases::media::add_person_files(&mut tree.db, &person, &files);
                if this.saved(result, window, cx) {
                    this.show(&person, cx);
                    this.say_reused(known, cx);
                }
            },
        );
    }

    /// Open the tag form on the person shown, or on the family shown.
    pub fn open_tag_form(&mut self, owner: TagOwner, window: &mut Window, cx: &mut Context<Self>) {
        let query = crate::ui::form::text_input(window, cx, "", crate::i18n::gramps("Tag"));
        cx.subscribe_in(
            &query,
            window,
            |this, state, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    let name = state.read(cx).value().to_string();
                    this.set_tag(&name, window, cx);
                }
            },
        )
        .detach();
        query.update(cx, |s, cx| s.focus(window, cx));
        self.tag_form = Some((owner, query));
        cx.notify();
    }

    /// Whose tags the open tag form sets.
    pub fn tag_form(&self) -> Option<&TagOwner> {
        self.tag_form.as_ref().map(|(owner, _)| owner)
    }

    pub fn close_tag_form(&mut self, cx: &mut Context<Self>) {
        self.tag_form = None;
        cx.notify();
    }

    /// Show again what bears the tags, after a change.
    fn refresh_tag_owner(&mut self, owner: &TagOwner, cx: &mut Context<Self>) {
        match owner {
            TagOwner::Person(handle) => {
                self.show(handle, cx);
            }
            TagOwner::Family(_) => self.refresh_section(cx),
        }
        cx.notify();
    }

    /// Set the tag of that name on what the form is open for, a new tag if the tree has none of that name; the form stays open for another.
    pub fn set_tag(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((owner, query)) = self.tag_form.clone() else {
            return;
        };
        let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) else {
            return;
        };
        let result = saga_usecases::tags::set(&mut tree.db, &owner, name);
        if self.saved(result, window, cx) {
            query.update(cx, |s, cx| s.set_value(String::new(), window, cx));
            self.refresh_tag_owner(&owner, cx);
        }
    }

    /// Take a tag off what the form is open for.
    pub fn take_tag_off(&mut self, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((owner, _)) = self.tag_form.clone() else {
            return;
        };
        let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) else {
            return;
        };
        let result = saga_usecases::tags::take_off(&mut tree.db, &owner, &tag.to_owned());
        if self.saved(result, window, cx) {
            self.refresh_tag_owner(&owner, cx);
        }
    }

    /// "+ Tag" and the tag form of `owner`, when the tree can be written: the tags it has, each taken off by its cross, the name typed, the tags of the tree that match, "Create the tag" for a new name, and "Close".
    pub(super) fn tag_marks(&self, owner: TagOwner, cx: &Context<Self>) -> TagMarks {
        use crate::records::editor::choices::matches;
        use crate::ui::form::{chip, link};
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return TagMarks::default();
        };
        let Some((_, query)) = self.tag_form.as_ref().filter(|(o, _)| *o == owner) else {
            let add: Navigate = Box::new(cx.listener(move |this: &mut Self, _, window, cx| {
                this.close_sheet_menus();
                this.open_tag_form(owner.clone(), window, cx)
            }));
            return TagMarks {
                add: Some(add),
                form: None,
            };
        };
        let mine = saga_usecases::tags::of(&tree.db, &owner);
        let all = saga_usecases::tags::all(&tree.db);
        let typed = query.read(cx).value().trim().to_owned();
        let mut chips = div().flex().flex_wrap().items_center().gap_2();
        for (i, (handle, name)) in mine.iter().enumerate() {
            let handle = handle.clone();
            let id = format!("tag-form-off-{i}");
            chips = chips.child(
                chip(id.clone(), format!("{name} ×"), true)
                    .role(Role::Button)
                    .aria_label(tr("Take off the tag “%s”").replace("%s", name))
                    .debug_selector(move || id.clone())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.take_tag_off(&handle, window, cx)
                    })),
            );
        }
        let mut found = div().flex().flex_wrap().items_center().gap_2();
        for (i, (_, name)) in matches(&all, &typed, 12)
            .into_iter()
            .filter(|(h, _)| !mine.iter().any(|(m, _)| m == h))
            .take(8)
            .enumerate()
        {
            let chosen = name.clone();
            let id = format!("tag-form-match-{i}");
            found = found.child(
                chip(id.clone(), name.clone(), false)
                    .role(Role::Button)
                    .debug_selector(move || id.clone())
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.set_tag(&chosen, window, cx)),
                    ),
            );
        }
        let exists = all
            .iter()
            .any(|(_, n)| n.to_lowercase() == typed.to_lowercase());
        let create = (!typed.is_empty() && !exists).then(|| {
            let name = typed.clone();
            link(
                "tag-form-create",
                tr("Create the tag “%s”").replace("%s", &typed),
            )
            .debug_selector(|| "tag-form-create".to_owned())
            .on_click(cx.listener(move |this, _, window, cx| this.set_tag(&name, window, cx)))
        });
        let form = div()
            .id("tag-form")
            .debug_selector(|| "tag-form".to_owned())
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .my_1()
            .p_3()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .shadow_md()
            .when(!mine.is_empty(), |d| d.child(chips))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(240.)).child(Input::new(query)))
                    .children(create)
                    .child(div().flex_1())
                    .child(
                        link("tag-form-close", tr("Close"))
                            .debug_selector(|| "tag-form-close".to_owned())
                            .on_click(cx.listener(|this, _, _, cx| this.close_tag_form(cx))),
                    ),
            )
            .child(found)
            .into_any_element();
        TagMarks {
            add: None,
            form: Some(form),
        }
    }

    /// Open the sheet's name form on a name of the selected person (by index, the primary name first), or on a new one.
    pub fn open_name_form(
        &mut self,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let held = self.selected.clone().into_iter().collect();
        if !self.hold(held, window, cx) {
            return;
        }
        let Some(person) = self.selected_person() else {
            return;
        };
        self.name_form = Some(crate::person::name_form::NameForm::new(
            &person, index, window, cx,
        ));
        cx.notify();
    }

    pub fn name_form(&self) -> Option<&crate::person::name_form::NameForm> {
        self.name_form.as_ref()
    }

    /// Close the name form without saving.
    pub fn cancel_name_form(&mut self, cx: &mut Context<Self>) {
        self.name_form = None;
        cx.notify();
    }

    /// Choose the type of the name form among the offered ones, or the custom one (`None`).
    pub fn set_name_form_kind(&mut self, kind: Option<i32>, cx: &mut Context<Self>) {
        if let Some(form) = &mut self.name_form {
            form.kind = kind;
            cx.notify();
        }
    }

    fn selected_person(&self) -> Option<saga_model::person::Person> {
        let tree = self.tree.as_ref()?;
        tree.db
            .get_person_from_handle(self.selected.as_deref()?)
            .ok()
    }

    /// Save the name form into the person, in one undoable transaction ("Edit Person"), or remove its name when `remove` is set.
    pub fn save_name_form(&mut self, remove: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.name_form else {
            return;
        };
        let Some(mut person) = self.selected_person() else {
            return;
        };
        if remove {
            match form.index {
                Some(index) if crate::person::name_form::remove(&mut person, index) => {}
                _ => return,
            }
        } else {
            form.apply(&mut person, cx);
        }
        let Some(tree) = &mut self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let result = edit::save_person(&mut tree.db, &mut person);
        // A refusal is shown by `saved`, and the form stays open.
        if self.saved(result, window, cx) {
            self.name_form = None;
            if let Some(handle) = person.handle.clone() {
                self.show(&handle, cx);
            }
        }
    }

    /// Show the refusal of a save in its editor.
    pub(super) fn refused(
        &mut self,
        editor: &OpenEditor,
        error: edit::SaveError,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match error {
            edit::SaveError::Dialog { title, text } => match editor {
                OpenEditor::Event(e) => e.update(cx, |e, cx| e.set_error(title, text, cx)),
                OpenEditor::Person(e) => e.update(cx, |e, cx| e.set_error(title, text, cx)),
                OpenEditor::Family(e) => e.update(cx, |e, cx| e.set_error(title, text, cx)),
                OpenEditor::Record(e) => e.update(cx, |e, cx| e.set_error(title, text, cx)),
                OpenEditor::Media(e) => e.update(cx, |e, cx| e.set_error(title, text, cx)),
                OpenEditor::Note(e) => e.update(cx, |e, cx| e.set_error(title, text, cx)),
                OpenEditor::Reorder(_) => {}
            },
            edit::SaveError::Db(error) => self.db_error(&error, window, cx),
        }
    }
}
