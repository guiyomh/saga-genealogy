//! The window's page of a union: opening one, adding parents, a spouse, a sibling or a child.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::shell::open_editor::Saved;

impl Workspace {
    /// Open the family editor on a family of the tree, or on a new one (`EditFamily`).
    pub fn edit_family(
        &mut self,
        family: Option<Handle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let object = match &family {
            Some(handle) => self
                .tree
                .as_ref()
                .and_then(|t| t.db.get_family_from_handle(handle).ok()),
            None => Some(saga_model::family::Family::default()),
        };
        if let Some(object) = object {
            self.open_family(object, window, cx);
        }
    }

    /// Open the page of a union on one of its events.
    pub(super) fn edit_family_event(
        &mut self,
        family: &Handle,
        event: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_family(Some(family.clone()), window, cx);
        if let Some(OpenEditor::Family(editor)) = self.editor().cloned() {
            editor.update(cx, |e, cx| {
                // The union is open, at the top of the page.
                if let Some(block) = e.block_of(event).filter(|b| *b != UNION) {
                    e.go_to(block + 1, cx);
                }
            });
        }
    }

    /// `RelationshipView.add_parents`: a new family with the person as its child.
    pub fn add_parents(
        &mut self,
        person: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<FamilyEditor>> {
        let editor = self.new_parents(person, window, cx);
        if editor.is_some() && !crate::settings::get_bool("preferences.family-warn") {
            self.warn_about_parents(window, cx);
        }
        editor
    }

    fn new_parents(
        &mut self,
        person: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<FamilyEditor>> {
        let mut family = saga_model::family::Family::default();
        let mut child_ref = saga_model::childref::ChildRef::new();
        child_ref.r#ref = Some(person.to_owned());
        family.add_child_ref(child_ref);
        self.open_family(family, window, cx)
    }

    /// `EditFamily.build_interface`'s message on a new family with a child and no parents, with `MessageHideDialog`'s "Do not show this dialog again" as a button. Gramps also greys the other fields until a parent is chosen; Saga does not, and says to choose the parents first.
    fn warn_about_parents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(
            PromptLevel::Info,
            &tr("Adding parents to a person"),
            Some(&tr(
                "It is possible to accidentally create multiple families with the same parents. To help avoid this problem, choose the parents before you fill in the other fields.",
            )),
            &[
                tr("Close").as_str(),
                tr("Do not show this dialog again").as_str(),
            ],
            cx,
        );
        cx.spawn(async move |_, _| {
            if let Ok(1) = answer.await {
                crate::settings::set("preferences.family-warn", true);
            }
        })
        .detach();
    }

    /// `RelationshipView.add_spouse`: a new family with the person as father, or as mother when not a man.
    pub fn add_spouse(
        &mut self,
        person: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<FamilyEditor>> {
        let gender = self
            .tree
            .as_ref()?
            .db
            .get_person_from_handle(person)
            .ok()?
            .gender;
        let mut family = saga_model::family::Family::default();
        if gender == saga_model::person::Person::MALE {
            family.set_father_handle(Some(person.to_owned()));
        } else {
            family.set_mother_handle(Some(person.to_owned()));
        }
        self.open_family(family, window, cx)
    }

    /// Add a father or mother to a person (the tree's menu): the family editor on the person's main parent family, or on a new one, with the person editor over it for the new parent.
    pub fn add_parent(
        &mut self,
        person: &str,
        slot: Slot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let main = self
            .tree
            .as_ref()
            .and_then(|t| t.db.get_person_from_handle(person).ok())
            .and_then(|p| p.get_main_parents_family_handle().cloned());
        let editor = match main {
            Some(family) => {
                self.edit_family(Some(family), window, cx);
                match self.editor() {
                    Some(OpenEditor::Family(e)) => Some(e.clone()),
                    _ => None,
                }
            }
            // The new parent's editor opens at once: no message.
            None => self.new_parents(person, window, cx),
        };
        if let Some(editor) = editor {
            self.new_family_member(&editor, slot, window, cx);
        }
    }

    /// Add a brother or sister to a person (the tree's menu): a new child of the person's main parent family, as the relationship view's "Add a new child to the family" of the parents does (`RelationshipView.add_child_to_fam`).
    pub fn add_sibling(&mut self, person: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(family) = self
            .tree
            .as_ref()
            .and_then(|t| t.db.get_person_from_handle(person).ok())
            .and_then(|p| p.get_main_parents_family_handle().cloned())
        else {
            return;
        };
        self.edit_family(Some(family), window, cx);
        if let Some(OpenEditor::Family(editor)) = self.editor().cloned() {
            self.new_family_member(&editor, Slot::Child, window, cx);
        }
    }

    /// Add a child to a person (the tree's menu): the family editor on the person's first family with a spouse, else on the first family, or on a new one with the person as parent, with the person editor over it for the new child.
    pub fn add_child(&mut self, person: &str, window: &mut Window, cx: &mut Context<Self>) {
        // The person's first family with a spouse, else the first family (a Saga choice: the menu has no family to name, as the relationship view's per-family buttons do).
        let first = self.tree.as_ref().and_then(|t| {
            let families =
                t.db.get_person_from_handle(person)
                    .ok()?
                    .get_family_handle_list()
                    .clone();
            let with_spouse = families.iter().find(|handle| {
                t.db.get_family_from_handle(handle).is_ok_and(|family| {
                    family.get_father_handle().is_some() && family.get_mother_handle().is_some()
                })
            });
            with_spouse.or(families.first()).cloned()
        });
        let editor = match first {
            Some(family) => {
                self.edit_family(Some(family), window, cx);
                match self.editor() {
                    Some(OpenEditor::Family(e)) => Some(e.clone()),
                    _ => None,
                }
            }
            None => self.add_spouse(person, window, cx),
        };
        if let Some(editor) = editor {
            self.new_family_member(&editor, Slot::Child, window, cx);
        }
    }

    fn open_family(
        &mut self,
        family: saga_model::family::Family,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<FamilyEditor>> {
        let tree = self.tree.as_ref()?;
        if tree.readonly {
            return None;
        }
        // The new family of someone: its draft comes back when it is asked for again.
        let seeds: Vec<&str> = [family.get_father_handle(), family.get_mother_handle()]
            .into_iter()
            .flatten()
            .chain(
                family
                    .get_child_ref_list()
                    .iter()
                    .filter_map(|r| r.r#ref.as_ref()),
            )
            .map(String::as_str)
            .collect();
        let new = family.handle.is_none();
        let key = match &family.handle {
            Some(handle) => EditorKey::Family(handle.clone()),
            None => EditorKey::NewFamily(seeds.iter().map(|&seed| seed.to_owned()).collect()),
        };
        if !self.hold_for(&key, window, cx) {
            return None;
        }
        let tree = self.tree.as_ref()?;
        if !(new && seeds.is_empty())
            && let Some(draft) = self.drafts.get(&key).cloned()
        {
            self.show_editor(key, draft.clone(), cx);
            self.focus_page(window, cx);
            return match draft {
                OpenEditor::Family(e) => Some(e),
                _ => None,
            };
        }
        let title = family_title(&tree.db, &family);
        let back = if new && seeds.is_empty() {
            tr("‹ Back")
        } else {
            self.back_label()
        };
        let another = new && seeds.is_empty();
        let people = people_choices(tree);
        let db = &tree.db;
        let entity = cx.new(|cx| {
            let mut editor = FamilyEditor::new(db, family, people, title, window, cx);
            editor.back = back;
            editor.another = another;
            window.focus(&editor.focus, cx);
            editor
        });
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| {
                this.family_editor_event(editor, *event, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &FamilyRequest, window, cx| {
                this.family_request(editor, request.clone(), window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &OpenEvent, window, cx| {
                if let Some(handle) = editor.read(cx).handle() {
                    let back = Return::FamilyEvents(editor.clone());
                    let target = EventTarget::Family(handle);
                    this.open_event(target, event.0.clone(), back, window, cx);
                }
            },
        )
        .detach();
        self.follow_images(&entity, window, cx);
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, note: &OpenNote, window, cx| {
                let object = this
                    .tree
                    .as_ref()
                    .and_then(|t| t.db.get_note_from_handle(&note.0).ok());
                if let Some(object) = object {
                    let back = Return::FamilyNotes(editor.clone());
                    this.open_record(Record::Note(object), back, window, cx);
                }
            },
        )
        .detach();
        self.show_editor(key, OpenEditor::Family(entity.clone()), cx);
        Some(entity)
    }

    /// Open the page of a new father, mother or child over that of the union, with the name Gramps guesses. One already open there, brought back with a draft, stays.
    pub fn new_family_member(
        &mut self,
        editor: &Entity<FamilyEditor>,
        slot: Slot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if self.page_count() == 2 {
            return;
        }
        let family = editor.read(cx).family(cx);
        let person = match slot {
            Slot::Father => edit::new_father(&tree.db, &family),
            Slot::Mother => edit::new_mother(&tree.db, &family),
            Slot::Child => edit::new_child(&tree.db, &family),
        };
        self.open_person(person, Return::Slot(editor.clone(), slot), window, cx);
    }

    fn family_request(
        &mut self,
        editor: &Entity<FamilyEditor>,
        request: FamilyRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match request {
            FamilyRequest::NewPerson(slot) => self.new_family_member(editor, slot, window, cx),
            FamilyRequest::Chosen(slot) => {
                let Some(tree) = &self.tree else {
                    return;
                };
                let db = &tree.db;
                editor.update(cx, |e, cx| {
                    e.refresh_members(db);
                    cx.notify();
                });
                if slot == Slot::Child {
                    return;
                }
                let family = editor.read(cx).family(cx);
                if let Some(warning) = edit::check_for_existing_family(
                    &tree.db,
                    family.get_father_handle(),
                    family.get_mother_handle(),
                    family.handle.as_ref(),
                    family.handle.is_none(),
                ) {
                    drop(window.prompt(
                        PromptLevel::Warning,
                        &warning.title,
                        Some(&warning.text),
                        &[tr("Close").as_str()],
                        cx,
                    ));
                }
            }
        }
    }

    fn family_editor_event(
        &mut self,
        editor: &Entity<FamilyEditor>,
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
        self.start_save(&OpenEditor::Family(editor.clone()), cx);
        let Some(tree) = &mut self.tree else {
            return;
        };
        if let Some((section, title, text)) = editor.read(cx).unfinished(cx) {
            return editor.update(cx, |e, cx| {
                e.set_error(title, text, cx);
                e.go_to(section, cx);
            });
        }
        let form = editor.read(cx).form(cx);
        let result = saga_usecases::family_form::save(&mut tree.db, form);
        if let Err(error) = result {
            return self.refused(&OpenEditor::Family(editor.clone()), error, window, cx);
        }
        self.editor_saved(Saved::Family, window, cx);
        if self.saved(result, window, cx) && another {
            self.edit_family(None, window, cx);
        }
    }
}
