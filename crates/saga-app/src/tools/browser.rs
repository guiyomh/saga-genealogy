//! "Link the browser", a Saga addition (`port/notes.md`, M9): the people that the browser extension sends, over `saga_net::browser` and `saga_usecases::received`. `crate::tools::browser_view` draws the screen.
//!
//! The door is open from the start only when a browser has a key, and otherwise once the user opens the screen. It answers the extension on threads of its own, from a copy of the tree in memory: the window does not wait. The people sent wait in a queue, and are shown one at a time.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{Context, Entity, Window};
use gpui_component::input::InputState;
use saga_calc::tool::comparetrees::{Category, Offer, Row, RowId};
use saga_model::baseobj::Handle;
use saga_model::person::Person;
use saga_net::browser::{self, Browser, Call, Door};
use saga_usecases::comparetrees::{Added, of_name};
use saga_usecases::edit::SaveError;
use saga_usecases::received::{Does, Kept, Known, Plan, Received, Ticks, Whom, images_there, keep};
use serde_json::{Value, json};

use crate::failure::Failure;
use crate::i18n::tr;
use crate::records::editor::text_input;
use crate::session::Tree;
use crate::sharing::collaboration::write_private;
use crate::tools::compare::{field_label, relation_of, years_label};
use crate::tools::model::ToolId;
use crate::tools::view::{Screen, ToolRequest, ToolsEvent, ToolsView};

/// Between two looks at what the browser sent.
const POLL: Duration = Duration::from_millis(200);

/// The tree open in the window, for the threads of the door: its file and its title.
type OpenTree = Arc<Mutex<Option<(PathBuf, String)>>>;

enum Event {
    Person(Vec<u8>),
    /// The browsers or the code changed.
    Browsers,
}

/// The person shown, and what is ticked of them.
pub struct ReceivedModel {
    pub received: Received,
    pub plan: Plan,
    pub ticks: Ticks,
    /// The person of the tree the user may enrich, kept while "Create" is chosen.
    pub offered: Option<Known>,
    whom: Whom,
    stale: bool,
}

/// What was added last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    pub added: Added,
    pub person: Handle,
    pub name: String,
    pub created: bool,
}

/// The state of the tool.
pub struct BrowserState {
    pub door: Option<Arc<Door>>,
    /// The port of the door: another one in tests.
    pub port: u16,
    /// Where the browsers that have a key are kept: the user's data, another file in tests.
    pub store: PathBuf,
    /// Why the door did not open.
    pub error: Option<String>,
    events: Option<Receiver<Event>>,
    tree: OpenTree,
    pub waiting: VecDeque<Vec<u8>>,
    pub model: Option<ReceivedModel>,
    pub done: Option<Done>,
    /// The next change of the tree is that of `done`.
    just_added: bool,
    /// The user looks for the record to enrich.
    pub picking: bool,
    pub filter: Entity<InputState>,
}

impl Drop for BrowserState {
    fn drop(&mut self) {
        if let Some(door) = &self.door {
            door.close();
        }
    }
}

// ---- What is kept ------------------------------------------------------

/// The browsers that have a key, in the user's data; only the user may read the file.
fn store() -> PathBuf {
    Path::new(&saga_calc::config::user_dirs().user_data).join("browsers.json")
}

fn load(path: &Path) -> Vec<Browser> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                log::error!("{}: {error}", path.display());
            }
            return Vec::new();
        }
    };
    // A browser forgotten by a damaged file is linked again with a code.
    serde_json::from_str(&text).unwrap_or_else(|error| {
        log::error!("{}: {error}", path.display());
        Vec::new()
    })
}

fn save(path: &Path, browsers: &[Browser]) {
    let written = serde_json::to_string(browsers)
        .map_err(std::io::Error::other)
        .and_then(|text| write_private(path, &text));
    if let Err(error) = written {
        log::error!("{}: {error}", path.display());
    }
}

// ---- The answers to the extension --------------------------------------

/// What a person sent would bring, for the extension's window.
fn look(path: &Path, bytes: Vec<u8>) -> Result<Value, Failure> {
    let received = Received::read(bytes.clone())
        .map_err(|e| Failure(crate::tools::compare_view::failure(&e)))?;
    let db = saga_usecases::tree::snapshot(path).map_err(|e| Failure(e.message()))?;
    let plan = received.plan(&db, &Whom::Guess);
    let ticks = plan.ticks(true);
    let mut more: Vec<String> = Vec::new();
    let facts = plan.facts.iter().filter(|r| is_ticked(&ticks, r));
    let relatives = plan
        .family
        .iter()
        .filter(|r| matches!(r.does, Does::Create(_) | Does::Link(_)));
    // The files of the images did not come: only their number is told.
    for row in facts.chain(relatives.map(|r| &r.row)) {
        let label = field_label(&row.field);
        if row.category != Category::Media && !more.contains(&label) {
            more.push(label);
        }
    }
    Ok(match &plan.known {
        Some(known) => json!({
            "known": if known.sure { "yes" } else { "maybe" },
            "name": known.name,
            "years": years_label(known.years),
            "more": more,
            "images": images_there(bytes, &db, &known.person),
        }),
        None => json!({
            "known": "no",
            "relation": plan.relation.as_ref().map(|(link, name)| {
                let person = received.theirs.db.get_from_handle::<Person>(&received.person);
                let gender = person.map_or(Person::UNKNOWN, |p| p.gender);
                relation_of(*link, gender, name)
            }),
        }),
    })
}

