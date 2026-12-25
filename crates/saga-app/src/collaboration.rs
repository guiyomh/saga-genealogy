//! A tree shared with other computers of the local network (a Saga addition, `port/notes.md`, M9): this window shares its tree, or shows the one another computer shares. What passes between them is `saga_net::share`; how it looks is `crate::collaboration_view`.
//!
//! The guest's window shows a copy of the tree's file, read-only, in the cache; a new copy takes its place each time the tree changes, and it is deleted at the end of the visit.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{Context, Entity, PromptLevel, Window};
use gpui_component::input::{InputEvent, InputState};
use saga_net::share::client::{Entry, GuestEvent, Membership, Visit};
use saga_net::share::server::{Guest, Host, HostEvent};
use saga_net::share::{self, ShareError};
use serde_json::{Map, Value, json};

use crate::editor::{text_input, value};
use crate::i18n::tr;
use crate::session;
use crate::shell::Workspace;

/// Between two looks at what the other computers did.
const POLL: Duration = Duration::from_millis(100);
/// The looks between two checks that the shared tree has changed.
const CHANGE_POLLS: usize = 10;
/// The looks during which a message stays.
const TOAST_POLLS: usize = 70;

/// What is kept from one session to the next, in `sharing.json` of the user's data: it holds keys, so only the user may read it.
#[derive(Debug, Default)]
struct Store {
    /// The user's name for the others, once given.
    name: Option<String>,
    /// The guests of each tree, by the path of its file.
    guests: Map<String, Value>,
    /// The trees joined, the last first.
    joined: Vec<Membership>,
}

impl Store {
    fn path() -> PathBuf {
        Path::new(&saga_calc::config::user_dirs().user_data).join("sharing.json")
    }

    fn load() -> Self {
        let text = std::fs::read_to_string(Self::path()).unwrap_or_default();
        let data: Value = serde_json::from_str(&text).unwrap_or_default();
        Store {
            name: data["name"].as_str().map(str::to_owned),
            guests: data["guests"].as_object().cloned().unwrap_or_default(),
            joined: data["joined"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Membership::from_json)
                .collect(),
        }
    }

    fn save(&self) {
        let joined: Vec<Value> = self.joined.iter().map(Membership::to_json).collect();
        let data = json!({"name": self.name, "guests": self.guests, "joined": joined});
        if let Err(error) = write_private(&Self::path(), &data.to_string()) {
            log::error!("{}: {error}", Self::path().display());
        }
    }

    fn guests(&self, path: &Path) -> Vec<Guest> {
        let guests = self.guests.get(&*path.to_string_lossy());
        let guests = guests.and_then(Value::as_array).into_iter().flatten();
        guests.filter_map(Guest::from_json).collect()
    }

    fn keep_guests(&mut self, path: &Path, guests: &[Guest]) {
        let guests: Vec<Value> = guests.iter().map(Guest::to_json).collect();
        self.guests
            .insert(path.to_string_lossy().into_owned(), guests.into());
        self.save();
    }

    fn keep_membership(&mut self, member: Membership) {
        self.joined.retain(|m| m.id != member.id);
        self.joined.insert(0, member);
        self.save();
    }

    fn forget(&mut self, id: &str) {
        self.joined.retain(|m| m.id != id);
        self.save();
    }
}

/// Write a file that only the user may read, in place of the earlier one at once.
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let new = path.with_extension("json.new");
    let _ = std::fs::remove_file(&new);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(&new)?.write_all(text.as_bytes())?;
    std::fs::rename(&new, path)
}

/// This window shares its tree.
pub(crate) struct Sharing {
    pub(crate) host: Arc<Host>,
    path: PathBuf,
    pub(crate) title: String,
    /// `DbGeneric::has_changed` at the last look.
    changes: Option<u64>,
}

/// This window visits the tree of another computer.
pub(crate) struct Visiting {
    visit: Visit,
    dir: PathBuf,
    /// The address as it is shown.
    pub(crate) address: String,
    pub(crate) member: Option<Membership>,
    pub(crate) people: Vec<String>,
    /// The connection is lost, or not there yet.
    pub(crate) waiting: bool,
    /// The connection was lost since the tree was last read.
    lost: bool,
    /// The tree is shown.
    pub(crate) shown: bool,
    /// The copy being read; an older one that ends its reading is dropped.
    reading: Option<PathBuf>,
}

impl Visiting {
    /// The owner of the tree.
    pub(crate) fn host(&self) -> &str {
        self.member.as_ref().map_or("", |m| m.host.as_str())
    }
}

