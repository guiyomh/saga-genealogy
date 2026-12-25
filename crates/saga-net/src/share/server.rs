//! The side that shares its tree: who is invited, who is there, and the answers to their requests.
//!
//! The guests come from the local network only ([`super::is_local`]). They read the tree; nothing here changes it.

use std::io::{self, BufReader, Read};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use super::secure::{self, Key, Kind, Secret, SecureStream};
use super::{PING, SILENCE, http, is_local, lock};

/// The wrong codes an invitation bears: with 32 768 second halves, guessing one is hopeless.
const MAX_FAILURES: u32 = 5;
/// The connections answered at once.
const MAX_CONNECTIONS: usize = 64;

/// Someone invited to a tree, as the preferences of its owner keep it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guest {
    id: String,
    /// What the owner typed, then the name the guest gave.
    name: String,
    /// The code of the invitation, until it is used.
    code: Option<String>,
    failures: u32,
    key: Option<Key>,
}

impl Guest {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "code": self.code,
            "failures": self.failures,
            "key": self.key.map(|key| secure::to_hex(&key)),
        })
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        Some(Guest {
            id: value["id"].as_str()?.to_owned(),
            name: value["name"].as_str()?.to_owned(),
            code: value["code"].as_str().map(str::to_owned),
            failures: value["failures"].as_u64().unwrap_or(0) as u32,
            key: value["key"].as_str().and_then(secure::key_from_hex),
        })
    }
}

/// A guest as the owner sees them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestState {
    pub id: String,
    pub name: String,
    /// The code to give them, before their first visit.
    pub code: Option<String>,
    /// Their code was tried wrongly too often and serves no more.
    pub blocked: bool,
    pub online: bool,
}

/// What the owner is told, on a thread of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostEvent {
    Joined(String),
    Left(String),
    /// The guests are not the same: to be shown, and kept.
    Guests,
}

/// Reads the file of the tree as it is now.
pub type ReadTree = Box<dyn Fn() -> io::Result<Vec<u8>> + Send + Sync>;
pub type Notify = Box<dyn Fn(HostEvent) + Send + Sync>;

struct Subscriber {
    guest: String,
    number: usize,
    events: Sender<Value>,
}

struct State {
    host: String,
    guests: Vec<Guest>,
    subscribers: Vec<Subscriber>,
    next: usize,
}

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

    fn tell(&self, event: &Value) {
        for subscriber in &self.subscribers {
            let _ = subscriber.events.send(event.clone());
        }
    }

    fn tell_people(&self) {
        self.tell(&json!({"type": "people", "people": self.people()}));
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
    notify: Notify,
}

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Host").field("port", &self.port).finish()
    }
}