fn answer(tree: &OpenTree, events: &Mutex<Sender<Event>>, call: Call) -> Option<Value> {
    let (path, title) = tree.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    let mut answer = match call {
        Call::State => json!({}),
        Call::Look(bytes) => look(&path, bytes).unwrap_or_else(|Failure(error)| {
            log::error!("the browser's person: {error}");
            json!({ "known": "unknown" })
        }),
        Call::Receive(bytes) => {
            let events = events.lock().unwrap_or_else(|e| e.into_inner());
            // The window that listened is closing.
            events.send(Event::Person(bytes)).ok()?;
            json!({ "received": true })
        }
    };
    answer["tree"] = title.into();
    Some(answer)
}

// ---- The person shown --------------------------------------------------

pub(crate) fn is_ticked(ticks: &Ticks, row: &Row) -> bool {
    matches!(&row.offer, Offer::Take(id) if ticks.rows.contains(id))
}

fn flip<T: std::hash::Hash + Eq>(set: &mut std::collections::HashSet<T>, one: T) {
    if !set.remove(&one) {
        set.insert(one);
    }
}

impl ReceivedModel {
    pub fn new(received: Received, tree: &Tree) -> Self {
        let plan = received.plan(&tree.db, &Whom::Guess);
        ReceivedModel {
            ticks: plan.ticks(received.with_family),
            offered: plan.known.clone(),
            whom: Whom::Guess,
            stale: false,
            received,
            plan,
        }
    }

    /// The user says who the person is.
    fn compared(&mut self, tree: &Tree, whom: Whom) {
        let same = whom == self.whom;
        let plan = self.received.plan(&tree.db, &whom);
        let mut ticks = plan.ticks(self.received.with_family);
        if same {
            // The tree changed: what the user ticked and unticked stays so, if it is still offered.
            let before = self.plan.ticks(true);
            ticks
                .rows
                .retain(|id| self.ticks.rows.contains(id) || !before.rows.contains(id));
            ticks
                .people
                .retain(|h| self.ticks.people.contains(h) || !before.people.contains(h));
        }
        if plan.known.is_some() {
            self.offered = plan.known.clone();
        }
        (self.plan, self.ticks, self.whom, self.stale) = (plan, ticks, whom, false);
    }

    pub fn toggle_row(&mut self, id: RowId) {
        flip(&mut self.ticks.rows, id);
    }

    pub fn toggle_person(&mut self, person: Handle) {
        flip(&mut self.ticks.people, person);
    }
}

impl BrowserState {
    pub fn new(window: &mut Window, cx: &mut Context<ToolsView>) -> Self {
        let mut state = BrowserState {
            door: None,
            port: browser::PORT,
            store: store(),
            error: None,
            events: None,
            tree: OpenTree::default(),
            waiting: VecDeque::new(),
            model: None,
            done: None,
            just_added: false,
            picking: false,
            filter: text_input(window, cx, "", tr("Filter by name or ID")),
        };
        let browsers = load(&state.store);
        if !browsers.is_empty() {
            state.open(browsers, cx);
        }
        state
    }

    fn open(&mut self, browsers: Vec<Browser>, cx: &mut Context<ToolsView>) {
        let (tx, events) = channel();
        let (tree, tx, told) = (
            Arc::clone(&self.tree),
            Mutex::new(tx.clone()),
            Mutex::new(tx),
        );
        let door = Door::open(
            self.port,
            browsers,
            Box::new(move |call| answer(&tree, &tx, call)),
            Box::new(move || {
                let _ = told.lock().map(|tx| tx.send(Event::Browsers));
            }),
        );
        match door {
            Ok(door) => {
                self.door = Some(door);
                self.events = Some(events);
                self.error = None;
                cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor().timer(POLL).await;
                        if this.update(cx, |v, cx| v.follow_browser(cx)).is_err() {
                            return;
                        }
                    }
                })
                .detach();
            }
            Err(error) => {
                log::warn!("the browser's door: {error}");
                self.error = Some(error.to_string());
            }
        }
    }

    /// Another tree is open. The people sent and not looked at yet wait for it.
    pub fn reset(&mut self) {
        self.model = None;
        self.done = None;
        self.picking = false;
    }

    /// Whether there is a person to compare again.
    pub fn tree_changed(&mut self) -> bool {
        if !std::mem::take(&mut self.just_added) {
            self.done = None;
        }
        let model = self.model.as_mut();
        model.map(|model| model.stale = true).is_some()
    }

    pub(crate) fn is_stale(&self) -> bool {
        self.model.as_ref().is_some_and(|m| m.stale)
    }

    pub(crate) fn whom(&self) -> Whom {
        let model = self.model.as_ref();
        model.map(|m| m.whom.clone()).unwrap_or_default()
    }
}

