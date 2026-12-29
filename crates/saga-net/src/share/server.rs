//! The side that shares its tree: who is invited, who is there, and the answers to their requests.
//!
//! The guests come from the local network only ([`super::is_local`]). They read the tree, and those allowed to change it send each change here: the interface that has the tree open writes it ([`HostEvent::Change`]), then everyone hears of it in the order of the writing ([`Host::end_change`]).
//!
//! One code opens the tree to everyone for as long as it is shared: each guest who comes with it gives their name and gets a key of their own, which opens the tree the next times without a code. The code changes when a guest's access is taken away or lessened, for they know it.
//!
//! What someone is editing is held for them ([`Host::hold`]) until they are done or gone.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::secure::{self, Key, Kind, Secret, SecureStream};
use super::wire::{
    self, Admitted, Event, FileKept, FileSent, Held, MediaAsked, Named, Nothing, Numbered,
};
use super::{Lock, MAX_FILE, PING, Refusal, SILENCE, WRITE, http, is_local, lock};

/// The wrong tries a code bears: with 32 768 second halves, guessing one is hopeless.
const MAX_FAILURES: u32 = 10;
/// The connections answered at once.
const MAX_CONNECTIONS: usize = 64;

/// Someone who came to a tree, as the preferences of its owner keep it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guest {
    id: String,
    /// The name the guest gave.
    name: String,
    #[serde(with = "wire::hex_key")]
    key: Key,
    /// May change the tree. A guest whose right is not written may read: the least is given, not the most.
    #[serde(default)]
    write: bool,
}

impl Guest {
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).expect("texts and a key in hexadecimal are always JSON")
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        serde_json::from_value(value.clone()).ok()
    }
}

/// A guest as the owner sees them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestState {
    pub id: String,
    pub name: String,
    pub online: bool,
    /// They may change the tree.
    pub write: bool,
}

/// What the owner is told, on a thread of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostEvent {
    Joined(String),
    Left(String),
    /// The guests are not the same, or the code: to be shown, and the guests kept.
    Guests,
    /// Not the same records are being edited ([`Host::locks`]).
    Locks,
    /// A guest changed the tree: to be written.
    Change(Arc<Proposal>),
}

/// A change a guest made, who waits for the answer.
pub struct Proposal {
    pub guest: String,
    pub name: String,
    pub change: Value,
    taken: AtomicBool,
    answer: Mutex<Option<Sender<Result<u64, Refusal>>>>,
}

impl std::fmt::Debug for Proposal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut f = f.debug_struct("Proposal");
        f.field("guest", &self.guest).finish_non_exhaustive()
    }
}

impl PartialEq for Proposal {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Proposal {}

impl Proposal {
    /// Before it is written: `false` when the guest does not wait any more, and it must not be.
    pub fn take(&self) -> bool {
        !self.taken.swap(true, Ordering::SeqCst)
    }

    /// The number of the change once written ([`Host::end_change`]), or why it is not.
    pub fn answer(&self, answer: Result<u64, Refusal>) {
        if let Some(sender) = lock(&self.answer).take() {
            let _ = sender.send(answer);
        }
    }
}

/// Reads the file of the tree as it is now.
pub type ReadTree = Box<dyn Fn() -> io::Result<Vec<u8>> + Send + Sync>;
/// Where the file of a media of the tree is, by the path the tree gives; `None` for what is not one of them.
pub type FindMedia = Box<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
/// Keep a file a guest sends: the path to give its media object. What the guest says of it is not to be trusted, nor the file.
pub type KeepFile = Box<dyn Fn(&FileSent, &[u8]) -> Result<String, Refusal> + Send + Sync>;
pub type Notify = Box<dyn Fn(HostEvent) + Send + Sync>;

struct Subscriber {
    guest: String,
    number: usize,
    events: Sender<Event>,
}

struct State {
    host: String,
    /// What lets a new guest in, and how many times it was tried wrongly.
    code: String,
    failures: u32,
    guests: Vec<Guest>,
    subscribers: Vec<Subscriber>,
    next: usize,
    /// The number of the last change.
    change: u64,
    /// What each one is editing, by guest, or empty for the owner.
    held: BTreeMap<String, BTreeSet<String>>,
    /// What a change being written touches, and whose it is.
    writing: Option<(String, BTreeSet<String>)>,
}

/// The owner of the tree among those who hold records.
const OWNER: &str = "";

impl State {
    fn online(&self, guest: &str) -> bool {
        self.subscribers.iter().any(|s| s.guest == guest)
    }

