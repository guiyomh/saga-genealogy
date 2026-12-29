//! The Tools section: the state of "Link the browser", which looks at what the browser sent and runs the steps of the tool. `crate::tools::browser` holds the people sent.

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{App, Context, Entity, Window};
use gpui_component::input::InputState;
use saga_model::baseobj::Handle;
use saga_model::surnamebase::SurnameBase;
use saga_net::browser;
use saga_net::browser::{Browser, Door};
use saga_usecases::edit::SaveError;
use saga_usecases::received::{Kept, Received, Whom, keep};

use crate::failure::Failure;
use crate::i18n::tr;
use crate::person::identity::{Identities, Identity};
use crate::session::Tree;
use crate::tools::browser::{Done, Event, OpenTree, ReceivedModel, answer, load, save, store};
use crate::tools::model::ToolId;
use crate::tools::steps::ToolRequest;
use crate::tools::view::{Screen, ToolsEvent, ToolsView};
use crate::ui::form::text_input;

/// Between two looks at what the browser sent.
pub(crate) const POLL: Duration = Duration::from_millis(200);

/// Whom the user looks for in their tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Picking {
    /// The record to enrich.
    Person,
    /// This relative, who cannot be one of these people.
    Relative(Handle, HashSet<Handle>),
}

/// The state of the tool.
pub struct BrowserState {
    pub door: Option<Arc<Door>>,
    /// The port of the door: another one in tests.
    pub port: u16,
    /// Where the browsers that have a key are kept: the user's data, another file in tests.
    pub store: PathBuf,
    /// The code last put in the clipboard, while its button says so.
    pub(crate) copied: Option<String>,
    /// Why the door did not open.
    pub error: Option<String>,
    events: Option<Receiver<Event>>,
    tree: OpenTree,
    pub waiting: VecDeque<Vec<u8>>,
    pub model: Option<ReceivedModel>,
    pub done: Option<Done>,
    /// The next change of the tree is that of `done`.
    just_added: bool,
    /// Whom the user looks for in their tree.
    pub(crate) picking: Option<Picking>,
    pub filter: Entity<InputState>,
    /// The people of the tree shown, with what tells them from others of the same name.
    identities: RefCell<Identities>,
}

impl Drop for BrowserState {
    fn drop(&mut self) {
        if let Some(door) = &self.door {
            door.close();
        }
    }
}

impl BrowserState {
    pub fn new(window: &mut Window, cx: &mut Context<ToolsView>) -> Self {
        let mut state = BrowserState {
            door: None,
            port: browser::PORT,
            store: store(),
            copied: None,
            error: None,
            events: None,
            tree: OpenTree::default(),
            waiting: VecDeque::new(),
            model: None,
            done: None,
            just_added: false,
            picking: None,
            filter: text_input(window, cx, "", tr("Filter by name or ID")),
            identities: RefCell::default(),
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
        self.identities.get_mut().clear();
        self.model = None;
        self.done = None;
        self.picking = None;
    }

    /// Whether there is a person to compare again.
    pub fn tree_changed(&mut self) -> bool {
        self.identities.get_mut().clear();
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
    /// What tells a person of the user's tree from others of the same name.
    pub fn identity(&self, handle: &str, cx: &App) -> Option<Rc<Identity>> {
        let tree = self.tree.tree(cx)?;
        self.browser.identities.borrow_mut().get(&tree.db, handle)
    }

    /// Look at what the browser sent, and show the next person when nobody is shown.
    fn follow_browser(&mut self, cx: &mut Context<Self>) {
        let open = self.tree.tree(cx);
        let open = open.map(|tree| (tree.path.clone(), tree.title.clone()));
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

    /// Look for a relative in the tree, among the people of their name when it has some.
    pub(crate) fn pick_relative(
        &mut self,
        theirs: &Handle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(&self.browser.picking, Some(Picking::Relative(h, _)) if h == theirs) {
            self.browser.picking = None;
            return cx.notify();
        }
        let Some(tree) = self.tree.tree(cx) else {
            return;
        };
        let Some(model) = &self.browser.model else {
            return;
        };
        let Some(relative) = model.plan.family.iter().find(|r| r.theirs == *theirs) else {
            return;
        };
        let excluded = model.excluded(tree, relative);
        let person = model
            .received
            .theirs
            .db
            .get_person_from_handle(theirs)
            .unwrap_or_default();
        let name = person.get_primary_name();
        let given = name.get_first_name().split([' ', '-']).next();
        let surname = name.get_surname();
        let text = [format!("{} {surname}", given.unwrap_or_default()), surname]
            .into_iter()
            .find(|text| {
                let mut people = tree.people.iter();
                people.any(|row| !excluded.contains(&row.row.handle) && row.matches(text))
            })
            .unwrap_or_default();
        self.browser.picking = Some(Picking::Relative(theirs.clone(), excluded));
        self.browser.filter.clone().update(cx, |state, cx| {
            state.set_value(text, window, cx);
            state.focus(window, cx);
        });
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
                let received = received.map_err(|e| Failure(crate::tools::compare::failure(&e)))?;
                state.model = Some(ReceivedModel::new(received, tree));
                state.picking = None;
                Ok(None)
            }
            ToolRequest::ReceivedRelative(theirs, whom) => {
                if let Some(model) = &mut state.model {
                    model.relative_is(tree, theirs.clone(), whom.clone());
                }
                state.picking = None;
                Ok(None)
            }
            ToolRequest::ReceivedPlan(whom) => {
                if let Some(model) = &mut state.model {
                    model.compared(tree, whom.clone());
                }
                state.picking = None;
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