impl ToolsView {
    /// Look at what the browser sent, and show the next person when nobody is shown.
    fn follow_browser(&mut self, cx: &mut Context<Self>) {
        let open = self.workspace.upgrade().and_then(|w| {
            let tree = w.read(cx).tree();
            tree.map(|tree| (tree.path.clone(), tree.title.clone()))
        });
        let there = open.is_some();
        *self.browser.tree.lock().unwrap_or_else(|e| e.into_inner()) = open;
        let events: Vec<Event> = self
            .browser
            .events
            .iter()
            .flat_map(|e| e.try_iter())
            .collect();
        for event in events {
            match event {
                Event::Person(bytes) => {
                    self.browser.waiting.push_back(bytes);
                    self.screen = Screen::Tool(ToolId::Browser);
                    cx.emit(ToolsEvent::ShowReceived);
                }
                Event::Browsers => {
                    if let Some(door) = &self.browser.door {
                        save(&self.browser.store, &door.browsers());
                    }
                }
            }
            cx.notify();
        }
        let free = self.browser.model.is_none() && self.running.is_none();
        if there && free && !self.browser.waiting.is_empty() {
            self.request(vec![ToolRequest::ReceivedRead], cx);
        }
    }

    /// The screen is opened, which opens the door and gives a code when no browser has a key; or it is left, and the code serves no more.
    pub(crate) fn show_browser_code(&mut self, shown: bool, cx: &mut Context<Self>) {
        if shown && self.browser.door.is_none() {
            let browsers = load(&self.browser.store);
            self.browser.open(browsers, cx);
        }
        let Some(door) = self.browser.door.clone() else {
            return;
        };
        if !shown {
            door.drop_code();
        } else if door.browsers().is_empty() && door.code().is_none() {
            self.renew_browser_code(cx);
        }
    }

    pub(crate) fn renew_browser_code(&mut self, cx: &mut Context<Self>) {
        if let Some(door) = &self.browser.door {
            self.browser.error = door.renew_code().err().map(|error| error.to_string());
        }
        cx.notify();
    }

    /// "Do not keep anything": the next person, if one waits.
    pub(crate) fn drop_received(&mut self, cx: &mut Context<Self>) {
        self.browser.reset();
        cx.notify();
    }

    /// Run a step of the tool. The name of the change made to the tree, if any.
    pub(crate) fn run_received(
        &mut self,
        tree: &mut Tree,
        request: &ToolRequest,
        cx: &mut Context<Self>,
    ) -> Result<Option<String>, Failure> {
        cx.notify();
        let state = &mut self.browser;
        match request {
            ToolRequest::ReceivedRead => {
                let Some(bytes) = state.waiting.pop_front() else {
                    return Ok(None);
                };
                let received = Received::read(bytes);
                let received =
                    received.map_err(|e| Failure(crate::tools::compare_view::failure(&e)))?;
                state.model = Some(ReceivedModel::new(received, tree));
                state.picking = false;
                Ok(None)
            }
            ToolRequest::ReceivedPlan(whom) => {
                if let Some(model) = &mut state.model {
                    model.compared(tree, whom.clone());
                }
                state.picking = false;
                Ok(None)
            }
            _ => {
                let Some(model) = state.model.as_ref().filter(|m| !tree.readonly && !m.stale)
                else {
                    return Ok(None);
                };
                let created = model.plan.known.is_none();
                let person = model.plan.name.clone();
                match keep(&mut tree.db, &model.received, &model.plan, &model.ticks) {
                    Ok(None) => Ok(None),
                    Ok(Some(Kept {
                        added,
                        name,
                        person: handle,
                    })) => {
                        state.model = None;
                        state.done = Some(Done {
                            added,
                            person: handle,
                            name: person,
                            created,
                        });
                        state.just_added = true;
                        Ok(Some(name))
                    }
                    Err(SaveError::Dialog { title, text }) => {
                        Err(Failure(format!("{title}: {text}")))
                    }
                    Err(error) => Err(Failure(format!("{error:?}"))),
                }
            }
        }
    }
}

/// What Saga does for a relative, in words.
pub(crate) fn does_text(does: &Does, ticked: bool) -> String {
    tr(match does {
        Does::Linked => "Already linked in your tree",
        Does::Link(_) if ticked => "Link them: they are in your tree already",
        Does::LinkNew => "Link them: they are in your tree already",
        Does::Create(_) if ticked => "Create their record and link it",
        Does::Link(_) | Does::Create(_) => "Nothing: not ticked",
        Does::Other => "Nothing: someone else is there in your tree",
        Does::Unsure => {
            "Nothing yet: someone like them is in your tree. Send their own page to decide."
        }
    })
}

/// "Received from the browser, family tree of …".
pub(crate) fn origin_text(owner: &str) -> String {
    of_name(&tr("Received from the browser, family tree of %s"), owner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_done_for_a_relative_follows_its_tick() {
        let create = Does::Create("h".to_owned());
        assert_ne!(does_text(&create, true), does_text(&create, false));
        assert_eq!(
            does_text(&Does::Linked, false),
            does_text(&Does::Linked, true)
        );
    }
}
