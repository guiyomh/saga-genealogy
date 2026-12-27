//! Several computers editing one tree (`crate::collaboration`, a Saga addition, `port/notes.md`, M9): the changes made here go to the others, theirs are written here, and what someone is editing is held for them.
//!
//! The computer that shares the tree keeps the order: a guest's change is written there first, then on the guest's own copy. Both sides hear of their own changes through the watch of the database (`saga_db::changes`), so that every editor, dialog and tool goes through it.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{Context, EntityId, Window};
use saga_db::DbError;
use saga_db::changes::{Change, ObjectChange, Refused, Watch};
use saga_db::combine::{Conflict, Since};
use saga_db::dbconst::ALL_KEYS;
use saga_model::baseobj::Handle;
use saga_model::eventref::EventRef;
use saga_net::share::client::Visit;
use saga_net::share::server::{Host, Proposal};
use saga_net::share::{Lock, Refusal};
use serde_json::Value;

use crate::collaboration::{CollaborationDialog, Role};
use crate::editor_key::EditorKey;
use crate::i18n::tr;
use crate::merge_view::MergeModel;
use crate::shared_media::HostMedia;
use crate::shell::{OpenEditor, Workspace};

/// Without typing for so long, what an editor holds is free for the others; the typing stays.
const ASLEEP: Duration = Duration::from_secs(10 * 60);
/// How long a guest waits for the changes made just before a record was held.
const CATCH_UP: Duration = Duration::from_secs(2);

/// What someone else changed under an open editor.
#[derive(Debug, Default)]
struct Stale {
    /// The records of the editor.
    records: BTreeSet<Handle>,
    since: Since,
    /// Who changed it last, when it is known.
    by: Option<String>,
}

/// The same things changed by two people: which ones to keep.
#[derive(Debug, Clone)]
pub struct Choice {
    editor: OpenEditor,
    pub by: Option<String>,
    /// Each with whether the other one's is kept.
    pub conflicts: Vec<(Conflict, bool)>,
}

/// What this window holds for its editors.
#[derive(Debug, Default)]
pub(crate) struct Holding {
    /// What the server holds for this computer.
    held: BTreeSet<Handle>,
    /// The editors showing what someone else changed since they opened: saving them combines the two.
    stale: HashMap<EntityId, Stale>,
    /// The editor being saved, and what it showed.
    saving: Option<(OpenEditor, String)>,
    /// What the user has to choose before the editor is saved.
    pub(crate) choice: Option<Choice>,
    /// What the editors show, at the last look, and since when.
    typed: Vec<String>,
    active: Option<Instant>,
    /// Nobody typed for [`ASLEEP`].
    asleep: bool,
    /// The looks to let pass before asking again for what was refused.
    pause: usize,
}

impl Holding {
    /// The connection is lost: the server holds nothing more.
    pub(crate) fn lost(&mut self) {
        self.held.clear();
    }

    /// Forget what is known of the editors closed.
    pub(crate) fn keep_only(&mut self, editors: &HashSet<EntityId>) {
        self.stale.retain(|id, _| editors.contains(id));
        if self
            .saving
            .as_ref()
            .is_some_and(|(e, _)| !editors.contains(&e.id()))
        {
            self.saving = None;
        }
    }
}

/// Why something is refused, for the user.
pub(crate) fn refusal_text(refusal: &Refusal) -> String {
    match refusal {
        Refusal::Locked(name) => {
            tr("%s is editing this record. You can change it as soon as they have finished.")
                .replace("%s", name)
        }
        Refusal::Changed => {
            tr("Someone has just changed this record. Close it, then open it again.")
        }
        Refusal::ReadOnly => tr("You can read this tree, not change it."),
        Refusal::Media => {
            tr("For now, media files can only be added on the computer that shares the tree.")
        }
        Refusal::Busy => tr("The computer that shares the tree is busy. Try again in a moment."),
        Refusal::Cut => tr(
            "The connection is lost. What you typed stays here: save it when the connection is back.",
        ),
        Refusal::Revoked => tr("You are not invited to this tree any more. Ask for a new code."),
    }
}

fn handles(change: &Change) -> Vec<Handle> {
    change.objects.iter().map(|o| o.handle.clone()).collect()
}

/// A change for those who only have to write it: without what was there before.
fn told(change: &Change) -> Value {
    let mut value = change.to_json();
    for object in value["objects"].as_array_mut().into_iter().flatten() {
        object["old"] = Value::Null;
    }
    value
}