pub(crate) enum Role {
    Alone,
    Host(Sharing),
    Guest(Visiting),
}

/// A dialog of the collaboration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollaborationDialog {
    /// Start sharing the open tree.
    Share,
    /// The address, the guests; the user's name is being changed.
    Manage { renaming: bool },
    /// Before the end of the sharing.
    Stop,
    /// The form to join a tree.
    Join,
    /// The connection is being made.
    Connecting,
    /// The visit ended without the guest asking for it.
    Ended {
        host: String,
        title: String,
        revoked: bool,
    },
}

/// The state of the collaboration of a window.
pub struct Collaboration {
    store: Store,
    pub(crate) role: Role,
    pub(crate) dialog: Option<CollaborationDialog>,
    pub(crate) error: Option<String>,
    /// What just happened, for a few seconds.
    pub(crate) toast: Option<String>,
    toast_polls: usize,
    /// The address to give the others, looked at when the window that shows it opens.
    pub(crate) address: Option<String>,
    pub(crate) name: Entity<InputState>,
    pub(crate) invited: Entity<InputState>,
    pub(crate) join_address: Entity<InputState>,
    pub(crate) join_code: Entity<InputState>,
    /// The number of the sharing or visit: what comes from an earlier one is dropped.
    session: usize,
    /// The tree of the visit is taking the place of the one shown: the visit goes on.
    replacing: bool,
}

impl Collaboration {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let mut input = |placeholder: String| text_input(window, cx, "", placeholder);
        let name = input(String::new());
        let invited = input(tr("Their first name"));
        let join_address = input("192.168.1.20".to_owned());
        let join_code = input("K7M-42P".to_owned());
        for field in [&name, &invited, &join_address, &join_code] {
            cx.subscribe_in(field, window, |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.confirm_collaboration(window, cx);
                }
            })
            .detach();
        }
        remove_old_copies();
        Collaboration {
            store: Store::load(),
            role: Role::Alone,
            dialog: None,
            error: None,
            toast: None,
            toast_polls: 0,
            address: None,
            name,
            invited,
            join_address,
            join_code,
            session: 0,
            replacing: false,
        }
    }

    pub fn dialog(&self) -> Option<&CollaborationDialog> {
        self.dialog.as_ref()
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The host of the tree being shared.
    pub fn sharing(&self) -> Option<&Arc<Host>> {
        match &self.role {
            Role::Host(sharing) => Some(&sharing.host),
            _ => None,
        }
    }

    /// The people of the tree visited, its owner first, once it is shown.
    pub fn visiting(&self) -> Option<&[String]> {
        match &self.role {
            Role::Guest(visit) if visit.shown => Some(&visit.people),
            _ => None,
        }
    }

    /// Whether the tree shown is another computer's and the connection is lost.
    pub fn cut(&self) -> bool {
        matches!(&self.role, Role::Guest(visit) if visit.shown && visit.waiting)
    }

    /// The trees joined before, the last first.
    pub fn joined(&self) -> &[Membership] {
        &self.store.joined
    }

    pub fn name_field(&self) -> &Entity<InputState> {
        &self.name
    }

    pub fn invited_field(&self) -> &Entity<InputState> {
        &self.invited
    }

    /// The address and the code to join a tree.
    pub fn join_fields(&self) -> (&Entity<InputState>, &Entity<InputState>) {
        (&self.join_address, &self.join_code)
    }
}

/// Where the copies of the visited trees are, a folder for each visit.
fn copies_dir() -> PathBuf {
    Path::new(&saga_calc::config::user_dirs().user_cache).join("shared")
}

