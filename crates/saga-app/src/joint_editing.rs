//! Several computers editing one tree (`crate::collaboration`, a Saga addition, `port/notes.md`, M9): the changes made here go to the others, theirs are written here, and what someone is editing is held for them.
//!
//! The computer that shares the tree keeps the order: a guest's change is written there first, then on the guest's own copy. Both sides hear of their own changes through the watch of the database (`saga_db::changes`), so that every editor, dialog and tool goes through it.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{Context, PromptLevel, Window};
use saga_db::DbError;
use saga_db::changes::{Change, ObjectChange, Watch};
use saga_db::dbconst::{ALL_KEYS, ObjKey};
use saga_model::baseobj::Handle;
use saga_model::eventref::EventRef;
use saga_net::share::client::Visit;
use saga_net::share::server::{Host, Proposal};
use saga_net::share::{Lock, Refusal};
use serde_json::Value;

use crate::collaboration::Role;
use crate::i18n::tr;
use crate::merge_view::MergeModel;
use crate::shell::{OpenEditor, Workspace};

/// Without typing for so long, what an editor holds is free for the others; the typing stays.
const ASLEEP: Duration = Duration::from_secs(10 * 60);
/// How long a guest waits for the changes made just before a record was held.
const CATCH_UP: Duration = Duration::from_secs(2);

/// What this window holds for its editors.
#[derive(Debug, Default)]
pub(crate) struct Holding {
    /// What the server holds for this computer.
    held: BTreeSet<Handle>,
    /// The editors showing what someone else changed since they opened: saving them would undo that.
    stale: Vec<gpui::EntityId>,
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
        Refusal::Busy => tr("The computer that shares the tree is busy. Try again in a moment."),
        Refusal::Cut => tr(
            "The connection is lost. What you typed stays here: save it when the connection is back.",
        ),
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
struct HostWatch(Arc<Host>);

impl Watch for HostWatch {
    fn ask(&mut self, change: &Change) -> Result<(), String> {
        let answer = self.0.start_change(None, handles(change));
        answer.map_err(|refusal| refusal_text(&refusal))
    }

    fn done(&mut self, change: &Change, written: bool) {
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
    fn ask(&mut self, change: &Change) -> Result<(), String> {
        if change.batch {
            return Err(tr(
                "This changes the whole tree: it can only be done on the computer that shares it.",
            ));
        }
        let answer = if self.link.borrow().cut {
            Err(Refusal::Cut)
        } else {
            self.visit.change(&change.to_json())
        };
        self.number = answer.map_err(|refusal| refusal_text(&refusal))?;
        self.link.borrow_mut().own.insert(self.number);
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
            Role::Host(sharing) => Some(Box::new(HostWatch(Arc::clone(&sharing.host)))),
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
        let (Some(change), Some(tree)) = (change, &mut self.tree) else {
            return proposal.answer(Err(Refusal::Busy));
        };
        let by = Some(proposal.guest.as_str());
        if let Err(refusal) = host.start_change(by, handles(&change)) {
            return proposal.answer(Err(refusal));
        }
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
        self.mark_stale(changes);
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
        let Some(tree) = &mut self.tree else {
            return;
        };
        let mut written = Vec::new();
        for change in changes {
            match tree.db.apply(&change, false) {
                Ok(true) => written.push(change),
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
    }

    // ---- what is held -------------------------------------------------

    /// What an editor changes, by the key it is kept under: the record, and the events shown on the page of a person or a union.
    fn records_of(&self, key: &str) -> Vec<Handle> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let Some((kind, rest)) = key.split_once(':') else {
            return Vec::new();
        };
        let with_events = |record: &str, events: &[EventRef]| {
            let events = events.iter().filter_map(|e| e.r#ref.clone());
            std::iter::once(record.to_owned()).chain(events).collect()
        };
        let person = |handle: &str| tree.db.get_person_from_handle(handle).ok();
        let records: Vec<Handle> = match kind {
            "person" => {
                person(rest).map_or_else(Vec::new, |p| with_events(rest, &p.event_ref_list))
            }
            "reorder" => person(rest).map_or_else(Vec::new, |p| {
                let families = p.family_list.iter().chain(&p.parent_family_list);
                std::iter::once(rest.to_owned())
                    .chain(families.cloned())
                    .collect()
            }),
            "family" => match rest.strip_prefix("new:") {
                Some(people) => people.split(':').map(str::to_owned).collect(),
                None => tree
                    .db
                    .get_family_from_handle(rest)
                    .map_or_else(|_| Vec::new(), |f| with_events(rest, &f.event_ref_list)),
            },
            // A new event changes the one it is added to.
            "event" => match rest.split_once(':') {
                Some(("new", owner)) => vec![owner.to_owned()],
                Some((event, _)) => vec![event.to_owned()],
                None => Vec::new(),
            },
            _ => vec![rest.rsplit(':').next().unwrap_or_default().to_owned()],
        };
        let known = records.into_iter().filter(|h| !h.is_empty() && h != "new");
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
        edited
    }

    /// Hold the records of an editor about to open, under `key`; `false`, with a word to the user, when someone else is editing one of them.
    pub(crate) fn hold_for(
        &mut self,
        key: &str,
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

    fn mark_stale(&mut self, changes: &[Change]) {
        let touched: BTreeSet<&Handle> = changes
            .iter()
            .flat_map(|change| change.objects.iter().map(|object| &object.handle))
            .collect();
        let editors = self.editors.iter().map(|(key, e, _)| (key, e));
        let drafts = self.drafts.iter();
        let over = self.drafts_over.values().map(|(key, e, _)| (key, e));
        let stale: Vec<gpui::EntityId> = editors
            .chain(drafts)
            .chain(over)
            .filter(|(key, _)| self.records_of(key).iter().any(|h| touched.contains(h)))
            .map(|(_, editor)| editor.id())
            .collect();
        self.collaboration.holding.stale.extend(stale);
    }

    /// Whether someone else changed what `editor` shows since it opened: saving it would undo that, so the user is told instead.
    pub(crate) fn refuse_stale(
        &mut self,
        editor: &OpenEditor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.collaboration.holding.stale.contains(&editor.id()) {
            return false;
        }
        drop(window.prompt(
            PromptLevel::Warning,
            &tr("Someone else has changed this record"),
            Some(&tr("Saving it now would undo their change. What you typed is still here: note what you need, cancel, then open the record again.")),
            &[tr("Close").as_str()],
            cx,
        ));
        true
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
    pub fn edited_by(&self, key: ObjKey, handle: &str) -> Option<Lock> {
        let locks = self.others_locks();
        if locks.is_empty() {
            return None;
        }
        let kind = key.table_name();
        let records = self.records_of(&format!("{kind}:{handle}"));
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