/// The changes made on the computer that shares the tree.
#[derive(Debug)]
struct HostWatch(Arc<Host>, Arc<HostMedia>);

impl Watch for HostWatch {
    fn ask(&mut self, change: &Change) -> Result<(), Refused> {
        let answer = self.0.start_change(None, handles(change));
        answer.map_err(|refusal| Refused(refusal_text(&refusal)))
    }

    fn done(&mut self, change: &Change, written: bool) {
        if written {
            self.1.written(change);
        }
        self.0.end_change(
            None,
            (written && !change.batch).then(|| told(change)).as_ref(),
        );
        if written && change.batch {
            self.0.changed();
        }
    }
}

/// What a guest's watch and window both know.
#[derive(Debug, Default)]
pub(crate) struct Link {
    /// The connection is lost.
    pub(crate) cut: bool,
    /// The numbers of the changes made here, already written on the copy.
    pub(crate) own: BTreeSet<u64>,
    /// The change sent when the connection was lost: whether it was written is known when it is back.
    unanswered: Option<Change>,
}

/// The changes made by a guest.
#[derive(Debug)]
struct GuestWatch {
    visit: Rc<Visit>,
    link: Rc<RefCell<Link>>,
    /// The change allowed last.
    number: u64,
}

impl Watch for GuestWatch {
    fn ask(&mut self, change: &Change) -> Result<(), Refused> {
        if change.batch {
            return Err(Refused(tr(
                "This changes the whole tree: it can only be done on the computer that shares it.",
            )));
        }
        let cut = self.link.borrow().cut;
        let answer = if cut {
            Err(Refusal::Cut)
        } else {
            self.visit.change(&change.to_json())
        };
        let mut link = self.link.borrow_mut();
        if answer == Err(Refusal::Cut) && !link.cut {
            link.unanswered = Some(change.clone());
        }
        self.number = answer.map_err(|refusal| Refused(refusal_text(&refusal)))?;
        link.own.insert(self.number);
        Ok(())
    }

    fn done(&mut self, _: &Change, written: bool) {
        if !written {
            // It is told to everyone, this computer too: it is then written as someone else's.
            self.link.borrow_mut().own.remove(&self.number);
        }
    }
}

impl Workspace {
    /// Hear of the changes made to the open tree while it is shared.
    pub(crate) fn watch_tree(&mut self) {
        let watch: Option<Box<dyn Watch>> = match &self.collaboration.role {
            Role::Alone => None,
            Role::Host(sharing) => Some(Box::new(HostWatch(
                Arc::clone(&sharing.host),
                Arc::clone(&sharing.media),
            ))),
            Role::Guest(visit) => Some(Box::new(GuestWatch {
                visit: Rc::clone(&visit.visit),
                link: Rc::clone(&visit.link),
                number: 0,
            })),
        };
        if let Some(tree) = &mut self.tree {
            tree.db.set_watch(watch);
        }
    }

    /// The tree shared here is open again, after an import: the guests read it whole.
    pub(crate) fn share_again(&mut self) {
        if let Role::Host(sharing) = &self.collaboration.role {
            sharing.host.changed();
            self.watch_tree();
        }
    }

    /// Write what a guest changed, if nothing forbids it, and tell everyone.
    pub(crate) fn write_proposal(&mut self, proposal: &Proposal, cx: &mut Context<Self>) {
        if !proposal.take() {
            return;
        }
        let Some(host) = self.collaboration.sharing().cloned() else {
            return;
        };
        let change = Change::from_json(&proposal.change);
        // During an import the tree is closed.
        let (Some(change), true) = (change, self.tree.is_some()) else {
            return proposal.answer(Err(Refusal::Busy));
        };
        if let Role::Host(sharing) = &self.collaboration.role
            && !sharing.media.allows(&change)
        {
            return proposal.answer(Err(Refusal::Media));
        }
        let by = Some(proposal.guest.as_str());
        if let Err(refusal) = host.start_change(by, handles(&change)) {
            return proposal.answer(Err(refusal));
        }
        self.mark_stale(&change, &proposal.name);
        let Some(tree) = &mut self.tree else {
            return;
        };
        match tree.db.apply(&change, true) {
            Ok(_) => {
                let number = host.end_change(by, Some(&told(&change)));
                proposal.answer(Ok(number));
                self.changed_by(&proposal.name, &[change], cx);
            }
            Err(error) => {
                host.end_change(by, None);
                log::info!("the change of a guest is refused: {error}");
                proposal.answer(Err(match error {
                    DbError::Changed => Refusal::Changed,
                    _ => Refusal::Busy,
                }));
            }
        }
    }