/// Delete the copies a Saga that did not end well left: those of another day, for another Saga may be open.
fn remove_old_copies() {
    let day = Duration::from_secs(24 * 3600);
    for entry in std::fs::read_dir(copies_dir())
        .into_iter()
        .flatten()
        .flatten()
    {
        let modified = entry.metadata().and_then(|m| m.modified());
        if modified.is_ok_and(|time| time.elapsed().is_ok_and(|age| age > day)) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// A new folder for the copies of one visit, that only the user may read.
fn new_copies_dir() -> std::io::Result<PathBuf> {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = copies_dir().join(format!("{}-{next}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(dir)
}

/// The name the others see: the one given before, else the researcher's of the preferences, else the account's.
fn default_name(store: &Store) -> String {
    let researcher = || {
        let value = saga_calc::config::config()
            .get("researcher.researcher-name")
            .ok()?;
        value.as_str().map(str::to_owned)
    };
    // An account is often a first name in small letters.
    let account = || {
        let account = std::env::var("USER").or_else(|_| std::env::var("USERNAME"));
        let account = account.ok()?;
        let mut letters = account.chars();
        let first = letters.next()?.to_uppercase();
        Some(first.chain(letters).collect::<String>())
    };
    let given = store.name.clone().or_else(researcher);
    given
        .filter(|name| !name.trim().is_empty())
        .or_else(account)
        .unwrap_or_default()
}

/// Why a tree could not be joined, for the form.
fn join_error(error: &ShareError) -> String {
    match error {
        ShareError::Address => tr("This address is not complete."),
        ShareError::Version => {
            tr("The other computer has another version of Saga. Install the same one on both.")
        }
        ShareError::Code => tr(
            "This code does not open the tree. Check it, or ask for a new one: a code serves only once.",
        ),
        ShareError::Revoked => tr("You are not invited to this tree any more. Ask for a new code."),
        ShareError::Stopped => tr("The tree is not shared any more."),
        ShareError::Unreachable(_) => tr("The other computer does not answer."),
        ShareError::Failed(message) => tr("The tree could not be read: %s").replace("%s", message),
    }
}

impl Workspace {
    pub fn collaboration(&self) -> &Collaboration {
        &self.collaboration
    }

    fn set_field(
        &mut self,
        field: fn(&Collaboration) -> &Entity<InputState>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = text.to_owned();
        field(&self.collaboration)
            .clone()
            .update(cx, |state, cx| state.set_value(text, window, cx));
    }

    /// Open a dialog of the collaboration, or close the one shown.
    pub fn show_collaboration(
        &mut self,
        dialog: Option<CollaborationDialog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use CollaborationDialog::{Join, Manage, Share};
        self.collaboration.error = None;
        if matches!(dialog, Some(Share | Join | Manage { renaming: true })) {
            let name = default_name(&self.collaboration.store);
            self.set_field(|c| &c.name, &name, window, cx);
        }
        if let (Some(Manage { .. }), Role::Host(sharing)) = (&dialog, &self.collaboration.role) {
            let port = sharing.host.port();
            self.collaboration.address = share::local_address().map(|ip| {
                let address = std::net::SocketAddr::new(ip, port).to_string();
                share::show_address(&address).to_owned()
            });
        }
        // The first field to fill has the keyboard.
        let state = &self.collaboration;
        let field = match &dialog {
            Some(Share | Manage { renaming: true }) => Some(&state.name),
            Some(Manage { renaming: false }) => Some(&state.invited),
            Some(Join) if value(&state.name, cx).is_empty() => Some(&state.name),
            Some(Join) => Some(&state.join_address),
            _ => None,
        };
        if let Some(field) = field.cloned() {
            field.update(cx, |state, cx| state.focus(window, cx));
        }
        self.collaboration.dialog = dialog;
        cx.notify();
    }

    /// The main button of the dialog shown, or Enter in one of its fields.
    pub fn confirm_collaboration(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.collaboration.dialog {
            Some(CollaborationDialog::Share) => self.start_sharing(window, cx),
            Some(CollaborationDialog::Manage { renaming: true }) => self.rename_host(window, cx),
            Some(CollaborationDialog::Manage { renaming: false }) => self.invite(window, cx),
            Some(CollaborationDialog::Stop) => self.stop_sharing(window, cx),
            Some(CollaborationDialog::Join) => self.join_from_form(window, cx),
            Some(CollaborationDialog::Ended { .. }) => self.show_collaboration(None, window, cx),
            Some(CollaborationDialog::Connecting) | None => {}
        }
    }

    /// The name typed, kept for the next times; `None`, with a message, when it is empty.
    fn take_name(&mut self, cx: &mut Context<Self>) -> Option<String> {
        let name = value(&self.collaboration.name, cx).trim().to_owned();
        if name.is_empty() {
            self.collaboration.error = Some(tr("Type your name: the others see it."));
            cx.notify();
            return None;
        }
        self.collaboration.store.name = Some(name.clone());
        self.collaboration.store.save();
        Some(name)
    }

    fn start_sharing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Role::Alone = self.collaboration.role else {
            return;
        };
        let Some(tree) = &self.tree else {
            return;
        };
        let (path, title, changes) = (tree.path.clone(), tree.title.clone(), tree.db.has_changed);
        let Some(name) = self.take_name(cx) else {
            return;
        };
        let (tx, events) = mpsc::channel();
        let tx = Mutex::new(tx);
        let file = path.clone();
        let host = Host::start(
            &name,
            &title,
            self.collaboration.store.guests(&path),
            share::PORT,
            Box::new(move || saga_usecases::tree::shared_bytes(&file)),
            Box::new(move |event| {
                let _ = tx.lock().map(|tx| tx.send(event));
            }),
        );
        let host = match host {
            Ok(host) => host,
            Err(error) => {
                self.collaboration.error = Some(error.to_string());
                return cx.notify();
            }
        };
        self.collaboration.role = Role::Host(Sharing {
            host,
            path,
            title,
            changes: Some(changes),
        });
        self.follow(events, Self::host_event, window, cx);
        self.show_collaboration(
            Some(CollaborationDialog::Manage { renaming: false }),
            window,
            cx,
        );
    }

    /// Look at the events of a sharing or a visit until another one begins.
    fn follow<E: 'static>(
        &mut self,
        events: Receiver<E>,
        apply: fn(&mut Self, E, &mut Window, &mut Context<Self>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.collaboration.session += 1;
        let session = self.collaboration.session;
        cx.spawn_in(window, async move |this, cx| {
            let mut polls = 0;
            loop {
                cx.background_executor().timer(POLL).await;
                polls += 1;
                let going = this.update_in(cx, |this, window, cx| {
                    for event in events.try_iter() {
                        if this.collaboration.session == session {
                            apply(this, event, window, cx);
                        }
                    }
                    if this.collaboration.session != session {
                        return false;
                    }
                    if polls % CHANGE_POLLS == 0 {
                        this.tell_changes();
                    }
                    this.age_toast(cx);
                    true
                });
                if !going.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    fn toast(&mut self, text: String, cx: &mut Context<Self>) {
        self.collaboration.toast = Some(text);
        self.collaboration.toast_polls = TOAST_POLLS;
        cx.notify();
    }

    fn age_toast(&mut self, cx: &mut Context<Self>) {
        if self.collaboration.toast.is_some() {
            self.collaboration.toast_polls -= 1;
            if self.collaboration.toast_polls == 0 {
                self.collaboration.toast = None;
                cx.notify();
            }
        }
    }

    /// Tell the guests when the tree has changed since the last look.
    fn tell_changes(&mut self) {
        let Role::Host(sharing) = &mut self.collaboration.role else {
            return;
        };
        // During an import the tree is closed: told once it is back.
        let changes = self.tree.as_ref().map(|tree| tree.db.has_changed);
        if changes != sharing.changes {
            if changes.is_some() {
                sharing.host.changed();
            }
            sharing.changes = changes;
        }
    }

    fn host_event(&mut self, event: HostEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Role::Host(sharing) = &self.collaboration.role else {
            return;
        };
        match event {
            HostEvent::Joined(name) => {
                self.toast(tr("%s has joined your tree").replace("%s", &name), cx);
            }
            HostEvent::Left(name) => {
                self.toast(tr("%s is no longer connected").replace("%s", &name), cx);
            }
            HostEvent::Guests => {
                let guests = sharing.host.saved_guests();
                let path = sharing.path.clone();
                self.collaboration.store.keep_guests(&path, &guests);
            }
        }
        cx.notify();
    }

    /// Invite the person whose name is typed.
    pub fn invite(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = value(&self.collaboration.invited, cx).trim().to_owned();
        let Some(host) = self.collaboration.sharing().cloned() else {
            return;
        };
        if name.is_empty() {
            self.collaboration.error = Some(tr("Type the first name of the person to invite."));
            return cx.notify();
        }
        self.collaboration.error = host.invite(&name).err().map(|error| error.to_string());
        self.set_field(|c| &c.invited, "", window, cx);
        cx.notify();
    }

    pub(crate) fn renew_guest(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(host) = self.collaboration.sharing() {
            self.collaboration.error = host.renew(id).err().map(|error| error.to_string());
        }
        cx.notify();
    }

    /// Take a guest's access away.
    pub fn revoke_guest(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(host) = self.collaboration.sharing() {
            host.revoke(id);
        }
        cx.notify();
    }

    fn rename_host(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.take_name(cx) else {
            return;
        };
        if let Some(host) = self.collaboration.sharing() {
            host.rename(&name);
        }
        let dialog = CollaborationDialog::Manage { renaming: false };
        self.show_collaboration(Some(dialog), window, cx);
    }

    fn stop_sharing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.end_collaboration();
        self.show_collaboration(None, window, cx);
    }

    /// Join the tree of the form.
    fn join_from_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.take_name(cx).is_none() {
            return;
        }
        let Some(address) = share::parse_address(&value(&self.collaboration.join_address, cx))
        else {
            self.collaboration.error = Some(join_error(&ShareError::Address));
            return cx.notify();
        };
        let code = value(&self.collaboration.join_code, cx).trim().to_owned();
        // Someone who joined this address before may leave the code out.
        let mut joined = self.collaboration.joined().iter();
        let known = joined.find(|member| member.address == address);
        let entry = match (code.is_empty(), known) {
            (true, Some(member)) => Entry::Member(member.clone()),
            (true, None) => {
                self.collaboration.error = Some(tr("Type the code you were given."));
                return cx.notify();
            }
            (false, _) => Entry::Code { address, code },
        };
        self.ask_before_joining(entry, window, cx);
    }

    /// Come back to a tree joined before.
    pub fn rejoin(&mut self, member: Membership, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_before_joining(Entry::Member(member), window, cx);
    }

    /// Forget a tree joined before.
    pub fn forget_joined(&mut self, id: &str, cx: &mut Context<Self>) {
        self.collaboration.store.forget(id);
        cx.notify();
    }

    /// Join a tree, after a question when that would lose unsaved input.
    fn ask_before_joining(&mut self, entry: Entry, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_unsaved_input(cx) {
            return self.join(entry, window, cx);
        }
        let answer = window.prompt(
            PromptLevel::Warning,
            &tr("Join another tree without saving?"),
            Some(&tr(
                "What you typed in the open tree and did not save will be lost.",
            )),
            &[tr("Join without saving").as_str(), tr("Cancel").as_str()],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(0) = answer.await {
                let _ = this.update_in(cx, |this, window, cx| this.join(entry, window, cx));
            }
        })
        .detach();
    }

    fn join(&mut self, entry: Entry, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.collaboration.role, Role::Alone) || self.importing.is_some() {
            return;
        }
        let dir = match new_copies_dir() {
            Ok(dir) => dir,
            Err(error) => {
                self.collaboration.error = Some(error.to_string());
                return cx.notify();
            }
        };
        let (address, member) = match &entry {
            Entry::Code { address, .. } => (address.clone(), None),
            Entry::Member(member) => (member.address.clone(), Some(member.clone())),
        };
        let name = default_name(&self.collaboration.store);
        let (tx, events) = mpsc::channel();
        let visit = Visit::start(
            entry,
            &name,
            &dir,
            Box::new(move |event| {
                let _ = tx.send(event);
            }),
        );
        self.collaboration.role = Role::Guest(Visiting {
            visit,
            dir,
            address: share::show_address(&address).to_owned(),
            member,
            people: Vec::new(),
            waiting: false,
            lost: false,
            shown: false,
            reading: None,
        });
        self.follow(events, Self::guest_event, window, cx);
        self.show_collaboration(Some(CollaborationDialog::Connecting), window, cx);
    }

    fn guest_event(&mut self, event: GuestEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Role::Guest(visit) = &mut self.collaboration.role else {
            return;
        };
        match event {
            GuestEvent::Waiting(error) => {
                log::info!("shared tree: {error:?}");
                visit.waiting = true;
                visit.lost = true;
            }
            GuestEvent::Member(member) => {
                visit.member = Some(member.clone());
                self.collaboration.store.keep_membership(member);
            }
            GuestEvent::People(people) => {
                visit.waiting = false;
                visit.people = people;
            }
            GuestEvent::Tree(path) => {
                visit.waiting = false;
                visit.reading = Some(path.clone());
                self.read_copy(path, window, cx);
            }
            GuestEvent::Ended(error) => self.visit_ended(&error, window, cx),
        }
        cx.notify();
    }

    /// Read a copy of the tree on a background thread, then show it.
    fn read_copy(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let (tx, rx) = mpsc::channel();
        let file = path.clone();
        std::thread::spawn(move || {
            let _ = tx.send(session::read_shared_tree(&file));
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = loop {
                match rx.try_recv() {
                    Ok(result) => break result,
                    Err(mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(10))
                            .await;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => return,
                }
            };
            let _ = this.update_in(cx, |this, window, cx| {
                match &mut this.collaboration.role {
                    Role::Guest(visit) if visit.reading.as_ref() == Some(&path) => {
                        visit.reading = None;
                    }
                    _ => {
                        let _ = std::fs::remove_file(&path);
                        return;
                    }
                }
                match result.and_then(session::open_prepared) {
                    Ok(tree) => this.show_copy(tree, window, cx),
                    Err(error) => {
                        this.visit_ended(&ShareError::Failed(error.message()), window, cx);
                    }
                }
            });
        })
        .detach();
    }

    /// Show a copy of the visited tree, in place of the earlier one or of the user's own tree.
    fn show_copy(&mut self, tree: session::Tree, window: &mut Window, cx: &mut Context<Self>) {
        let Role::Guest(visit) = &mut self.collaboration.role else {
            return tree.close();
        };
        let first = !std::mem::replace(&mut visit.shown, true);
        let lost = std::mem::replace(&mut visit.lost, false);
        let earlier = self.tree.as_ref().map(|tree| tree.path.clone());
        let selected = self.selected().map(str::to_owned);
        self.collaboration.replacing = true;
        self.set_tree(tree, window, cx);
        self.collaboration.replacing = false;
        if first {
            self.show_collaboration(None, window, cx);
            self.toast(tr("You are connected. You can read the whole tree."), cx);
            return;
        }
        if let Some(earlier) = earlier {
            let _ = std::fs::remove_file(earlier);
        }
        let person = saga_db::dbconst::ObjKey::Person;
        if let Some(selected) = selected
            && let Some(tree) = &self.tree
            && tree.db.has_handle(person, &selected)
        {
            self.select(&selected, cx);
        }
        let text = if lost {
            tr("The connection is back, and the tree is up to date.")
        } else {
            tr("The tree has just changed: it is up to date here.")
        };
        self.toast(text, cx);
    }

    /// The visit is over, and not by the guest.
    fn visit_ended(&mut self, error: &ShareError, window: &mut Window, cx: &mut Context<Self>) {
        let Role::Guest(visit) = &self.collaboration.role else {
            return;
        };
        let shown = visit.shown;
        let member = visit.member.clone();
        // What this computer keeps opens nothing any more.
        if let (ShareError::Revoked, Some(member)) = (error, &member) {
            self.collaboration.store.forget(&member.id);
        }
        self.leave_shared(window, cx);
        let member = member.filter(|_| shown);
        let dialog = match (error, member) {
            (ShareError::Stopped | ShareError::Revoked, Some(member)) => {
                CollaborationDialog::Ended {
                    host: member.host,
                    title: member.title,
                    revoked: *error == ShareError::Revoked,
                }
            }
            _ => CollaborationDialog::Join,
        };
        let form = dialog == CollaborationDialog::Join;
        self.show_collaboration(Some(dialog), window, cx);
        if form {
            self.collaboration.error = Some(join_error(error));
        }
    }

    /// Leave the shared tree, or stop trying to join it: back to the welcome screen when it is shown.
    pub fn leave_shared(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Role::Guest(visit) = &self.collaboration.role else {
            return;
        };
        if visit.shown {
            self.close_tree(cx);
            window.set_window_title("Saga");
        }
        self.end_collaboration();
        self.show_collaboration(None, window, cx);
    }

    pub(crate) fn retry_shared(&mut self) {
        if let Role::Guest(visit) = &self.collaboration.role {
            visit.visit.retry();
        }
    }

    /// Stop sharing or visiting, without a word to the user.
    pub(crate) fn end_collaboration(&mut self) {
        self.collaboration.session += 1;
        self.collaboration.toast = None;
        match std::mem::replace(&mut self.collaboration.role, Role::Alone) {
            Role::Alone => {}
            Role::Host(sharing) => {
                sharing.host.stop();
                let guests = sharing.host.saved_guests();
                self.collaboration.store.keep_guests(&sharing.path, &guests);
            }
            Role::Guest(visit) => {
                visit.visit.leave();
                let _ = std::fs::remove_dir_all(&visit.dir);
            }
        }
    }

    /// The tree has closed: its sharing stops with it, and so does a visit, unless its next copy follows.
    pub(crate) fn tree_left(&mut self) {
        let own = match &self.collaboration.role {
            Role::Host(_) => true,
            Role::Guest(visit) => visit.shown,
            Role::Alone => false,
        };
        if own && !self.collaboration.replacing {
            self.collaboration.dialog = None;
            self.end_collaboration();
        }
    }

    /// A tree opens at `path`: a sharing that an import left open goes on only for the same tree.
    pub(crate) fn keep_sharing_only(&mut self, path: &Path) {
        if let Role::Host(sharing) = &self.collaboration.role
            && sharing.path != path
        {
            self.end_collaboration();
        }
    }
}
