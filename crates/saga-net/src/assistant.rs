//! The door of the AI assistants, a Saga addition (`port/notes.md`, M9): the changes the user accepted go from `saga mcp` to the Saga that has the tree open, which writes them.
//!
//! The door is on the loopback address, on a port the system chooses. Its port and its key, new each time a tree opens, are in a file of the user's data that only the user may read, named after the tree: who can read it could write the tree itself. The connection is that of a shared tree ([`crate::share::secure`]): it opens only when both sides have the key, so that neither a web page, nor another user, nor a program that took the port of a Saga gone gets anything, and two versions of Saga that do not understand each other say so.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::secret_file;
use crate::share::secure::{Key, Kind, Secret, SecureStream, new_key, to_hex};
use crate::share::wire::hex_key;
use crate::share::{ShareError, invalid, lock};

/// What the one who comes says it is.
const VISITOR: &str = "assistant";
/// A message: changes with the texts of the records, not the images.
const MAX_MESSAGE: u64 = 64 * 1024 * 1024;
const MAX_CONNECTIONS: usize = 8;
/// To answer, for a program that has the port of the door.
const GREETING: Duration = Duration::from_secs(5);
/// Between the greeting and the changes: the tree is copied meanwhile.
const SILENCE: Duration = Duration::from_secs(60);
/// Before the window takes the changes.
const TAKE: Duration = Duration::from_secs(10);
/// To write them once taken.
const WRITE: Duration = Duration::from_secs(60);

/// Why the open Saga did not write a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Refusal {
    /// The user is editing one of its records.
    Editing,
    /// The tree is not any more as the change found it.
    Changed,
    ReadOnly,
    /// Saga is doing something else, an import for example.
    Busy,
    /// For the reason given, in the user's language.
    Other(String),
}

/// What was written: the first changes, all of them without a refusal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub written: usize,
    pub refusal: Option<Refusal>,
}

/// Changes the user accepted, whose sender waits for the answer.
#[derive(Debug)]
pub struct Proposal {
    /// Each as `saga_db::changes::Change::to_json` gives it.
    pub changes: Vec<Value>,
    taken: Arc<AtomicBool>,
    answer: Sender<Saved>,
}

impl Proposal {
    /// Before anything is written: `false` when nobody waits any more, and it must not be.
    pub fn take(&self) -> bool {
        !self.taken.swap(true, Ordering::SeqCst)
    }

    pub fn answer(self, saved: Saved) {
        // Whoever asked may be gone.
        let _ = self.answer.send(saved);
    }
}

/// Where the door of a tree is, as its file says.
#[derive(Serialize, Deserialize)]
struct Place {
    port: u16,
    #[serde(with = "hex_key")]
    key: Key,
}

/// The file of the door of the tree at `path`.
fn place_file(path: &Path) -> io::Result<PathBuf> {
    let path = std::fs::canonicalize(path)?;
    let name = to_hex(&Sha256::digest(path.as_os_str().as_encoded_bytes()));
    let data = Path::new(&saga_calc::config::user_dirs().user_data);
    Ok(data.join("doors").join(format!("{name}.json")))
}

struct Server {
    key: Key,
    open: AtomicBool,
    connections: AtomicUsize,
    /// Where the proposals go; the receiver learns that the door is closed when it is gone.
    proposals: Mutex<Sender<Proposal>>,
}

/// The open door of a tree; it closes when it is dropped.
pub struct Door {
    port: u16,
    file: PathBuf,
    text: String,
    server: Arc<Server>,
}

impl std::fmt::Debug for Door {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Door").field("port", &self.port).finish()
    }
}

