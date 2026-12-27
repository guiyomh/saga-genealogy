//! The side that joins a shared tree: it reads a copy of the tree's file, then hears of each change, and comes back by itself when the connection is lost. A change made here is asked of the other side first ([`Visit::change`]).

use std::io::{self, BufReader, Read};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use super::secure::{self, Key, SecureStream};
use super::{Lock, Refusal, SILENCE, ShareError, WRITE, http, invalid, lock};

/// Between two tries.
const RETRY: Duration = Duration::from_secs(2);
/// The longest tree copied: a tree with all its records is a few hundred megabytes at most, and the disk of a guest is not filled on the word of the other computer.
const MAX_TREE: u64 = 4 * 1024 * 1024 * 1024;

/// What a computer keeps of a tree it joined, to come back without a code.
#[derive(Clone, PartialEq, Eq)]
pub struct Membership {
    /// Where the tree is shared, with its port.
    pub address: String,
    pub id: String,
    key: Key,
    /// The tree and its owner, as they were at the last visit.
    pub title: String,
    pub host: String,
}

impl std::fmt::Debug for Membership {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut f = f.debug_struct("Membership");
        f.field("address", &self.address).finish_non_exhaustive()
    }
}

impl Membership {
    pub fn to_json(&self) -> Value {
        json!({
            "address": self.address,
            "id": self.id,
            "key": secure::to_hex(&self.key),
            "title": self.title,
            "host": self.host,
        })
    }

    pub fn from_json(value: &Value) -> Option<Self> {
        let text = |key: &str| value[key].as_str().map(str::to_owned);
        Some(Membership {
            address: text("address")?,
            // It names a file: letters and digits only.
            id: text("id").filter(|id| id.bytes().all(|b| b.is_ascii_alphanumeric()))?,
            key: secure::key_from_hex(value["key"].as_str()?)?,
            title: text("title").unwrap_or_default(),
            host: text("host").unwrap_or_default(),
        })
    }
}

/// How a computer comes to a tree.
#[derive(Debug, Clone)]
pub enum Entry {
    /// The first time: the address, with its port ([`super::parse_address`]), and the code. What this computer keeps of a tree joined at the same address (`known`) is tried first: someone who types the code again stays the same guest.
    Code {
        address: String,
        code: String,
        known: Option<Membership>,
    },
    /// Later.
    Member(Membership),
}

/// What the guest is told, on the thread of the visit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuestEvent {
    /// The connection does not succeed yet, or is lost; it is tried again.
    Waiting(ShareError),
    /// The key and the names to keep, new or not the same as before.
    Member(Membership),
    /// The tree as it is now, in a new file: the reader deletes it once done with it.
    Tree {
        path: PathBuf,
        /// The number of the last change it surely holds: those told up to it are to be left out, the later ones made.
        number: u64,
    },
    /// Someone changed the tree, this guest perhaps.
    Change {
        number: u64,
        /// The guest, or empty for the owner.
        by: String,
        name: String,
        change: Value,
    },
    /// Who is editing what, this guest too.
    Locks(Vec<Lock>),
    /// Whether this guest may change the tree.
    Rights(bool),
    /// Everyone there, the owner first.
    People(Vec<String>),
    /// The visit is over.
    Ended(ShareError),
}

pub type Notify = Box<dyn Fn(GuestEvent) + Send>;

#[derive(Default)]
struct Shared {
    left: bool,
    /// Try again now.
    retry: bool,
    /// The connection to close when the guest leaves.
    stream: Option<TcpStream>,
    /// Known once the tree is joined.
    member: Option<Membership>,
}

/// Copies the media files of the tree visited; for another thread than the visit's.
#[derive(Clone)]
pub struct MediaReader {
    shared: Arc<(Mutex<Shared>, Condvar)>,
}

impl std::fmt::Debug for MediaReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MediaReader").finish_non_exhaustive()
    }
}

/// What came of the copy of a media file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCopy {
    /// Its length.
    Copied(u64),
    /// The other computer has no such file.
    Absent,
    /// Longer than asked for.
    TooLong,
}

impl MediaReader {
    /// The visit is over: nothing more to copy.
    pub fn left(&self) -> bool {
        lock(&self.shared.0).left
    }

