//! A tree shared with other computers of the local network (a Saga addition, `port/notes.md`, M9): this window shares its tree, or shows the one another computer shares. What passes between them is `saga_net::share`; how it looks is `crate::sharing::parts`.
//!
//! The guest's window shows a copy of the tree's file, in the cache, deleted at the end of the visit. The changes of the others are written on it as they come (`crate::sharing::joint_editing`); a new copy, read when the connection comes back or when a tool changed the whole tree, only gives what differs.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use saga_db::changes::Change;
use saga_net::share::client::{GuestEvent, Membership, Visit};
use saga_net::share::server::{Guest, Host};
use saga_net::share::{Lock, ShareError};
use serde_json::{Map, Value, json};

use crate::i18n::tr;
use crate::sharing::joint_editing::Link;
use crate::sharing::shared_media::{HostMedia, MediaCopies};

/// What is kept from one session to the next, in `sharing.json` of the user's data: it holds keys, so only the user may read it.
#[derive(Debug, Default)]
pub(crate) struct Store {
    /// The user's name for the others, once given.
    pub(crate) name: Option<String>,
    /// The guests of each tree, by the path of its file.
    guests: Map<String, Value>,
    /// The trees joined, the last first.
    pub(crate) joined: Vec<Membership>,
    /// The file is there and could not be read: it is not written over with what this session knows, which is less.
    unreadable: bool,
}

impl Store {
    fn path() -> PathBuf {
        Path::new(&saga_calc::config::user_dirs().user_data).join("sharing.json")
    }

    pub(crate) fn load() -> Self {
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

    pub(crate) fn save(&self) {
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

    pub(crate) fn guests(&self, path: &Path) -> Vec<Guest> {
        let guests = self.guests.get(&*path.to_string_lossy());
        let guests = guests.and_then(Value::as_array).into_iter().flatten();
        guests.filter_map(Guest::from_json).collect()
    }

    pub(crate) fn keep_guests(&mut self, path: &Path, guests: &[Guest]) {
        let guests: Vec<Value> = guests.iter().map(Guest::to_json).collect();
        self.guests
            .insert(path.to_string_lossy().into_owned(), guests.into());
        self.save();
    }

    pub(crate) fn keep_membership(&mut self, member: Membership) {
        self.joined.retain(|m| m.id != member.id);
        self.joined.insert(0, member);
        self.save();
    }

    pub(crate) fn forget(&mut self, id: &str) {
        self.joined.retain(|m| m.id != id);
        self.save();
    }
}

/// Write a file that only the user may read, in place of the earlier one at once.
pub(crate) fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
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
    pub(crate) path: PathBuf,
    pub(crate) title: String,
    /// What is not told change by change, at the last look (`DbGeneric::shared_settings`).
    pub(crate) settings: Option<Value>,
}

/// This window visits the tree of another computer.
pub(crate) struct Visiting {
    pub(crate) visit: Rc<Visit>,
    pub(crate) events: Rc<Receiver<GuestEvent>>,
    pub(crate) link: Rc<RefCell<Link>>,
    pub(crate) dir: PathBuf,
    /// The media files of the tree.
    pub(crate) media: MediaCopies,
    /// Some came since the lists were read.
    pub(crate) media_came: bool,
    /// The address as it is shown.
    pub(crate) address: String,
    pub(crate) member: Option<Membership>,
    pub(crate) people: Vec<String>,
    /// The connection is lost, or not there yet.
    pub(crate) waiting: bool,
    /// The connection was lost since the tree was last read.
    pub(crate) lost: bool,
    /// The owner stopped sharing, or took the access away, while something was being typed here.
    pub(crate) ended: Option<ShareError>,
    /// The tree is shown.
    pub(crate) shown: bool,
    /// The copy being read; an older one that ends its reading is dropped.
    pub(crate) reading: Option<PathBuf>,
    /// The changes to write once the copy is read, with their number and who made them.
    pub(crate) pending: VecDeque<(u64, String, Change)>,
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
    /// Someone else changed the same things as this user (`crate::sharing::joint_editing`).
    Choose,
}

/// Where the copies of the visited trees are, a folder for each visit.
fn copies_dir() -> PathBuf {
    Path::new(&saga_calc::config::user_dirs().user_cache).join("shared")
}

/// Delete the copies a Saga that did not end well left: those of another day, for another Saga may be open.
pub(crate) fn remove_old_copies() {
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
pub(crate) fn new_copies_dir() -> std::io::Result<PathBuf> {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = copies_dir().join(format!("{}-{next}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(dir)
}

/// The name the others see: the one given before, else the researcher's of the preferences, else the account's.
pub(crate) fn default_name(store: &Store) -> String {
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
pub(crate) fn join_error(error: &ShareError) -> String {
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
