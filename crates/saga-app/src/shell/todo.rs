//! What the window does for the "To do" screen and for the panel "To do" of the person sheet (`crate::todo`): the searches on other sites, the notes, the images, the transcriptions, the people of a record.

use super::*;

use crate::todo::dialog_view::{DialogEvent, PeopleDialog, SearchDialog};
use crate::todo::model::{Step as LevelStep, Subject, new_task};
use crate::todo::view::TodoEvent;
use saga_calc::records::Level;
use saga_calc::records::search::Owner;
use saga_model::eventbase::EventBase;

/// The dialog of a record to find, over the window.
#[derive(Clone)]
pub enum TodoDialog {
    Search(Entity<SearchDialog>),
    People(Entity<PeopleDialog>),
}

impl TodoDialog {
    pub(super) fn view(&self) -> gpui::AnyView {
        match self {
            TodoDialog::Search(view) => view.clone().into(),
            TodoDialog::People(view) => view.clone().into(),
        }
    }
}

fn target(owner: &Owner) -> EventTarget {
    match owner {
        Owner::Person(handle) => EventTarget::Person(handle.clone()),
        Owner::Family(handle) => EventTarget::Family(handle.clone()),
    }
}

impl Workspace {
    /// The "To do" screen.
    pub fn todo_view(&self) -> &Entity<TodoView> {
        &self.todo
    }

    /// The dialog of a record to find, when open.
    pub fn todo_dialog(&self) -> Option<&TodoDialog> {
        self.todo_dialog.as_ref()
    }