    /// The names of everyone there, the owner first.
    fn people(&self) -> Vec<String> {
        let guests = self.guests.iter().filter(|g| self.online(&g.id));
        std::iter::once(self.host.clone())
            .chain(guests.map(|g| g.name.clone()))
            .collect()
    }

    fn name(&self, id: &str) -> String {
        let guest = self.guests.iter().find(|g| g.id == id);
        guest.map_or_else(|| self.host.clone(), |g| g.name.clone())
    }

    /// The name of the one, other than `by`, who edits one of `handles`.
    fn holder(&self, by: &str, handles: &BTreeSet<String>) -> Option<String> {
        let writing = self.writing.iter().map(|(id, handles)| (id, handles));
        let mut others = self.held.iter().chain(writing).filter(|(id, _)| *id != by);
        let found = others.find(|(_, held)| !held.is_disjoint(handles));
        found.map(|(id, _)| self.name(id))
    }

    fn locks(&self) -> Vec<Lock> {
        let held = self.held.iter();
        held.map(|(id, handles)| Lock {
            id: id.clone(),
            name: self.name(id),
            handles: handles.iter().cloned().collect(),
        })
        .collect()
    }

    fn locks_event(&self) -> Event {
        Event::Locks {
            locks: self.locks(),
        }
    }

    /// Hold `handles`, and nothing else, for `by`; `false` when that is what was held.
    fn set_held(&mut self, by: &str, handles: BTreeSet<String>) -> bool {
        let same = self
            .held
            .get(by)
            .map_or(handles.is_empty(), |h| *h == handles);
        if !same {
            if handles.is_empty() {
                self.held.remove(by);
            } else {
                self.held.insert(by.to_owned(), handles);
            }
            self.tell(&self.locks_event());
        }
        !same
    }

    fn tell(&self, event: &Event) {
        for subscriber in &self.subscribers {
            let _ = subscriber.events.send(event.clone());
        }
    }

    fn tell_people(&self) {
        self.tell(&Event::People {
            people: self.people(),
        });
    }
}

/// A tree being shared. It is until [`Host::stop`].
pub struct Host {
    title: String,
    port: u16,
    state: Mutex<State>,
    open: AtomicBool,
    connections: AtomicUsize,
    read_tree: ReadTree,
    find_media: FindMedia,
    keep_file: KeepFile,
    notify: Notify,
}

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Host").field("port", &self.port).finish()
    }
}