impl Door {
    /// Open the door of the tree at `path`: the changes accepted go to `proposals`.
    pub fn open(path: &Path, proposals: Sender<Proposal>) -> io::Result<Self> {
        let file = place_file(path)?;
        let key = new_key()?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let text = serde_json::to_string(&Place { port, key })?;
        secret_file::write(&file, &text)?;
        let server = Arc::new(Server {
            key,
            open: AtomicBool::new(true),
            connections: AtomicUsize::new(0),
            proposals: Mutex::new(proposals),
        });
        let listening = Arc::clone(&server);
        thread::spawn(move || listening.listen(&listener));
        Ok(Door {
            port,
            file,
            text,
            server,
        })
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.server.open.store(false, Ordering::SeqCst);
        // Wake the thread that waits for a connection.
        let address = (Ipv4Addr::LOCALHOST, self.port).into();
        let _ = TcpStream::connect_timeout(&address, Duration::from_millis(500));
        // The file of a door opened since on the same tree stays.
        if std::fs::read_to_string(&self.file).is_ok_and(|text| text == self.text) {
            let _ = std::fs::remove_file(&self.file);
        }
    }
}

impl Server {
    fn listen(self: &Arc<Self>, listener: &TcpListener) {
        for stream in listener.incoming() {
            if !self.open.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = stream else {
                thread::sleep(Duration::from_millis(50));
                continue;
            };
            if self.connections.load(Ordering::SeqCst) >= MAX_CONNECTIONS {
                continue;
            }
            self.connections.fetch_add(1, Ordering::SeqCst);
            let server = Arc::clone(self);
            thread::spawn(move || {
                if let Err(error) = server.serve(stream) {
                    log::debug!("assistant: {error}");
                }
                server.connections.fetch_sub(1, Ordering::SeqCst);
            });
        }
    }

    fn serve(&self, stream: TcpStream) -> io::Result<()> {
        stream.set_read_timeout(Some(GREETING))?;
        stream.set_write_timeout(Some(GREETING))?;
        let raw = stream.try_clone()?;
        let (mut stream, _, _) = SecureStream::accept(stream, |kind, id| {
            (kind == Kind::Guest && id == VISITOR).then_some(Secret::Key(self.key))
        })?;
        raw.set_read_timeout(Some(SILENCE))?;
        let changes = receive(&mut stream)?;
        let saved = self.propose(changes)?;
        send(&mut stream, &saved)
    }

    /// Have the window write the changes, and wait for it.
    fn propose(&self, changes: Vec<Value>) -> io::Result<Saved> {
        let (answer, answered) = channel();
        let taken = Arc::new(AtomicBool::new(false));
        let proposal = Proposal {
            changes,
            taken: Arc::clone(&taken),
            answer,
        };
        let busy = Saved {
            written: 0,
            refusal: Some(Refusal::Busy),
        };
        // The tree closes.
        if !self.open.load(Ordering::SeqCst) || lock(&self.proposals).send(proposal).is_err() {
            return Ok(busy);
        }
        match answered.recv_timeout(TAKE) {
            Ok(saved) => Ok(saved),
            // Refused here, it will not be written later.
            Err(_) if !taken.swap(true, Ordering::SeqCst) => Ok(busy),
            Err(RecvTimeoutError::Timeout) => {
                let saved = answered.recv_timeout(WRITE);
                saved.map_err(|_| invalid("no answer from the window"))
            }
            Err(RecvTimeoutError::Disconnected) => Err(invalid("no answer from the window")),
        }
    }
}

/// A message is a line of JSON.
fn send(stream: &mut impl Write, message: &(impl Serialize + ?Sized)) -> io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    stream.write_all(&line)?;
    stream.flush()
}

fn receive<T: for<'de> Deserialize<'de>>(stream: &mut impl Read) -> io::Result<T> {
    let mut line = Vec::new();
    BufReader::new(stream)
        .take(MAX_MESSAGE)
        .read_until(b'\n', &mut line)?;
    if line.last() != Some(&b'\n') {
        return Err(invalid("a message cut short"));
    }
    Ok(serde_json::from_slice(&line)?)
}

/// Why the Saga that has a tree open is not reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreached {
    /// No Saga of this user has the tree open, or it is too old to have a door.
    Closed,
    /// It is of another version, which does not understand this one.
    Version,
}

/// The Saga that has a tree open, ready to be given changes.
pub struct Reached {
    stream: SecureStream<TcpStream>,
}