    /// Copy the file of the media the tree knows by `path` to `file`, unless it is longer than `limit`.
    pub fn copy(&self, path: &str, limit: u64, file: &Path) -> io::Result<MediaCopy> {
        let member = lock(&self.shared.0).member.clone();
        let member = member.ok_or(io::ErrorKind::NotConnected)?;
        let stream = dial(&member.address, SILENCE)?;
        let secure = SecureStream::with_key(stream, &member.id, member.key);
        let mut reader = BufReader::new(secure.map_err(|_| invalid("not a member"))?);
        http::ask(reader.get_mut(), "POST", "/media", &json!({"path": path}))?;
        let head = http::read_answer(&mut reader)?;
        if head.status != 200 {
            return Ok(MediaCopy::Absent);
        }
        if head.length > limit {
            return Ok(MediaCopy::TooLong);
        }
        // Whole or not at all under its name.
        let part = file.with_extension("part");
        let copied = std::fs::File::create(&part)
            .and_then(|mut out| io::copy(&mut reader.take(head.length), &mut out));
        match copied {
            Ok(copied) if copied == head.length => {
                std::fs::rename(&part, file)?;
                Ok(MediaCopy::Copied(copied))
            }
            other => {
                let _ = std::fs::remove_file(&part);
                other?;
                Err(io::ErrorKind::UnexpectedEof.into())
            }
        }
    }
}

/// A visit to a shared tree. It lasts until [`Visit::leave`], or the end of the value.
pub struct Visit {
    shared: Arc<(Mutex<Shared>, Condvar)>,
}

impl std::fmt::Debug for Visit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Visit").finish_non_exhaustive()
    }
}

impl Visit {
    /// Join a tree under `name`; its copies are written in `dir`, which exists.
    pub fn start(entry: Entry, name: &str, dir: &Path, notify: Notify) -> Self {
        let shared = Arc::<(Mutex<Shared>, Condvar)>::default();
        let mut follower = Follower {
            entry,
            name: name.to_owned(),
            dir: dir.to_owned(),
            copies: 0,
            shared: Arc::clone(&shared),
            notify,
        };
        thread::spawn(move || follower.run());
        Visit { shared }
    }

    /// To copy the media files of the tree.
    pub fn media(&self) -> MediaReader {
        MediaReader {
            shared: Arc::clone(&self.shared),
        }
    }

    /// Try again now, rather than at the end of the wait.
    pub fn retry(&self) {
        lock(&self.shared.0).retry = true;
        self.shared.1.notify_all();
    }