impl Host {
    /// Share the tree called `title`, under the name `host`, with a new code and the `guests` of the earlier times, on `port` or on a free one when another program has it (0: a free one).
    #[expect(
        clippy::too_many_arguments,
        reason = "each says one thing of the sharing"
    )]
    pub fn start(
        host: &str,
        title: &str,
        guests: Vec<Guest>,
        port: u16,
        read_tree: ReadTree,
        find_media: FindMedia,
        keep_file: KeepFile,
        notify: Notify,
    ) -> io::Result<Arc<Self>> {
        let listener =
            TcpListener::bind(("0.0.0.0", port)).or_else(|_| TcpListener::bind(("0.0.0.0", 0)))?;
        let code = secure::new_code()?;
        let hub = Arc::new(Host {
            title: title.to_owned(),
            port: listener.local_addr()?.port(),
            state: Mutex::new(State {
                host: host.to_owned(),
                code,
                failures: 0,
                guests,
                subscribers: Vec::new(),
                next: 0,
                change: 0,
                held: BTreeMap::new(),
                writing: None,
            }),
            open: AtomicBool::new(true),
            connections: AtomicUsize::new(0),
            read_tree,
            find_media,
            keep_file,
            notify,
        });
        let server = Arc::clone(&hub);
        thread::spawn(move || server.listen(&listener));
        Ok(hub)
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn guests(&self) -> Vec<GuestState> {
        let state = lock(&self.state);
        let guests = state.guests.iter();
        guests
            .map(|g| GuestState {
                id: g.id.clone(),
                name: g.name.clone(),
                online: state.online(&g.id),
                write: g.write,
            })
            .collect()
    }

    /// The guests as they are to be kept.
    pub fn saved_guests(&self) -> Vec<Guest> {
        lock(&self.state).guests.clone()
    }

    /// The names of everyone there, the owner first.
    pub fn people(&self) -> Vec<String> {
        lock(&self.state).people()
    }

    /// The code to give the others; `None` when it was tried wrongly too often and serves no more ([`Self::renew_code`]).
    pub fn code(&self) -> Option<String> {
        let state = lock(&self.state);
        (state.failures < MAX_FAILURES).then(|| state.code.clone())
    }

    /// Another code in place of the one there is. Who came already needs none.
    pub fn renew_code(&self) -> io::Result<()> {
        let code = secure::new_code()?;
        let mut state = lock(&self.state);
        state.code = code;
        state.failures = 0;
        drop(state);
        (self.notify)(HostEvent::Guests);
        Ok(())
    }

    /// Take a guest's access away: they leave at once, and the code they know serves no more.
    pub fn revoke(&self, guest: &str) -> io::Result<()> {
        self.renew_code()?;
        let mut state = lock(&self.state);
        state.guests.retain(|g| g.id != guest);
        for subscriber in state.subscribers.iter().filter(|s| s.guest == guest) {
            let _ = subscriber.events.send(Event::Revoked);
        }
        state.subscribers.retain(|s| s.guest != guest);
        state.tell_people();
        state.set_held(guest, BTreeSet::new());
        drop(state);
        (self.notify)(HostEvent::Guests);
        (self.notify)(HostEvent::Locks);
        Ok(())
    }

    /// Let a guest change the tree, or only read it: the code they know, which lets in people who may change it, then serves no more.
    pub fn allow(&self, guest: &str, write: bool) -> io::Result<()> {
        if !write {
            self.renew_code()?;
        }
        let mut state = lock(&self.state);
        if let Some(guest) = state.guests.iter_mut().find(|g| g.id == guest) {
            guest.write = write;
        }
        for subscriber in state.subscribers.iter().filter(|s| s.guest == guest) {
            let _ = subscriber.events.send(rights(write));
        }
        if !write {
            state.set_held(guest, BTreeSet::new());
        }
        drop(state);
        (self.notify)(HostEvent::Guests);
        (self.notify)(HostEvent::Locks);
        Ok(())
    }

    /// Who is editing what.
    pub fn locks(&self) -> Vec<Lock> {
        lock(&self.state).locks()
    }

    /// The owner edits `handles`, and nothing else: the others may not until they are given back.
    pub fn hold(&self, handles: Vec<String>) -> Result<(), Refusal> {
        self.hold_for(OWNER, handles).map(|_| ())
    }

    /// The number of the last change when they are held.
    fn hold_for(&self, by: &str, handles: Vec<String>) -> Result<u64, Refusal> {
        let handles = BTreeSet::from_iter(handles);
        let mut state = lock(&self.state);
        if let Some(name) = state.holder(by, &handles) {
            return Err(Refusal::Locked(name));
        }
        state.set_held(by, handles);
        Ok(state.change)
    }

    /// A change of `handles` is about to be written, by a guest or by the owner (`None`): refused while someone else edits one of them. [`Self::end_change`] follows.
    pub fn start_change(&self, by: Option<&str>, handles: Vec<String>) -> Result<(), Refusal> {
        let by = by.unwrap_or(OWNER);
        let handles = BTreeSet::from_iter(handles);
        let mut state = lock(&self.state);
        if let Some(name) = state.holder(by, &handles) {
            return Err(Refusal::Locked(name));
        }
        state.writing = Some((by.to_owned(), handles));
        Ok(())
    }

    /// The change is written, and everyone hears of it, or it could not be (`None`). Its number, or that of the last one.
    pub fn end_change(&self, by: Option<&str>, change: Option<&Value>) -> u64 {
        let by = by.unwrap_or(OWNER);
        let mut state = lock(&self.state);
        state.writing = None;
        if let Some(change) = change {
            state.change += 1;
            state.tell(&Event::Change {
                number: state.change,
                by: by.to_owned(),
                name: state.name(by),
                change: change.clone(),
            });
        }
        state.change
    }

    /// The owner's name, as the others see it.
    pub fn rename(&self, host: &str) {
        let mut state = lock(&self.state);
        state.host = host.to_owned();
        state.tell_people();
    }

    /// The tree has changed in a way that no change tells: the guests read it again.
    pub fn changed(&self) {
        lock(&self.state).tell(&Event::Changed);
    }

    /// Stop sharing: the guests are told, and nobody is answered any more.
    pub fn stop(&self) {
        if !self.open.swap(false, Ordering::SeqCst) {
            return;
        }
        let mut state = lock(&self.state);
        state.tell(&Event::Stopped);
        state.subscribers.clear();
        drop(state);
        // Wake the thread that waits for a connection, so that the port is free again.
        let _ = TcpStream::connect_timeout(
            &([127, 0, 0, 1], self.port).into(),
            Duration::from_millis(500),
        );
    }

    fn listen(self: &Arc<Self>, listener: &TcpListener) {
        for stream in listener.incoming() {
            if !self.open.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = stream else {
                thread::sleep(Duration::from_millis(50));
                continue;
            };
            if !stream.peer_addr().is_ok_and(|peer| is_local(peer.ip()))
                || self.connections.load(Ordering::SeqCst) >= MAX_CONNECTIONS
            {
                continue;
            }
            self.connections.fetch_add(1, Ordering::SeqCst);
            let host = Arc::clone(self);
            thread::spawn(move || {
                if let Err(error) = host.answer(stream) {
                    log::debug!("shared tree: {error}");
                }
                host.connections.fetch_sub(1, Ordering::SeqCst);
            });
        }
    }

    /// What the guest who greets must know. A code counts one failure at once, taken back when it proves right.
    fn secret(&self, kind: Kind, id: &str) -> Option<Secret> {
        let mut state = lock(&self.state);
        match kind {
            Kind::Guest => {
                let guest = state.guests.iter().find(|g| g.id == id)?;
                Some(Secret::Key(guest.key))
            }
            Kind::Code => {
                let (half, password) = secure::code_halves(&state.code)?;
                if half != id || state.failures >= MAX_FAILURES {
                    return None;
                }
                state.failures += 1;
                Some(Secret::Password(password))
            }
        }
    }

    fn answer(&self, stream: TcpStream) -> io::Result<()> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(SILENCE))?;
        stream.set_write_timeout(Some(SILENCE))?;
        let raw = stream.try_clone()?;
        let accepted = SecureStream::accept(stream, |kind, id| self.secret(kind, id));
        let (secure, kind, id) = match accepted {
            Ok(accepted) => accepted,
            Err(error) => {
                // A code tried wrongly may have been the last try.
                (self.notify)(HostEvent::Guests);
                return Err(error);
            }
        };
        let mut reader = BufReader::new(secure);
        let request = http::read_request(&mut reader)?;
        if let (Kind::Guest, "POST", "/files") =
            (kind, request.method.as_str(), request.path.as_str())
        {
            let file = request.file.unwrap_or_default();
            let kept = self.receive(&id, &file, request.length, &mut reader)?;
            return match kept {
                Ok(path) => http::respond_json(reader.get_mut(), 200, &FileKept { path }),
                Err(refusal) => http::respond_json(reader.get_mut(), 409, &refusal),
            };
        }
        let body = http::read_request_json(&mut reader, request.length)?;
        let stream = reader.get_mut();
        match (kind, request.method.as_str(), request.path.as_str()) {
            (Kind::Code, "POST", "/guests") => {
                let answer = self.admit(named(body).as_deref())?;
                http::respond_json(stream, 200, &answer)?;
                (self.notify)(HostEvent::Guests);
                Ok(())
            }
            (Kind::Guest, "GET", "/tree") => {
                // Read before the file, which may hold later ones too.
                let change = lock(&self.state).change;
                match (self.read_tree)() {
                    Ok(tree) => http::respond_tree(stream, change, &tree),
                    Err(error) => {
                        log::error!("shared tree: {error}");
                        http::respond_json(stream, 500, &Nothing {})
                    }
                }
            }
            (Kind::Guest, "POST", "/media") => {
                let asked: MediaAsked = serde_json::from_value(body).unwrap_or_default();
                let file = (self.find_media)(&asked.path).and_then(|path| File::open(path).ok());
                let length = file.as_ref().and_then(|file| file.metadata().ok());
                match (file, length.filter(|data| data.is_file())) {
                    (Some(file), Some(data)) => http::respond_file(stream, file, data.len()),
                    _ => http::respond_json(stream, 404, &Nothing {}),
                }
            }
            (Kind::Guest, "POST", path @ ("/changes" | "/locks")) => {
                let answer = self.may_write(&id).and_then(|name| match path {
                    "/changes" => self.propose(&id, name, body),
                    _ => {
                        // A request that does not say what it holds changes nothing.
                        let Ok(held) = serde_json::from_value::<Held>(body) else {
                            return Err(Refusal::Busy);
                        };
                        let held = self.hold_for(&id, held.handles);
                        (self.notify)(HostEvent::Locks);
                        held
                    }
                });
                match answer {
                    Ok(number) => http::respond_json(stream, 200, &Numbered { number }),
                    Err(refusal) => http::respond_json(stream, 409, &refusal),
                }
            }
            (Kind::Guest, "POST", "/events") => {
                self.follow(&id, named(body).as_deref(), stream, raw)
            }
            _ => http::respond_json(stream, 404, &Nothing {}),
        }
    }

    /// The code was right: someone new, who gets a key.
    fn admit(&self, name: Option<&str>) -> io::Result<Admitted> {
        let (id, key) = (secure::new_id()?, secure::new_key()?);
        let answer = Admitted {
            id: id.clone(),
            key,
        };
        let mut guest = Guest {
            id,
            name: String::new(),
            key,
            write: true,
        };
        set_name(&mut guest, name);
        let mut state = lock(&self.state);
        state.failures = 0;
        state.guests.push(guest);
        Ok(answer)
    }

    /// Read the file a guest sends, of `length` bytes, and have it kept.
    fn receive(
        &self,
        id: &str,
        file: &FileSent,
        length: u64,
        body: &mut impl Read,
    ) -> io::Result<Result<String, Refusal>> {
        if length > MAX_FILE {
            return Ok(Err(Refusal::TooLong));
        }
        if let Err(refusal) = self.may_write(id) {
            // The guest reads the answer once the whole file is sent.
            io::copy(&mut body.take(length), &mut io::sink())?;
            return Ok(Err(refusal));
        }
        let bytes = http::read_body(body, length, MAX_FILE)?;
        Ok((self.keep_file)(file, &bytes))
    }

    /// The name of a guest who is there and may change the tree.
    fn may_write(&self, id: &str) -> Result<String, Refusal> {
        let state = lock(&self.state);
        // What a guest who is not there held would stay held.
        if !self.open.load(Ordering::SeqCst) || !state.online(id) {
            return Err(Refusal::Busy);
        }
        match state.guests.iter().find(|g| g.id == id) {
            Some(guest) if guest.write => Ok(guest.name.clone()),
            _ => Err(Refusal::ReadOnly),
        }
    }

    /// Have the interface write a change, and wait for it.
    fn propose(&self, id: &str, name: String, change: Value) -> Result<u64, Refusal> {
        let (answer, answered) = channel();
        let proposal = Arc::new(Proposal {
            guest: id.to_owned(),
            name,
            change,
            taken: AtomicBool::new(false),
            answer: Mutex::new(Some(answer)),
        });
        (self.notify)(HostEvent::Change(Arc::clone(&proposal)));
        let answer = match answered.recv_timeout(WRITE) {
            // It is being written: the answer comes.
            Err(RecvTimeoutError::Timeout) if !proposal.take() => {
                drop(proposal);
                answered.recv_timeout(WRITE)
            }
            answer => answer,
        };
        answer.unwrap_or(Err(Refusal::Busy))
    }

    /// Send a guest what happens, until they leave.
    fn follow(
        &self,
        id: &str,
        name: Option<&str>,
        stream: &mut SecureStream<TcpStream>,
        raw: TcpStream,
    ) -> io::Result<()> {
        let Some((number, events)) = self.subscribe(id, name) else {
            return http::respond_json(stream, 403, &Nothing {});
        };
        let result = thread::scope(|scope| {
            // The guest says nothing more: an end means that they left.
            let watch = raw.try_clone()?;
            scope.spawn(move || {
                wait_for_end(watch);
                self.leave(number);
            });
            let result = self.send_events(stream, &events);
            let _ = raw.shutdown(Shutdown::Both);
            result
        });
        self.leave(number);
        result
    }

    fn send_events(
        &self,
        stream: &mut SecureStream<TcpStream>,
        events: &Receiver<Event>,
    ) -> io::Result<()> {
        http::start_events(stream)?;
        loop {
            match events.recv_timeout(PING) {
                Ok(event) => http::send_event(stream, &event)?,
                Err(RecvTimeoutError::Timeout) => {
                    http::send_event(stream, &Event::Ping)?;
                }
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        }
    }

    fn subscribe(&self, id: &str, name: Option<&str>) -> Option<(usize, Receiver<Event>)> {
        let mut state = lock(&self.state);
        if !self.open.load(Ordering::SeqCst) {
            return None;
        }
        let already = state.online(id);
        let guest = state.guests.iter_mut().find(|g| g.id == id)?;
        set_name(guest, name);
        let (name, write) = (guest.name.clone(), guest.write);
        let (events, receiver) = channel();
        let number = state.next;
        state.next += 1;
        let _ = events.send(Event::Tree {
            title: self.title.clone(),
        });
        let _ = events.send(rights(write));
        let _ = events.send(state.locks_event());
        state.subscribers.push(Subscriber {
            guest: id.to_owned(),
            number,
            events,
        });
        state.tell_people();
        drop(state);
        (self.notify)(HostEvent::Guests);
        if !already {
            (self.notify)(HostEvent::Joined(name));
        }
        Some((number, receiver))
    }

    fn leave(&self, number: usize) {
        let mut state = lock(&self.state);
        let Some(at) = state.subscribers.iter().position(|s| s.number == number) else {
            return;
        };
        let guest = state.subscribers.remove(at).guest;
        let left = !state.online(&guest);
        let name = state.guests.iter().find(|g| g.id == guest);
        let name = name.map(|g| g.name.clone()).filter(|_| left);
        state.tell_people();
        if left {
            state.set_held(&guest, BTreeSet::new());
        }
        drop(state);
        (self.notify)(HostEvent::Guests);
        (self.notify)(HostEvent::Locks);
        if let Some(name) = name {
            (self.notify)(HostEvent::Left(name));
        }
    }
}

fn rights(write: bool) -> Event {
    Event::Rights { write }
}

/// The name a request gives, if it gives one.
fn named(body: Value) -> Option<String> {
    serde_json::from_value::<Named>(body).ok()?.name
}

/// Wait until the other side closes the connection.
fn wait_for_end(mut stream: TcpStream) {
    let mut byte = [0];
    loop {
        match stream.read(&mut byte) {
            Ok(0) => return,
            Ok(_) => {}
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) => {}
            Err(_) => return,
        }
    }
}

/// The longest name a guest may take.
const MAX_NAME: usize = 60;

fn set_name(guest: &mut Guest, name: Option<&str>) {
    if let Some(name) = name.map(str::trim).filter(|name| !name.is_empty()) {
        guest.name = name
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_NAME)
            .collect();
    }
}
