//! A tree shared with other computers of the local network (a Saga addition, `port/notes.md`, M9): this window shares its tree, or shows the one another computer shares. What passes between them is `saga_net::share`; how it looks is `crate::collaboration_view`.
//!
//! The guest's window shows a copy of the tree's file, in the cache, deleted at the end of the visit. The changes of the others are written on it as they come (`crate::joint_editing`); a new copy, read when the connection comes back or when a tool changed the whole tree, only gives what differs.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{Context, Entity, PromptLevel, Window};
use gpui_component::input::{InputEvent, InputState};
use saga_db::changes::{Change, ObjectChange};
use saga_db::sqlite::SqliteStorage;
use saga_net::share::client::{Entry, GuestEvent, Membership, Visit};
use saga_net::share::server::{Guest, Host, HostEvent};
use saga_net::share::{self, Lock, ShareError};
use serde_json::{Map, Value, json};

use crate::editor::{text_input, value};
use crate::i18n::tr;
use crate::joint_editing::{Holding, Link};
use crate::session;
use crate::shared_media::{HostMedia, MediaCopies};
use crate::shell::Workspace;
use crate::thumbnails::SHARED_DIR;

/// Between two looks at what the other computers did.
const POLL: Duration = Duration::from_millis(25);
/// The looks between two checks of what is edited here, of the settings of the shared tree, and of the typing.
const HOLD_POLLS: usize = 4;
const CHANGE_POLLS: usize = 40;
const TYPING_POLLS: usize = 200;
/// The looks between two checks of the media files that came, and between two readings of a list that shows them.
const MEDIA_POLLS: usize = 16;
const LIST_POLLS: usize = 160;
/// The looks during which a message stays.
const TOAST_POLLS: usize = 280;

/// What is kept from one session to the next, in `sharing.json` of the user's data: it holds keys, so only the user may read it.
#[derive(Debug, Default)]
struct Store {
    /// The user's name for the others, once given.
    name: Option<String>,
    /// The guests of each tree, by the path of its file.
    guests: Map<String, Value>,
    /// The trees joined, the last first.
    joined: Vec<Membership>,
    /// The file is there and could not be read: it is not written over with what this session knows, which is less.
    unreadable: bool,
}

impl Store {
    fn path() -> PathBuf {
        Path::new(&saga_calc::config::user_dirs().user_data).join("sharing.json")
    }

    fn load() -> Self {
        Self::load_from(&Self::path())
    }

    /// The store of the file at `path`; an empty one when there is no file yet. A file that cannot be read is left alone, and one that is not what Saga wrote is kept aside, beside it, before a new one takes its place: both held the keys of the trees joined, which an empty store written over them would lose.
    fn load_from(path: &Path) -> Self {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Store::default();
            }
            Err(error) => {
                log::error!("{}: {error}", path.display());
                return Store {
                    unreadable: true,
                    ..Store::default()
                };
            }
        };
        let data: Value = match serde_json::from_str(&text) {
            Ok(data) => data,
            Err(error) => {
                let aside = path.with_extension("json.damaged");
                log::error!("{}: {error}; kept as {}", path.display(), aside.display());
                return Store {
                    unreadable: std::fs::rename(path, &aside).is_err(),
                    ..Store::default()
                };
            }
        };
        Store {
            unreadable: false,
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
        self.save_to(&Self::path());
    }

    fn save_to(&self, path: &Path) {
        if self.unreadable {
            return;
        }
        let joined: Vec<Value> = self.joined.iter().map(Membership::to_json).collect();
        let data = json!({"name": self.name, "guests": self.guests, "joined": joined});
        if let Err(error) = write_private(path, &data.to_string()) {
            log::error!("{}: {error}", path.display());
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
    pub(crate) media: Arc<HostMedia>,
    path: PathBuf,
    pub(crate) title: String,
    /// What is not told change by change, at the last look (`DbGeneric::shared_settings`).
    settings: Option<Value>,
}

/// This window visits the tree of another computer.
pub(crate) struct Visiting {
    pub(crate) visit: Rc<Visit>,
    pub(crate) events: Rc<Receiver<GuestEvent>>,
    pub(crate) link: Rc<RefCell<Link>>,
    dir: PathBuf,
    /// The media files of the tree.
    pub(crate) media: MediaCopies,
    /// Some came since the lists were read.
    media_came: bool,
    /// The address as it is shown.
    pub(crate) address: String,
    pub(crate) member: Option<Membership>,
    pub(crate) people: Vec<String>,
    /// The connection is lost, or not there yet.
    pub(crate) waiting: bool,
    /// The connection was lost since the tree was last read.
    lost: bool,
    /// The owner stopped sharing, or took the access away, while something was being typed here.
    pub(crate) ended: Option<ShareError>,
    /// The tree is shown.
    pub(crate) shown: bool,
    /// The copy being read; an older one that ends its reading is dropped.
    pub(crate) reading: Option<PathBuf>,
    /// The changes to write once the copy is read, with their number and who made them.
    pending: VecDeque<(u64, String, Change)>,
    /// The number of the last change written on the copy.
    pub(crate) number: u64,
    /// The guest may change the tree.
    pub(crate) write: bool,
    /// Who is editing what, this guest too.
    pub(crate) locks: Vec<Lock>,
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
    Guest(Box<Visiting>),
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
        /// Something typed was not saved: the tree stays on the screen.
        typing: bool,
    },
    /// Someone else changed the same things as this user (`crate::joint_editing`).
    Choose,
}