    /// Changes of someone else have just been written: show them.
    fn changed_by(&mut self, name: &str, changes: &[Change], cx: &mut Context<Self>) {
        self.changed(None, cx);
        if let Some(last) = changes.last().filter(|_| !name.is_empty()) {
            let text = tr("%(name)s has just changed the tree: %(what)s")
                .replace("%(name)s", name)
                .replace("%(what)s", &last.message);
            self.toast(text, cx);
        }
    }

    /// Write on the copy of the visited tree what others changed, in the order given.
    pub(crate) fn write_changes(
        &mut self,
        name: &str,
        changes: Vec<Change>,
        cx: &mut Context<Self>,
    ) {
        let mut written = Vec::new();
        for change in changes {
            self.mark_stale(&change, name);
            let Some(tree) = &mut self.tree else {
                return;
            };
            match tree.db.apply(&change, false) {
                Ok(true) => {
                    if let Role::Guest(visit) = &self.collaboration.role {
                        visit.media.offer_changed(&change);
                    }
                    written.push(change);
                }
                Ok(false) => {}
                Err(error) => {
                    log::error!("a change of the shared tree: {error}");
                    // The whole tree is read again.
                    if let Role::Guest(visit) = &self.collaboration.role {
                        visit.visit.restart();
                    }
                    break;
                }
            }
        }
        if !written.is_empty() {
            self.changed_by(name, &written, cx);
        }
    }

    /// Make the copy of the visited tree the same as a new one: `objects` differ, and the settings are in the file at `path`, deleted then.
    pub(crate) fn take_copy(
        &mut self,
        path: &PathBuf,
        objects: Vec<ObjectChange>,
        cx: &mut Context<Self>,
    ) {
        let change = Change {
            objects,
            ..Change::default()
        };
        self.write_changes("", vec![change], cx);
        if let Some(tree) = &mut self.tree
            && let Ok(mut other) = saga_db::DbGeneric::load(path, true)
        {
            if tree.db.shared_settings() != other.shared_settings() {
                tree.db.take_settings(&other);
                tree.title = tree.db.get_dbname().unwrap_or_default();
                saga_usecases::tree::apply_preferences(&mut tree.db);
                self.changed(None, cx);
            }
            let _ = other.close();
        }
        let _ = std::fs::remove_file(path);
        self.settle_unanswered(cx);
    }

    /// The connection was lost while a change was being sent: when it was written all the same, the editor that sent it closes, as after any save.
    fn settle_unanswered(&mut self, cx: &mut Context<Self>) {
        let Role::Guest(visit) = &self.collaboration.role else {
            return;
        };
        let (Some(change), Some(tree)) = (visit.link.borrow_mut().unanswered.take(), &self.tree)
        else {
            return;
        };
        // What it created can only come from it, even if someone changed the rest since.
        let mut created = change.objects.iter().filter(|o| o.old.is_none()).peekable();
        let written = if created.peek().is_some() {
            created.all(|o| tree.db.has_handle(o.key, &o.handle))
        } else {
            let state = |o: &ObjectChange| tree.db.get_raw_data(o.key, &o.handle);
            change.objects.iter().all(|o| state(o) == o.new)
        };
        let holding = &mut self.collaboration.holding;
        let Some((editor, state)) = holding.saving.take().filter(|_| written) else {
            return;
        };
        if editor.state(cx) == state {
            if self.editor().map(OpenEditor::id) == Some(editor.id()) {
                self.close_editor(false, cx);
                self.toast(tr("What you had just saved is in the tree."), cx);
            }
        } else if let Some(stale) = holding.stale.get_mut(&editor.id()) {
            // Typing went on from what was written.
            for object in change.objects {
                if let Some(new) = object.new {
                    stale.since.base.insert(object.handle, new);
                }
            }
        }
    }

    // ---- what is held -------------------------------------------------