impl Host {
    /// Share the tree called `title`, under the name `host`, with `guests`, on `port` or on a free one when another program has it (0: a free one).
    pub fn start(
        host: &str,
        title: &str,
        guests: Vec<Guest>,
        port: u16,
        read_tree: ReadTree,
        notify: Notify,
    ) -> io::Result<Arc<Self>> {
        let listener =
            TcpListener::bind(("0.0.0.0", port)).or_else(|_| TcpListener::bind(("0.0.0.0", 0)))?;
        let hub = Arc::new(Host {
            title: title.to_owned(),
            port: listener.local_addr()?.port(),
            state: Mutex::new(State {
                host: host.to_owned(),
                guests,
                subscribers: Vec::new(),
                next: 0,
            }),
            open: AtomicBool::new(true),
            connections: AtomicUsize::new(0),
            read_tree,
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
                code: g.code.clone().filter(|_| g.failures < MAX_FAILURES),
                blocked: g.code.is_some() && g.failures >= MAX_FAILURES,
                online: state.online(&g.id),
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

    /// Invite someone: a code for their first visit.
    pub fn invite(&self, name: &str) -> io::Result<()> {
        let id = secure::new_id()?;
        let mut state = lock(&self.state);
        let code = free_code(&state.guests)?;
        state.guests.push(Guest {
            id,
            name: name.to_owned(),
            code: Some(code),
            failures: 0,
            key: None,
        });
        drop(state);
        (self.notify)(HostEvent::Guests);
        Ok(())
    }

    /// Give a new code to a guest whose code is blocked, or who lost what their computer kept.
    pub fn renew(&self, guest: &str) -> io::Result<()> {
        let mut state = lock(&self.state);
        let code = free_code(&state.guests)?;
        if let Some(guest) = state.guests.iter_mut().find(|g| g.id == guest) {
            guest.code = Some(code);
            guest.failures = 0;
        }
        drop(state);
        (self.notify)(HostEvent::Guests);
        Ok(())
    }

    /// Take a guest's access away: they leave at once.
    pub fn revoke(&self, guest: &str) {
        let mut state = lock(&self.state);
        state.guests.retain(|g| g.id != guest);
        for subscriber in state.subscribers.iter().filter(|s| s.guest == guest) {
            let _ = subscriber.events.send(json!({"type": "revoked"}));
        }
        state.subscribers.retain(|s| s.guest != guest);
        state.tell_people();
        drop(state);
        (self.notify)(HostEvent::Guests);
    }

    /// The owner's name, as the others see it.
    pub fn rename(&self, host: &str) {
        let mut state = lock(&self.state);
        state.host = host.to_owned();
        state.tell_people();
    }

    /// The tree has changed: the guests read it again.
    pub fn changed(&self) {
        lock(&self.state).tell(&json!({"type": "changed"}));
    }

    /// Stop sharing: the guests are told, and nobody is answered any more.
    pub fn stop(&self) {
        if !self.open.swap(false, Ordering::SeqCst) {
            return;
        }
        let mut state = lock(&self.state);
        state.tell(&json!({"type": "stopped"}));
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
                guest.key.map(Secret::Key)
            }
            Kind::Code => {
                let guest = with_code(&mut state.guests, id)?;
                if guest.failures >= MAX_FAILURES {
                    return None;
                }
                guest.failures += 1;
                let (_, password) = secure::code_halves(guest.code.as_deref()?)?;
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
        let stream = reader.get_mut();
        match (kind, request.method.as_str(), request.path.as_str()) {
            (Kind::Code, "POST", "/guests") => {
                let answer = self.admit(&id, request.body["name"].as_str())?;
                match answer {
                    Some(answer) => http::respond_json(stream, 200, &answer)?,
                    None => http::respond_json(stream, 403, &json!({}))?,
                }
                (self.notify)(HostEvent::Guests);
                Ok(())
            }
            (Kind::Guest, "GET", "/tree") => match (self.read_tree)() {
                Ok(tree) => http::respond(stream, 200, "application/x-saga-tree", &tree),
                Err(error) => {
                    log::error!("shared tree: {error}");
                    http::respond_json(stream, 500, &json!({}))
                }
            },
            (Kind::Guest, "POST", "/events") => {
                self.follow(&id, request.body["name"].as_str(), stream, raw)
            }
            _ => http::respond_json(stream, 404, &json!({})),
        }
    }

    /// The code was right: it serves no more, and the guest gets a key.
    fn admit(&self, half: &str, name: Option<&str>) -> io::Result<Option<Value>> {
        let key = secure::new_key()?;
        let mut state = lock(&self.state);
        let Some(guest) = with_code(&mut state.guests, half) else {
            return Ok(None);
        };
        guest.code = None;
        guest.failures = 0;
        guest.key = Some(key);
        set_name(guest, name);
        Ok(Some(json!({"id": guest.id, "key": secure::to_hex(&key)})))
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
            return http::respond_json(stream, 403, &json!({}));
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
        events: &Receiver<Value>,
    ) -> io::Result<()> {
        http::start_events(stream)?;
        loop {
            match events.recv_timeout(PING) {
                Ok(event) => http::send_event(stream, &event)?,
                Err(RecvTimeoutError::Timeout) => {
                    http::send_event(stream, &json!({"type": "ping"}))?;
                }
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        }
    }

    fn subscribe(&self, id: &str, name: Option<&str>) -> Option<(usize, Receiver<Value>)> {
        let mut state = lock(&self.state);
        if !self.open.load(Ordering::SeqCst) {
            return None;
        }
        let already = state.online(id);
        let guest = state.guests.iter_mut().find(|g| g.id == id)?;
        set_name(guest, name);
        let name = guest.name.clone();
        let (events, receiver) = channel();
        let number = state.next;
        state.next += 1;
        let _ = events.send(json!({"type": "tree", "title": self.title}));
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
        drop(state);
        (self.notify)(HostEvent::Guests);
        if let Some(name) = name {
            (self.notify)(HostEvent::Left(name));
        }
    }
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

fn with_code<'a>(guests: &'a mut [Guest], half: &str) -> Option<&'a mut Guest> {
    guests.iter_mut().find(|g| {
        let code = g.code.as_deref().and_then(secure::code_halves);
        code.is_some_and(|(first, _)| first == half)
    })
}

/// A code whose first half names no other guest.
fn free_code(guests: &[Guest]) -> io::Result<String> {
    loop {
        let code = secure::new_code()?;
        let half = |code: &str| secure::code_halves(code).map(|(first, _)| first);
        if guests
            .iter()
            .all(|g| g.code.as_deref().and_then(half) != half(&code))
        {
            return Ok(code);
        }
    }
}