    pub(super) fn todo_event(
        &mut self,
        event: &TodoEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TodoEvent::Show(handle) => {
                self.select(handle, cx);
                self.set_section(Section::Person, cx);
            }
            TodoEvent::Do(what, person, item) => self.todo_do(*what, person, item, window, cx),
            TodoEvent::SetLevel(level) => self.set_record_level(*level, cx),
        }
    }

    /// Choose the level from which a record is complete, for everyone who has the tree.
    pub fn set_record_level(&mut self, level: Level, cx: &mut Context<Self>) {
        if self.only_at_host(cx) {
            return;
        }
        if let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) {
            saga_usecases::records::set_level(&mut tree.db, level);
            self.changed(None, cx);
        }
    }

    /// Fold or unfold the panel "To do" of the sheet, and remember it.
    pub fn toggle_sheet_todo(&mut self, cx: &mut Context<Self>) {
        self.sheet_todo_open = !self.sheet_todo_open;
        crate::settings::set_sheet_todo_open(self.sheet_todo_open);
        cx.notify();
    }

    /// What a click on a record of `person` does.
    pub fn todo_do(
        &mut self,
        what: Do,
        person: &str,
        item: &Item,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (what, &item.step) {
            (Do::Search, _) => self.open_web_search(person, item.event.as_deref(), window, cx),
            (Do::Note, _) => self.open_search_dialog(item.subject.clone(), window, cx),
            (Do::Delete, _) => {
                if let (Some(search), Some(tree)) = (&item.subject.known, self.writable_tree()) {
                    let result = saga_usecases::records::delete_search(&mut tree.db, &search.note);
                    self.saved(result, window, cx);
                }
            }
            (Do::Done, _) => {
                if let (Some(task), Some(tree)) = (&item.subject.known, self.writable_tree()) {
                    let result = saga_usecases::records::set_done(&mut tree.db, task, !task.done);
                    self.saved(result, window, cx);
                }
            }
            (Do::Skip, Some(step)) => {
                if let Some(tree) = self.writable_tree() {
                    let result = saga_usecases::records::set_not_needed(
                        &mut tree.db,
                        &step.citation,
                        step.level,
                        true,
                    );
                    self.saved(result, window, cx);
                }
            }
            (Do::Step, Some(step)) => self.reach(step, &item.subject, window, cx),
            (Do::Skip | Do::Step, None) => {}
        }
    }

    /// Show or hide the tasks that are done, on the sheet.
    pub fn toggle_sheet_tasks_done(&mut self, cx: &mut Context<Self>) {
        self.sheet_tasks_done = !self.sheet_tasks_done;
        cx.notify();
    }

    /// Say on the sheet whether a source of an event is its record.
    pub fn set_is_record(
        &mut self,
        event: &str,
        citation: &str,
        is: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(tree) = self.writable_tree() {
            let result = saga_usecases::records::set_is_record(&mut tree.db, event, citation, is);
            self.saved(result, window, cx);
        }
    }

    fn writable_tree(&mut self) -> Option<&mut Tree> {
        self.tree.as_mut().filter(|tree| !tree.readonly)
    }

    /// Bring a record to its next level: its image downloaded, or added by hand when no link gives it; the reading of its image; the people it names.
    fn reach(
        &mut self,
        step: &LevelStep,
        subject: &Subject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (step.level, &step.link) {
            (Level::Image, Some(link)) => {
                self.download_record_image(step.citation.clone(), link.clone(), window, cx)
            }
            (Level::Transcribed, _) => match self.record_media(step) {
                Some(media) => self.read_image(&media, Some(&step.citation), window, cx),
                None => self.open_object(ObjKey::Citation, &step.citation, window, cx),
            },
            (Level::Image | Level::Sourced, _) => {
                self.open_object(ObjKey::Citation, &step.citation, window, cx)
            }
            (Level::People, _) => self.open_people_dialog(step, subject, window, cx),
        }
    }

    /// The first image of a record: of its citation, else of its event.
    fn record_media(&self, step: &LevelStep) -> Option<Handle> {
        let db = &self.tree.as_ref()?.db;
        let citation = db.get_citation_from_handle(&step.citation).ok()?;
        if let Some((_, media)) = crate::media::record_image::preview(db, &citation) {
            return Some(media);
        }
        let event = db.get_event_from_handle(step.event.as_deref()?).ok()?;
        event.media_list.into_iter().find_map(|r| r.r#ref)
    }

    /// "+ Task" of the sheet: something to do about the person.
    pub fn new_task(&mut self, person: &str, window: &mut Window, cx: &mut Context<Self>) {
        let subject = self.tree.as_ref().and_then(|tree| {
            let person = tree.db.get_person_from_handle(person).ok()?;
            Some(new_task(&tree.db, &person))
        });
        if let Some(subject) = subject {
            self.open_search_dialog(subject, window, cx);
        }
    }

    fn open_search_dialog(
        &mut self,
        subject: Subject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.writable_tree().is_none() {
            return;
        }
        let owner = subject.owner.clone();
        let view = cx.new(|cx| SearchDialog::new(subject, window, cx));
        cx.subscribe_in(&view, window, move |this, _, event, window, cx| {
            this.dialog_event(event, (&owner, None), window, cx);
        })
        .detach();
        self.todo_dialog = Some(TodoDialog::Search(view));
        cx.notify();
    }

    fn open_people_dialog(
        &mut self,
        step: &LevelStep,
        subject: &Subject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let people = step
            .event
            .as_deref()
            .map(|event| self.people_of_event(event))
            .unwrap_or_default();
        let view = cx.new(|_| {
            PeopleDialog::new(
                step.citation.clone(),
                format!("{} · {}", subject.title, subject.who),
                people,
                step.event.is_some(),
            )
        });
        let (owner, event) = (subject.owner.clone(), step.event.clone());
        cx.subscribe_in(&view, window, move |this, _, message, window, cx| {
            this.dialog_event(message, (&owner, event.as_ref()), window, cx);
        })
        .detach();
        self.todo_dialog = Some(TodoDialog::People(view));
        cx.notify();
    }

    /// The people of an event, with their role: the couple of a family event first.
    fn people_of_event(&self, event: &str) -> Vec<(String, String)> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let db = &tree.db;
        let mut people = Vec::new();
        for family in saga_calc::utils_db::get_event_family_referents(event, db) {
            let Ok(family) = db.get_family_from_handle(&family) else {
                continue;
            };
            for spouse in [&family.father_handle, &family.mother_handle] {
                if let Some(spouse) = spouse
                    .as_ref()
                    .and_then(|h| db.get_person_from_handle(h).ok())
                {
                    people.push((full_name(&spouse), gramps("Family")));
                }
            }
        }
        for person in saga_calc::utils_db::get_event_person_referents(event, db) {
            let Ok(person) = db.get_person_from_handle(&person) else {
                continue;
            };
            let role = person
                .get_event_ref_list()
                .iter()
                .find(|r| r.r#ref.as_deref() == Some(event))
                .map(|r| r.get_role().to_string())
                .unwrap_or_default();
            people.push((full_name(&person), role));
        }
        people
    }

    fn dialog_event(
        &mut self,
        event: &DialogEvent,
        (owner, of): (&Owner, Option<&Handle>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = match event {
            DialogEvent::Close => None,
            DialogEvent::Save(known, entry) => self.writable_tree().map(|tree| {
                saga_usecases::records::save_search(&mut tree.db, known.as_deref(), entry)
            }),
            DialogEvent::People(citation, all) => self.writable_tree().map(|tree| {
                saga_usecases::records::set_people_identified(&mut tree.db, citation, *all)
            }),
            DialogEvent::AddPerson => {
                self.todo_dialog = None;
                self.edit_event(target(owner), of.cloned(), window, cx);
                None
            }
        };
        // A refusal leaves the dialog open, with what was typed.
        if result.is_none_or(|result| self.saved(result, window, cx)) {
            self.todo_dialog = None;
        }
        cx.notify();
    }
}