    /// What an editor changes, by the key it is kept under: the record, and the events shown on the page of a person or a union.
    fn records_of(&self, key: &EditorKey) -> Vec<Handle> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let with_events = |record: &Handle, events: &[EventRef]| {
            let events = events.iter().filter_map(|e| e.r#ref.clone());
            std::iter::once(record.clone()).chain(events).collect()
        };
        let person = |handle: &Handle| tree.db.get_person_from_handle(handle).ok();
        let records: Vec<Handle> = match key {
            EditorKey::Person(Some(handle)) => {
                person(handle).map_or_else(Vec::new, |p| with_events(handle, &p.event_ref_list))
            }
            EditorKey::Reorder(handle) => person(handle).map_or_else(Vec::new, |p| {
                let families = p.family_list.iter().chain(&p.parent_family_list);
                std::iter::once(handle.clone())
                    .chain(families.cloned())
                    .collect()
            }),
            EditorKey::NewFamily(people) => people.clone(),
            EditorKey::Family(handle) => tree
                .db
                .get_family_from_handle(handle)
                .map_or_else(|_| Vec::new(), |f| with_events(handle, &f.event_ref_list)),
            // A new event changes the one it is added to.
            EditorKey::Event { event: None, owner } => vec![owner.clone()],
            EditorKey::Event {
                event: Some(event), ..
            } => vec![event.clone()],
            EditorKey::Record(_, Some(handle))
            | EditorKey::Note(Some(handle))
            | EditorKey::Media(Some(handle)) => vec![handle.clone()],
            EditorKey::Person(None)
            | EditorKey::Record(_, None)
            | EditorKey::Note(None)
            | EditorKey::Media(None) => Vec::new(),
        };
        let known = records.into_iter().filter(|h| !h.is_empty());
        known.collect()
    }

    /// What the editors, forms and dialogs shown here change.
    fn edited(&self, cx: &gpui::App) -> BTreeSet<Handle> {
        let mut edited: BTreeSet<Handle> = self
            .editors
            .iter()
            .flat_map(|(key, _, _)| self.records_of(key))
            .collect();
        if self.name_form.is_some() || self.association_form.is_some() {
            edited.extend(self.selected.clone());
        }
        if let Some(dialog) = &self.merges.dialog {
            edited.extend(merged(&dialog.read(cx).model));
        }
        if let Some(dialog) = &self.places_dialog {
            edited.extend(dialog.read(cx).handles());
        }
        edited
    }

    /// Hold the records of an editor about to open, under `key`; `false`, with a word to the user, when someone else is editing one of them.
    pub(crate) fn hold_for(
        &mut self,
        key: &EditorKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.hold(self.records_of(key), window, cx)
    }

    pub(crate) fn hold_merged(
        &mut self,
        model: &MergeModel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.hold(merged(model), window, cx)
    }

    pub(crate) fn hold(
        &mut self,
        records: Vec<Handle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let alone = matches!(self.collaboration.role, Role::Alone);
        let holding = &mut self.collaboration.holding;
        if alone || records.iter().all(|record| holding.held.contains(record)) {
            return true;
        }
        holding.asleep = false;
        holding.active = Some(Instant::now());
        let mut wanted = self.edited(cx);
        wanted.extend(records.iter().cloned());
        let before = self.states(&records);
        let answer = self
            .ask_to_hold(&wanted)
            .and_then(|number| self.catch_up(number, window, cx))
            .and_then(|()| {
                if self.states(&records) == before {
                    Ok(())
                } else {
                    Err(Refusal::Changed)
                }
            });
        if let Err(refusal) = answer {
            self.toast(refusal_text(&refusal), cx);
            return false;
        }
        true
    }

    fn states(&self, records: &[Handle]) -> Vec<Option<Value>> {
        let state = |handle: &Handle| {
            let db = &self.tree.as_ref()?.db;
            ALL_KEYS
                .iter()
                .find_map(|key| db.get_raw_data(*key, handle))
        };
        records.iter().map(state).collect()
    }

    /// Hold `wanted` and nothing else. The number of the last change.
    fn ask_to_hold(&mut self, wanted: &BTreeSet<Handle>) -> Result<u64, Refusal> {
        let list: Vec<Handle> = wanted.iter().cloned().collect();
        let number = match &self.collaboration.role {
            Role::Alone => 0,
            Role::Host(sharing) => {
                sharing.host.hold(list)?;
                0
            }
            Role::Guest(visit) if visit.waiting => return Err(Refusal::Cut),
            Role::Guest(visit) => visit.visit.hold(&list)?,
        };
        self.collaboration.holding.held.clone_from(wanted);
        Ok(number)
    }