    /// Come back as if the connection had been lost: the whole tree is read again.
    pub fn restart(&self) {
        let mut shared = lock(&self.shared.0);
        shared.retry = true;
        if let Some(stream) = shared.stream.take() {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }

    /// Have the owner's Saga write a change, and wait for it: its number once written.
    pub fn change(&self, change: &Value) -> Result<u64, Refusal> {
        self.ask("/changes", change)
    }

    /// Hold the records being edited here, and no other ones. The number of the last change: this computer must have it before it shows them for editing.
    pub fn hold(&self, handles: &[String]) -> Result<u64, Refusal> {
        self.ask("/locks", &json!({"handles": handles}))
    }

    fn ask(&self, path: &str, body: &Value) -> Result<u64, Refusal> {
        let member = lock(&self.shared.0).member.clone().ok_or(Refusal::Cut)?;
        let answer = || -> io::Result<Result<u64, Refusal>> {
            let stream = dial(&member.address, WRITE / 2)?;
            // The other side waits for its interface: once, then once more when it began to write.
            stream.set_read_timeout(Some(WRITE * 2 + WRITE / 2))?;
            let secure = match SecureStream::with_key(stream, &member.id, member.key) {
                Ok(secure) => secure,
                // Not a lost connection: waiting for it to come back would be in vain.
                Err(ShareError::Revoked) => return Ok(Err(Refusal::Revoked)),
                Err(_) => return Err(invalid("not a member")),
            };
            let mut reader = BufReader::new(secure);
            http::ask(reader.get_mut(), "POST", path, body)?;
            let head = http::read_answer(&mut reader)?;
            let answer = http::read_json(&mut reader, head.length)?;
            Ok(match (head.status, answer["number"].as_u64()) {
                (200, Some(number)) => Ok(number),
                _ => Err(Refusal::from_json(&answer)),
            })
        };
        answer().unwrap_or_else(|error| {
            log::info!("shared tree: {path}: {error}");
            Err(Refusal::Cut)
        })
    }

    pub fn leave(&self) {
        let mut shared = lock(&self.shared.0);
        shared.left = true;
        if let Some(stream) = shared.stream.take() {
            let _ = stream.shutdown(Shutdown::Both);
        }
        self.shared.1.notify_all();
    }
}

impl Drop for Visit {
    fn drop(&mut self) {
        self.leave();
    }
}

struct Follower {
    entry: Entry,
    name: String,
    dir: PathBuf,
    copies: usize,
    shared: Arc<(Mutex<Shared>, Condvar)>,
    notify: Notify,
}

impl Follower {
    fn run(&mut self) {
        loop {
            let error = match self.follow() {
                Ok(never) => match never {},
                Err(error) => error,
            };
            if self.left() {
                return;
            }
            match error {
                ShareError::Unreachable(_) => self.tell(GuestEvent::Waiting(error)),
                // The guest may stay for what was being typed, and the sharing may start again.
                ShareError::Stopped => self.tell(GuestEvent::Ended(error)),
                _ => return self.tell(GuestEvent::Ended(error)),
            }
            let (shared, wake) = &*self.shared;
            let waited = wake
                .wait_timeout_while(lock(shared), RETRY, |shared| !shared.left && !shared.retry);
            waited.unwrap_or_else(|error| error.into_inner()).0.retry = false;
            if self.left() {
                return;
            }
        }
    }

    fn left(&self) -> bool {
        lock(&self.shared.0).left
    }

    fn tell(&self, event: GuestEvent) {
        if !self.left() {
            (self.notify)(event);
        }
    }

    /// One connection, until it is lost.
    fn follow(&mut self) -> Result<std::convert::Infallible, ShareError> {
        let mut member = self.member()?;
        lock(&self.shared.0).member = Some(member.clone());
        let body = json!({"name": self.name});
        let secure =
            SecureStream::with_key(self.connect(&member.address)?, &member.id, member.key)?;
        let mut reader = BufReader::new(secure);
        http::ask(reader.get_mut(), "POST", "/events", &body)?;
        match http::read_answer(&mut reader)?.status {
            200 => {}
            403 => return Err(ShareError::Revoked),
            _ => return Err(invalid("unexpected answer").into()),
        }
        // A change that comes while the tree is read is behind it in the stream.
        self.read_tree(&member)?;
        loop {
            let event = http::next_event(&mut reader)?;
            match event["type"].as_str() {
                Some("tree") => {
                    let title = event["title"].as_str().unwrap_or_default();
                    if member.title != title {
                        member.title = title.to_owned();
                        self.keep(&member);
                    }
                }
                Some("people") => {
                    let people = event["people"].as_array().into_iter().flatten();
                    let people: Vec<String> = people
                        .filter_map(|p| p.as_str().map(str::to_owned))
                        .collect();
                    if let Some(host) = people.first()
                        && *host != member.host
                    {
                        member.host = host.clone();
                        self.keep(&member);
                    }
                    self.tell(GuestEvent::People(people));
                }
                Some("change") => {
                    let text = |key: &str| event[key].as_str().unwrap_or_default().to_owned();
                    self.tell(GuestEvent::Change {
                        number: event["number"].as_u64().unwrap_or(0),
                        by: text("by"),
                        name: text("name"),
                        change: event["change"].clone(),
                    });
                }
                Some("locks") => {
                    let locks = event["locks"].as_array().into_iter().flatten();
                    let text = |value: &Value| value.as_str().map(str::to_owned);
                    let locks = locks.filter_map(|lock| {
                        let handles = lock["handles"].as_array()?.iter();
                        Some(Lock {
                            id: text(&lock["id"])?,
                            name: text(&lock["name"])?,
                            handles: handles.filter_map(text).collect(),
                        })
                    });
                    self.tell(GuestEvent::Locks(locks.collect()));
                }
                Some("rights") => {
                    self.tell(GuestEvent::Rights(
                        event["write"].as_bool().unwrap_or(false),
                    ));
                }
                Some("changed") => self.read_tree(&member)?,
                Some("revoked") => return Err(ShareError::Revoked),
                Some("stopped") => return Err(ShareError::Stopped),
                // What a later version says, and the pings.
                _ => {}
            }
        }
    }