impl std::fmt::Debug for Reached {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reached").finish_non_exhaustive()
    }
}

/// Reach the Saga that has the tree at `path` open.
pub fn reach(path: &Path) -> Result<Reached, Unreached> {
    let connect = || -> Result<Reached, ShareError> {
        let text = std::fs::read_to_string(place_file(path)?)?;
        let place: Place = serde_json::from_str(&text).map_err(io::Error::from)?;
        let address = (Ipv4Addr::LOCALHOST, place.port).into();
        let stream = TcpStream::connect_timeout(&address, GREETING)?;
        stream.set_read_timeout(Some(GREETING))?;
        stream.set_write_timeout(Some(GREETING))?;
        let raw = stream.try_clone()?;
        let stream = SecureStream::with_key(stream, VISITOR, place.key)?;
        raw.set_read_timeout(Some(TAKE + WRITE + GREETING))?;
        Ok(Reached { stream })
    };
    connect().map_err(|error| match error {
        ShareError::Version => Unreached::Version,
        error => {
            log::info!("the open Saga: {error:?}");
            Unreached::Closed
        }
    })
}

impl Reached {
    /// Have the changes written, in the order given. After an error, whether they were is not known.
    pub fn save(mut self, changes: &[Value]) -> io::Result<Saved> {
        send(&mut self.stream, changes)?;
        receive(&mut self.stream)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Receiver;

    use serde_json::json;

    /// A file that stands for a tree.
    fn tree(name: &str) -> PathBuf {
        let name = format!("saga-door-{}-{name}.saga", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, "").unwrap();
        path
    }

    fn door(path: &Path) -> (Door, Receiver<Proposal>) {
        let (proposals, received) = channel();
        (Door::open(path, proposals).unwrap(), received)
    }

    #[test]
    fn changes_reach_the_saga_that_has_the_tree_open() {
        let path = tree("reach");
        assert_eq!(reach(&path).unwrap_err(), Unreached::Closed);
        let (door, received) = door(&path);
        let window = thread::spawn(move || {
            let proposal = received.recv().unwrap();
            assert_eq!(proposal.changes, [json!({"message": "a"}), json!(2)]);
            assert!(proposal.take());
            proposal.answer(Saved {
                written: 1,
                refusal: Some(Refusal::Editing),
            });
            // The door closes: nothing more comes.
            assert!(received.recv().is_err());
        });
        // Another tree has another door.
        assert_eq!(reach(&tree("other")).unwrap_err(), Unreached::Closed);
        let saved = reach(&path)
            .unwrap()
            .save(&[json!({"message": "a"}), json!(2)])
            .unwrap();
        assert_eq!((saved.written, saved.refusal), (1, Some(Refusal::Editing)));
        let file = place_file(&path).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        drop(door);
        window.join().unwrap();
        assert!(!file.exists());
        assert_eq!(reach(&path).unwrap_err(), Unreached::Closed);
    }

    #[test]
    fn without_the_key_nothing_is_received() {
        let path = tree("key");
        let (door, received) = door(&path);
        let place = Place {
            port: door.port,
            key: new_key().unwrap(),
        };
        std::fs::write(
            place_file(&path).unwrap(),
            serde_json::to_string(&place).unwrap(),
        )
        .unwrap();
        assert_eq!(reach(&path).unwrap_err(), Unreached::Closed);
        // What a web page can send.
        let mut page = TcpStream::connect((Ipv4Addr::LOCALHOST, door.port)).unwrap();
        page.write_all(b"POST / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n[]\n")
            .unwrap();
        drop(page);
        drop(door);
        assert!(received.recv().is_err());
    }

    #[test]
    fn changes_refused_while_the_window_is_busy_are_not_written_later() {
        let path = tree("busy");
        let (_door, received) = door(&path);
        let saved = reach(&path).unwrap().save(&[json!(1)]).unwrap();
        assert_eq!(saved.refusal, Some(Refusal::Busy));
        assert!(!received.recv().unwrap().take());
    }
}