    /// Write the changes up to `number`, on their way: what is edited here must start from them.
    fn catch_up(
        &mut self,
        number: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), Refusal> {
        let started = Instant::now();
        loop {
            let Role::Guest(visit) = &self.collaboration.role else {
                return Ok(());
            };
            if visit.number >= number {
                return Ok(());
            }
            let events = Rc::clone(&visit.events);
            if visit.reading.is_some() || started.elapsed() > CATCH_UP {
                return Err(Refusal::Busy);
            }
            if let Ok(event) = events.recv_timeout(Duration::from_millis(20)) {
                self.guest_event(event, window, cx);
            }
        }
    }

    /// Hold what is edited here and give the rest back, after an editor closed or the connection came back.
    pub(crate) fn hold_what_is_edited(&mut self, cx: &mut Context<Self>) {
        let holding = &mut self.collaboration.holding;
        if holding.pause > 0 {
            holding.pause -= 1;
            return;
        }
        if matches!(&self.collaboration.role, Role::Guest(visit) if visit.waiting) {
            return;
        }
        let wanted = if self.collaboration.holding.asleep {
            BTreeSet::new()
        } else {
            self.edited(cx)
        };
        if wanted == self.collaboration.holding.held {
            return;
        }
        if let Err(refusal) = self.ask_to_hold(&wanted) {
            log::info!("the records edited here are not held: {refusal:?}");
            self.collaboration.holding.pause = 20;
        }
    }

    /// Free what is edited here when nobody types any more, and hold it again when someone does.
    pub(crate) fn watch_typing(&mut self, cx: &mut Context<Self>) {
        self.watch_typing_for(ASLEEP, cx);
    }

    /// [`Self::watch_typing`] with another delay, for the tests.
    pub fn watch_typing_for(&mut self, delay: Duration, cx: &mut Context<Self>) {
        let typed: Vec<String> = self.editors.iter().map(|(_, e, _)| e.state(cx)).collect();
        let holding = &mut self.collaboration.holding;
        let since = *holding.active.get_or_insert_with(Instant::now);
        if typed != holding.typed || typed.is_empty() {
            holding.typed = typed;
            holding.active = Some(Instant::now());
            holding.asleep = false;
        } else if !holding.asleep && since.elapsed() >= delay {
            holding.asleep = true;
            if !holding.held.is_empty() {
                let text = tr(
                    "Nothing typed for a while: the others can change this record again. What you typed is still here.",
                );
                self.toast(text, cx);
            }
        }
    }

    /// `change` is about to be written, made by `name`: the editors that show its records keep what they started from.
    fn mark_stale(&mut self, change: &Change, name: &str) {
        let Some(tree) = &self.tree else {
            return;
        };
        let by = match &self.collaboration.role {
            _ if !name.is_empty() => Some(name.to_owned()),
            // After a cut nobody is named: with two computers there is no doubt.
            Role::Guest(visit) if visit.people.len() <= 2 => Some(visit.host().to_owned()),
            _ => None,
        };
        let touched: Vec<(&Handle, serde_json::Value)> = change
            .objects
            .iter()
            .filter_map(|o| Some((&o.handle, tree.db.get_raw_data(o.key, &o.handle)?, &o.new)))
            .filter(|(_, now, new)| Some(now) != new.as_ref())
            .map(|(handle, now, _)| (handle, now))
            .collect();
        if touched.is_empty() {
            return;
        }
        let editors = self.editors.iter().map(|(key, e, _)| (key, e));
        let over = self.drafts_over.values().map(|(key, e, _)| (key, e));
        let open: Vec<(EntityId, Vec<Handle>)> = editors
            .chain(self.drafts.iter())
            .chain(over)
            .map(|(key, editor)| (editor.id(), self.records_of(key)))
            .collect();
        for (id, records) in open {
            let stale = &mut self.collaboration.holding.stale;
            let known = stale.get(&id).map(|stale| &stale.records);
            let shows =
                |h: &Handle| records.contains(h) || known.is_some_and(|known| known.contains(h));
            let shown: Vec<_> = touched.iter().filter(|(h, _)| shows(h)).collect();
            if shown.is_empty() {
                continue;
            }
            let stale = stale.entry(id).or_default();
            stale.records.extend(records);
            stale.by.clone_from(&by);
            for (handle, state) in shown {
                let base = stale.since.base.entry((*handle).clone());
                base.or_insert_with(|| state.clone());
            }
        }
    }

