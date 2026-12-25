//! The side that joins a shared tree: it keeps a copy of the tree's file, read again each time the tree changes, and comes back by itself when the connection is lost.

use std::io::{self, BufReader, Read};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use super::secure::{self, Key, SecureStream};
use super::{SILENCE, ShareError, http, invalid, lock};

/// Between two tries.
const RETRY: Duration = Duration::from_secs(2);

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
    /// The first time: the address, with its port ([`super::parse_address`]), and the code.
    Code { address: String, code: String },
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
    Tree(PathBuf),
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

    /// Try again now, rather than at the end of the wait.
    pub fn retry(&self) {
        lock(&self.shared.0).retry = true;
        self.shared.1.notify_all();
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
            if !matches!(error, ShareError::Unreachable(_)) {
                return self.tell(GuestEvent::Ended(error));
            }
            self.tell(GuestEvent::Waiting(error));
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
        let body = json!({"name": self.name});
        let secure =
            SecureStream::with_key(self.connect(&member.address)?, &member.id, member.key)?;
        let mut reader = BufReader::new(secure);
        http::ask(reader.get_mut(), "POST", "/events", &body)?;
        match http::read_status(&mut reader)?.0 {
            200 => {}
            403 => return Err(ShareError::Revoked),
            _ => return Err(invalid("unexpected answer").into()),
        }
        // A change that comes while the tree is read is behind it in the stream: the tree is then read once more.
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
            Entry::Code { address, code } => (address.clone(), code.clone()),
        };
        let mut reader = BufReader::new(SecureStream::with_code(self.connect(&address)?, &code)?);
        http::ask(
            reader.get_mut(),
            "POST",
            "/guests",
            &json!({"name": self.name}),
        )?;
        let (status, length) = http::read_status(&mut reader)?;
        if status != 200 {
            return Err(ShareError::Code);
        }
        let mut answer = http::read_json(&mut reader, length)?;
        answer["address"] = address.into();
        let member = Membership::from_json(&answer).ok_or_else(|| invalid("unexpected answer"))?;
        self.keep(&member);
        Ok(member)
    }

    /// Copy the tree in a new file.
    fn read_tree(&mut self, member: &Membership) -> Result<(), ShareError> {
        let stream = dial(&member.address)?;
        let mut reader = BufReader::new(SecureStream::with_key(stream, &member.id, member.key)?);
        http::ask(reader.get_mut(), "GET", "/tree", &Value::Null)?;
        let (status, length) = http::read_status(&mut reader)?;
        if status != 200 {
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
                self.tell(GuestEvent::Tree(path));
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
        let stream = dial(address)?;
        let mut shared = lock(&self.shared.0);
        if shared.left {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        shared.stream = Some(stream.try_clone()?);
        Ok(stream)
    }
}

/// Connect to the first address of a computer that answers.
fn dial(address: &str) -> io::Result<TcpStream> {
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    let addresses = address
        .to_socket_addrs()
        .map_err(|_| io::Error::from(io::ErrorKind::NotFound))?;
    for address in addresses {
        match TcpStream::connect_timeout(&address, SILENCE) {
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