/// A copy of the visited tree as it was read.
enum Copy {
    Tree(Box<session::PreparedTree>),
    /// What to change in the one shown.
    Differences(Vec<ObjectChange>),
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
    pub(crate) join_address: Entity<InputState>,
    pub(crate) join_code: Entity<InputState>,
    /// What the editors of this window hold.
    pub(crate) holding: Holding,
    /// The number of the sharing or visit: what comes from an earlier one is dropped.
    session: usize,
    /// The tree visited has just been shown.
    first: bool,
}

impl Collaboration {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let mut input = |placeholder: String| text_input(window, cx, "", placeholder);
        let name = input(String::new());
        let join_address = input("192.168.1.20".to_owned());
        let join_code = input("K7M-42P".to_owned());
        for field in [&name, &join_address, &join_code] {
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
            join_address,
            join_code,
            holding: Holding::default(),
            session: 0,
            first: false,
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
            "This code does not open the tree. Check it: there is a new one each time the tree is shared.",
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
            Some(CollaborationDialog::Manage { renaming: false }) => {
                self.show_collaboration(None, window, cx)
            }
            Some(CollaborationDialog::Stop) => self.stop_sharing(window, cx),
            Some(CollaborationDialog::Join) => self.join_from_form(window, cx),
            Some(CollaborationDialog::Ended { .. }) => self.show_collaboration(None, window, cx),
            Some(CollaborationDialog::Choose) => self.save_choices(window, cx),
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
        let (path, title) = (tree.path.clone(), tree.title.clone());
        let settings = tree.db.shared_settings();
        let media = Arc::new(HostMedia::new(&tree.db));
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
            Box::new({
                let media = Arc::clone(&media);
                move |path| media.find(path)
            }),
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
            media,
            path,
            title,
            settings: Some(settings),
        });
        self.watch_tree();
        self.follow(Rc::new(events), Self::host_event, window, cx);
        self.show_collaboration(
            Some(CollaborationDialog::Manage { renaming: false }),
            window,
            cx,
        );
    }

    /// Look at the events of a sharing or a visit until another one begins.
    fn follow<E: 'static>(
        &mut self,
        events: Rc<Receiver<E>>,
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
                    // One at a time: what an event does may read the next ones.
                    while let Ok(event) = events.try_recv() {
                        if this.collaboration.session == session {
                            apply(this, event, window, cx);
                        }
                    }
                    if this.collaboration.session != session {
                        return false;
                    }
                    if polls % HOLD_POLLS == 0 {
                        this.hold_what_is_edited(cx);
                    }
                    if polls % CHANGE_POLLS == 0 {
                        this.tell_settings();
                    }
                    if polls % MEDIA_POLLS == 0 {
                        this.show_media_that_came(polls % LIST_POLLS == 0, cx);
                    }
                    if polls % TYPING_POLLS == 0 {
                        this.watch_typing(cx);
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

    pub(crate) fn toast(&mut self, text: String, cx: &mut Context<Self>) {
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

    /// Tell the guests when the settings of the tree have changed since the last look, or the whole tree by an import, which closes it meanwhile.
    fn tell_settings(&mut self) {
        let Role::Host(sharing) = &mut self.collaboration.role else {
            return;
        };
        if let Some(tree) = &self.tree {
            sharing.media.look(&tree.db);
        }
        let settings = self.tree.as_ref().map(|tree| tree.db.shared_settings());
        if settings != sharing.settings {
            if settings.is_some() {
                sharing.host.changed();
            }
            sharing.settings = settings;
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
            HostEvent::Locks => {}
            HostEvent::Change(proposal) => self.write_proposal(&proposal, cx),
        }
        cx.notify();
    }

    /// Give another code to those who are not there yet.
    pub fn renew_code(&mut self, cx: &mut Context<Self>) {
        if let Some(host) = self.collaboration.sharing() {
            self.collaboration.error = host.renew_code().err().map(|error| error.to_string());
        }
        cx.notify();
    }

    /// Let a guest change the tree, or only read it.
    pub fn allow_guest(&mut self, id: &str, write: bool, cx: &mut Context<Self>) {
        if let Some(host) = self.collaboration.sharing().cloned() {
            let done = host.allow(id, write);
            self.code_changed(done, !write, cx);
        }
    }

    /// Take a guest's access away.
    pub fn revoke_guest(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(host) = self.collaboration.sharing().cloned() {
            let done = host.revoke(id);
            self.code_changed(done, true, cx);
        }
    }

    fn code_changed(&mut self, done: std::io::Result<()>, changed: bool, cx: &mut Context<Self>) {
        self.collaboration.error = done.err().map(|error| error.to_string());
        if changed && self.collaboration.error.is_none() {
            let text = tr("The code has changed: the earlier one does not open the tree any more.");
            self.toast(text, cx);
        }
        cx.notify();
    }

    /// On a guest's computer, the media files on the screen are copied first.
    pub(crate) fn want_media<'a>(&self, paths: impl DoubleEndedIterator<Item = &'a str>) {
        if let Role::Guest(visit) = &self.collaboration.role {
            visit.media.want(paths);
        }
    }

    /// Show the media files copied since the last look; the lists less often, for they are read whole.
    fn show_media_that_came(&mut self, lists: bool, cx: &mut Context<Self>) {
        let Role::Guest(visit) = &mut self.collaboration.role else {
            return;
        };
        if !visit.shown {
            return;
        }
        let came = visit.media.arrived();
        visit.media_came |= !came.is_empty();
        let lists = lists && std::mem::take(&mut visit.media_came);
        if !came.is_empty() || lists {
            self.media_came(&came, lists, cx);
        }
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
            (false, known) => Entry::Code {
                known: known.cloned(),
                address,
                code,
            },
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
        let media = MediaCopies::start(&visit.media(), dir.join(SHARED_DIR));
        let media = match media {
            Ok(media) => media,
            Err(error) => {
                self.collaboration.error = Some(error.to_string());
                return cx.notify();
            }
        };
        let events = Rc::new(events);
        self.collaboration.role = Role::Guest(Box::new(Visiting {
            media,
            media_came: false,
            visit: Rc::new(visit),
            events: Rc::clone(&events),
            link: Rc::default(),
            dir,
            address: share::show_address(&address).to_owned(),
            member,
            people: Vec::new(),
            waiting: false,
            lost: false,
            ended: None,
            shown: false,
            reading: None,
            pending: VecDeque::new(),
            number: 0,
            write: true,
            locks: Vec::new(),
        }));
        self.follow(events, Self::guest_event, window, cx);
        self.show_collaboration(Some(CollaborationDialog::Connecting), window, cx);
    }

    pub(crate) fn guest_event(
        &mut self,
        event: GuestEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Role::Guest(visit) = &mut self.collaboration.role else {
            return;
        };
        match event {
            GuestEvent::Waiting(error) => {
                log::info!("shared tree: {error:?}");
                let cut = !visit.waiting && visit.shown;
                self.connection_lost(cx);
                if cut && self.has_unsaved_input(cx) {
                    let text = tr("What you are typing is kept until the connection is back.");
                    self.toast(text, cx);
                }
            }
            GuestEvent::Member(member) => {
                visit.member = Some(member.clone());
                self.collaboration.store.keep_membership(member);
            }
            GuestEvent::People(people) => visit.people = people,
            GuestEvent::Tree { path, number } => {
                visit.reading = Some(path.clone());
                self.read_copy(path, number, window, cx);
            }
            GuestEvent::Change {
                number,
                name,
                change,
                ..
            } => match Change::from_json(&change) {
                Some(change) => {
                    visit.pending.push_back((number, name, change));
                    self.write_pending(cx);
                }
                None => visit.visit.restart(),
            },
            GuestEvent::Locks(locks) => visit.locks = locks,
            GuestEvent::Rights(write) => {
                let told = visit.shown && write != visit.write;
                visit.write = write;
                self.set_rights(cx);
                if told {
                    let text = if write {
                        tr("You can change this tree now.")
                    } else {
                        tr("You can only read this tree now.")
                    };
                    self.toast(text, cx);
                }
            }
            GuestEvent::Ended(error) => self.visit_ended(&error, window, cx),
        }
        cx.notify();
    }

    fn connection_lost(&mut self, cx: &mut Context<Self>) {
        if let Role::Guest(visit) = &mut self.collaboration.role {
            visit.waiting = true;
            visit.lost = true;
            visit.link.borrow_mut().cut = true;
            visit.locks.clear();
        }
        self.collaboration.holding.lost();
        self.set_rights(cx);
    }

    /// Write the changes of the others that wait for the copy of the tree.
    fn write_pending(&mut self, cx: &mut Context<Self>) {
        let Role::Guest(visit) = &mut self.collaboration.role else {
            return;
        };
        if visit.reading.is_some() || !visit.shown {
            return;
        }
        let mut changes = Vec::new();
        let mut last = String::new();
        for (number, name, change) in visit.pending.drain(..) {
            // The copy may hold it already, and it does when it was made here.
            let own = visit.link.borrow_mut().own.remove(&number);
            if number > visit.number && !own {
                changes.push(change);
                last = name;
            }
            visit.number = visit.number.max(number);
        }
        if !changes.is_empty() {
            self.write_changes(&last, changes, cx);
        }
    }

    /// The tree can be changed when the guest may and the connection is there; what is being typed when it is lost stays open.
    fn set_rights(&mut self, cx: &mut Context<Self>) {
        let editing = !self.editors.is_empty();
        let (Role::Guest(visit), Some(tree)) = (&self.collaboration.role, &mut self.tree) else {
            return;
        };
        let readonly = !visit.write || (visit.waiting && !editing);
        if visit.shown && tree.readonly != readonly {
            tree.readonly = readonly;
            self.tree_view
                .update(cx, |view, _| view.set_writable(!readonly));
            self.changed(None, cx);
        }
    }

    /// Read a copy of the tree on a background thread, then show it, or what differs from the one shown.
    fn read_copy(
        &mut self,
        path: PathBuf,
        number: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = matches!(&self.collaboration.role, Role::Guest(visit) if visit.shown);
        let ours = self.tree.as_ref().filter(|_| shown);
        let ours = ours.map(|tree| tree.path.clone());
        let (tx, rx) = mpsc::channel();
        let file = path.clone();
        std::thread::spawn(move || {
            let read = match ours {
                Some(ours) => SqliteStorage::differences(&ours, &file)
                    .map(Copy::Differences)
                    .map_err(|error| error.to_string()),
                None => session::read_shared_tree(&file)
                    .map(|tree| Copy::Tree(Box::new(tree)))
                    .map_err(|error| error.message()),
            };
            let _ = tx.send(read);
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
                    Role::Guest(visit) if visit.reading.as_ref() == Some(&path) => {}
                    _ => {
                        let _ = std::fs::remove_file(&path);
                        return;
                    }
                }
                let failed = match result {
                    Ok(Copy::Differences(objects)) => {
                        this.take_copy(&path, objects, cx);
                        None
                    }
                    Ok(Copy::Tree(tree)) => match session::open_prepared(*tree) {
                        Ok(tree) => {
                            this.show_copy(tree, window, cx);
                            None
                        }
                        Err(error) => Some(error.message()),
                    },
                    Err(error) => Some(error),
                };
                match failed {
                    None => this.copy_taken(number, cx),
                    Some(error) => this.visit_ended(&ShareError::Failed(error), window, cx),
                }
            });
        })
        .detach();
    }

    /// The copy shown holds the changes up to `number`: go on with the next ones.
    fn copy_taken(&mut self, number: u64, cx: &mut Context<Self>) {
        let Role::Guest(visit) = &mut self.collaboration.role else {
            return;
        };
        visit.reading = None;
        visit.waiting = false;
        visit.ended = None;
        visit.number = number;
        let mut link = visit.link.borrow_mut();
        link.cut = false;
        // A later change of this computer may have gone with the earlier copy: it is written again when its turn comes.
        link.own.clear();
        drop(link);
        let lost = std::mem::replace(&mut visit.lost, false);
        let write = visit.write;
        self.set_rights(cx);
        if std::mem::replace(&mut self.collaboration.first, false) {
            let text = if write {
                tr("You are connected. You can read and change the tree.")
            } else {
                tr("You are connected. You can read the whole tree.")
            };
            self.toast(text, cx);
        } else if lost {
            if let Some(CollaborationDialog::Ended { .. }) = self.collaboration.dialog {
                self.collaboration.dialog = None;
            }
            // What was sent just before the cut may have closed an editor, with a word for it.
            if self.collaboration.toast.is_none() || self.has_unsaved_input(cx) {
                let text = if self.has_unsaved_input(cx) {
                    tr("The connection is back. You can save what you typed.")
                } else {
                    tr("The connection is back, and the tree is up to date.")
                };
                self.toast(text, cx);
            }
        }
        self.write_pending(cx);
        cx.notify();
    }

    /// Show the copy of the visited tree in place of the user's own tree.
    fn show_copy(&mut self, mut tree: session::Tree, window: &mut Window, cx: &mut Context<Self>) {
        if let Role::Guest(visit) = &self.collaboration.role {
            tree.db.copy_media_to(visit.media.dir());
            visit.media.offer(&tree.db);
        }
        // The user's tree closes: a sharing or a visit shown would end with it.
        self.set_tree(tree, window, cx);
        if let Role::Guest(visit) = &mut self.collaboration.role {
            visit.shown = true;
            self.collaboration.first = true;
            self.watch_tree();
            self.show_collaboration(None, window, cx);
        }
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
        // What was being typed stays on the screen: the sharing may start again, or the user may copy it.
        let over = matches!(error, ShareError::Stopped | ShareError::Revoked);
        let typing = shown && over && self.has_unsaved_input(cx);
        if typing {
            self.connection_lost(cx);
            if let Role::Guest(visit) = &mut self.collaboration.role {
                visit.ended = Some(error.clone());
            }
        } else {
            self.leave_shared(window, cx);
        }
        let dialog = match member.filter(|_| shown && over) {
            Some(member) => CollaborationDialog::Ended {
                host: member.host,
                title: member.title,
                revoked: *error == ShareError::Revoked,
                typing,
            },
            None => CollaborationDialog::Join,
        };
        let form = dialog == CollaborationDialog::Join;
        self.show_collaboration(Some(dialog), window, cx);
        if form {
            self.collaboration.error = Some(join_error(error));
        }
    }

    /// Leave the shared tree, after a question when that would lose unsaved input.
    pub(crate) fn ask_before_leaving(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_unsaved_input(cx) {
            return self.leave_shared(window, cx);
        }
        let answer = window.prompt(
            PromptLevel::Warning,
            &tr("Leave this tree without saving?"),
            Some(&tr("What you typed and did not save will be lost.")),
            &[tr("Leave without saving").as_str(), tr("Cancel").as_str()],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(0) = answer.await {
                let _ = this.update_in(cx, |this, window, cx| this.leave_shared(window, cx));
            }
        })
        .detach();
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
        self.collaboration.holding = Holding::default();
        if let Some(tree) = &mut self.tree {
            tree.db.set_watch(None);
        }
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

    /// The tree has closed: its sharing stops with it, and so does a visit.
    pub(crate) fn tree_left(&mut self) {
        let own = match &self.collaboration.role {
            Role::Host(_) => true,
            Role::Guest(visit) => visit.shown,
            Role::Alone => false,
        };
        if own {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A `sharing.json` that is not what Saga wrote is not written over: it is kept aside, and the store starts again beside it.
    #[test]
    fn a_damaged_store_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!("saga-sharing-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sharing.json");
        assert!(Store::load_from(&path).name.is_none());

        std::fs::write(&path, "{\"name\": \"Anne\", \"joined\": [").unwrap();
        let mut store = Store::load_from(&path);
        assert!(!store.unreadable);
        store.name = Some("Paul".to_owned());
        store.save_to(&path);
        let aside = std::fs::read_to_string(path.with_extension("json.damaged")).unwrap();
        assert!(aside.contains("Anne"));
        assert_eq!(Store::load_from(&path).name.as_deref(), Some("Paul"));

        // A file that cannot be read at all, here a directory in its place, is left as it is.
        let blocked = dir.join("blocked.json");
        std::fs::create_dir(&blocked).unwrap();
        let store = Store::load_from(&blocked);
        assert!(store.unreadable);
        store.save_to(&blocked);
        assert!(blocked.is_dir());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