    fn keep(&mut self, member: &Membership) {
        self.entry = Entry::Member(member.clone());
        self.tell(GuestEvent::Member(member.clone()));
    }

    /// The key of this computer, asked with the code the first time.
    fn member(&mut self) -> Result<Membership, ShareError> {
        let (address, code) = match &self.entry {
            Entry::Member(member) => return Ok(member.clone()),
            Entry::Code {
                address,
                code,
                known,
            } => {
                if let Some(known) = known.clone() {
                    let stream = self.connect(address)?;
                    match SecureStream::with_key(stream, &known.id, known.key) {
                        Ok(_) => {
                            self.keep(&known);
                            return Ok(known);
                        }
                        Err(ShareError::Revoked) => {}
                        Err(error) => return Err(error),
                    }
                }
                (address.clone(), code.clone())
            }
        };
        let mut reader = BufReader::new(SecureStream::with_code(self.connect(&address)?, &code)?);
        http::ask(
            reader.get_mut(),
            "POST",
            "/guests",
            &json!({"name": self.name}),
        )?;
        let head = http::read_answer(&mut reader)?;
        if head.status != 200 {
            return Err(ShareError::Code);
        }
        let mut answer = http::read_json(&mut reader, head.length)?;
        answer["address"] = address.into();
        let member = Membership::from_json(&answer).ok_or_else(|| invalid("unexpected answer"))?;
        self.keep(&member);
        Ok(member)
    }

    /// Copy the tree in a new file, unless it is said longer than [`MAX_TREE`].
    fn read_tree(&mut self, member: &Membership) -> Result<(), ShareError> {
        let stream = dial(&member.address, SILENCE)?;
        let mut reader = BufReader::new(SecureStream::with_key(stream, &member.id, member.key)?);
        http::ask(reader.get_mut(), "GET", "/tree", &Value::Null)?;
        let http::Answer {
            status,
            length,
            change,
        } = http::read_answer(&mut reader)?;
        if status != 200 || length > MAX_TREE {
            return Err(ShareError::Failed("the tree could not be read".to_owned()));
        }
        self.copies += 1;
        let path = self.dir.join(format!("{}-{}.saga", member.id, self.copies));
        let failed = |error: io::Error| ShareError::Failed(format!("{}: {error}", path.display()));
        let mut file = std::fs::File::create(&path).map_err(failed)?;
        let copied = io::copy(&mut reader.by_ref().take(length), &mut file);
        drop(file);
        match copied {
            Ok(copied) if copied == length => {
                if self.left() {
                    let _ = std::fs::remove_file(&path);
                }
                self.tell(GuestEvent::Tree {
                    path,
                    number: change,
                });
                Ok(())
            }
            other => {
                let _ = std::fs::remove_file(&path);
                other?;
                Err(ShareError::Unreachable(io::ErrorKind::UnexpectedEof))
            }
        }
    }

    /// A connection that is closed when the guest leaves.
    fn connect(&self, address: &str) -> io::Result<TcpStream> {
        let stream = dial(address, SILENCE)?;
        let mut shared = lock(&self.shared.0);
        if shared.left {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        shared.stream = Some(stream.try_clone()?);
        Ok(stream)
    }
}

/// Connect to the first address of a computer that answers.
fn dial(address: &str, wait: Duration) -> io::Result<TcpStream> {
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    let addresses = address
        .to_socket_addrs()
        .map_err(|_| io::Error::from(io::ErrorKind::NotFound))?;
    for address in addresses {
        match TcpStream::connect_timeout(&address, wait) {
            Ok(stream) => {
                stream.set_nodelay(true)?;
                stream.set_read_timeout(Some(SILENCE))?;
                stream.set_write_timeout(Some(SILENCE))?;
                return Ok(stream);
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}