    /// `editor` is about to be saved: what the others changed since it opened goes with it.
    pub(crate) fn start_save(&mut self, editor: &OpenEditor, cx: &gpui::App) {
        if matches!(self.collaboration.role, Role::Alone) {
            return;
        }
        let holding = &mut self.collaboration.holding;
        let stale = holding.stale.get(&editor.id());
        if let Some(tree) = &mut self.tree {
            tree.db.save_since(stale.map(|stale| stale.since.clone()));
        }
        holding.saving = Some((editor.clone(), editor.state(cx)));
    }

    /// The editor under `key` was saved: the ones it was opened from start from there.
    pub(crate) fn started_from_saved(&mut self, key: &EditorKey) {
        let Some(tree) = &self.tree else {
            return;
        };
        let records = self.records_of(key);
        for stale in self.collaboration.holding.stale.values_mut() {
            for (handle, base) in &mut stale.since.base {
                if records.contains(handle)
                    && let Some(now) = ALL_KEYS
                        .iter()
                        .find_map(|key| tree.db.get_raw_data(*key, handle))
                {
                    *base = now;
                }
            }
        }
    }

    /// The editor being saved and someone else changed the same things: show both.
    pub(crate) fn ask_to_choose(&mut self, conflicts: &[Conflict], cx: &mut Context<Self>) {
        let holding = &mut self.collaboration.holding;
        let Some((editor, _)) = holding.saving.take() else {
            return;
        };
        let by = holding.stale.get(&editor.id());
        holding.choice = Some(Choice {
            by: by.and_then(|stale| stale.by.clone()),
            conflicts: conflicts.iter().map(|c| (c.clone(), false)).collect(),
            editor,
        });
        self.collaboration.dialog = Some(CollaborationDialog::Choose);
        cx.notify();
    }

    /// What the user has to choose, when two people changed the same things.
    pub fn choice(&self) -> Option<&Choice> {
        self.collaboration.holding.choice.as_ref()
    }

    /// For the conflict `index`, keep what the other one wrote, or what was typed here.
    pub fn choose(&mut self, index: usize, theirs: bool, cx: &mut Context<Self>) {
        if let Some(choice) = &mut self.collaboration.holding.choice
            && let Some(conflict) = choice.conflicts.get_mut(index)
        {
            conflict.1 = theirs;
            cx.notify();
        }
    }

    /// Save again, with what was chosen.
    pub(crate) fn save_choices(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(choice) = self.collaboration.holding.choice.take() else {
            return;
        };
        self.show_collaboration(None, window, cx);
        let stale = &mut self.collaboration.holding.stale;
        if let Some(stale) = stale.get_mut(&choice.editor.id()) {
            for (conflict, theirs) in &choice.conflicts {
                stale.since.choose(conflict, *theirs);
            }
        }
        choice.editor.save(cx);
    }

    /// What a guest cannot do yet, with a word to say so.
    pub(crate) fn only_at_host(&mut self, cx: &mut Context<Self>) -> bool {
        let Role::Guest(visit) = &self.collaboration.role else {
            return false;
        };
        let text = tr("For now, this can only be done on the computer of %s.");
        let text = crate::collaboration_view::with_name(&text, visit.host());
        self.toast(text, cx);
        true
    }

    /// What the others are editing.
    pub(crate) fn others_locks(&self) -> Vec<Lock> {
        let (mut locks, me) = match &self.collaboration.role {
            Role::Alone => return Vec::new(),
            Role::Host(sharing) => (sharing.host.locks(), ""),
            Role::Guest(visit) => {
                let me = visit.member.as_ref().map_or("", |m| m.id.as_str());
                (visit.locks.clone(), me)
            }
        };
        locks.retain(|lock| lock.id != me);
        locks
    }

    /// What the one who is editing a person or a union holds, when it is not this computer.
    pub(crate) fn edited_by(&self, key: &EditorKey) -> Option<Lock> {
        let locks = self.others_locks();
        if locks.is_empty() {
            return None;
        }
        let records = self.records_of(key);
        locks
            .into_iter()
            .find(|lock| lock.handles.iter().any(|h| records.contains(h)))
    }
}

/// The two records of a merge.
fn merged(model: &MergeModel) -> Vec<Handle> {
    let handles = match model {
        MergeModel::Person(m) => m.people.each_ref().map(|p| p.handle.clone()),
        MergeModel::Family(m) => m.families.each_ref().map(|f| f.handle.clone()),
    };
    handles.into_iter().flatten().collect()
}
