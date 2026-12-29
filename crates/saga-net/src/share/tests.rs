use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;

use super::client::{Entry, GuestEvent, MediaCopy, Membership, Visit};
use super::server::{Guest, Host, HostEvent};
use super::{FileSent, Lock, MAX_FILE, Refusal, ShareError, parse_address, show_address};

const WAIT: Duration = Duration::from_secs(20);

struct Shared {
    host: Arc<Host>,
    events: Receiver<HostEvent>,
    tree: Arc<Mutex<Vec<u8>>>,
}

fn share(guests: Vec<Guest>) -> Shared {
    let tree = Arc::new(Mutex::new(vec![7; 200_000]));
    let (tx, events) = channel();
    let tx = Mutex::new(tx);
    let read = Arc::clone(&tree);
    let host = Host::start(
        "Anne",
        "Famille Moreau",
        guests,
        0,
        Box::new(move || Ok(read.lock().unwrap().clone())),
        Box::new(|path| (path == "photos/henri.jpg").then(photo)),
        Box::new(keep),
        Box::new(move |event| {
            let _ = tx.lock().unwrap().send(event);
        }),
    )
    .unwrap();
    Shared { host, events, tree }
}

/// The owner's side takes what starts with "image", and says what it was told of it.
fn keep(file: &FileSent, bytes: &[u8]) -> Result<String, Refusal> {
    if !bytes.starts_with(b"image") {
        return Err(Refusal::Kind);
    }
    let record = file.record.as_deref().unwrap_or("-");
    Ok(format!("{record}|{}|{}", file.name, bytes.len()))
}

/// The only media file of the tree.
fn photo() -> PathBuf {
    let file = std::env::temp_dir().join(format!("saga-share-{}.jpg", std::process::id()));
    if !file.exists() {
        std::fs::write(&file, vec![3; 300_000]).unwrap();
    }
    file
}

impl Shared {
    fn address(&self) -> String {
        format!("127.0.0.1:{}", self.host.port())
    }

    fn code(&self) -> String {
        self.host.code().unwrap()
    }

    fn until(&self, wanted: &HostEvent) {
        while self.events.recv_timeout(WAIT).unwrap() != *wanted {}
    }
}

struct Guesting {
    visit: Visit,
    events: Receiver<GuestEvent>,
    dir: PathBuf,
}

impl Drop for Guesting {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn join(entry: Entry, name: &str) -> Guesting {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("saga-share-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (tx, events) = channel();
    let visit = Visit::start(
        entry,
        name,
        &dir,
        Box::new(move |event| {
            let _ = tx.send(event);
        }),
    );
    Guesting { visit, events, dir }
}

fn with_code(shared: &Shared, code: &str) -> Guesting {
    named(shared, code, "Marie-Anne")
}

fn named(shared: &Shared, code: &str, name: &str) -> Guesting {
    let (address, code) = (shared.address(), code.to_owned());
    let known = None;
    join(
        Entry::Code {
            address,
            code,
            known,
        },
        name,
    )
}

impl Guesting {
    fn next<T>(&self, pick: impl Fn(GuestEvent) -> Option<T>) -> T {
        loop {
            if let Some(found) = pick(self.events.recv_timeout(WAIT).unwrap()) {
                return found;
            }
        }
    }

    fn tree(&self) -> Vec<u8> {
        self.next(|event| match event {
            GuestEvent::Tree { path, .. } => Some(std::fs::read(path).unwrap()),
            _ => None,
        })
    }

    fn member(&self) -> Membership {
        self.next(|event| match event {
            GuestEvent::Member(member) if !member.host.is_empty() => Some(member),
            _ => None,
        })
    }

    fn end(&self) -> ShareError {
        self.next(|event| match event {
            GuestEvent::Ended(error) => Some(error),
            _ => None,
        })
    }
}

#[test]
fn a_guest_joins_with_a_code_then_comes_back_without_it() {
    let shared = share(Vec::new());
    let code = shared.code();
    // As a person types it.
    let guest = with_code(
        &shared,
        &format!(" {} ", code.to_lowercase().replace('-', "")),
    );
    assert_eq!(guest.tree(), vec![7; 200_000]);
    let member = guest.member();
    assert_eq!((&*member.title, &*member.host), ("Famille Moreau", "Anne"));
    shared.until(&HostEvent::Joined("Marie-Anne".to_owned()));
    assert_eq!(shared.host.people(), ["Anne", "Marie-Anne"]);
    let state = shared.host.guests().remove(0);
    assert!(state.online && state.write);
    guest.visit.leave();
    shared.until(&HostEvent::Left("Marie-Anne".to_owned()));

    // Typed again, the code brings back the same guest.
    let guest = join(
        Entry::Code {
            address: shared.address(),
            code: code.clone(),
            known: Some(member.clone()),
        },
        "Marie-Anne",
    );
    assert_eq!(guest.member().id, member.id);
    assert_eq!(shared.host.guests().len(), 1);
    drop(guest);

    // Both sides keep what they need, over a restart.
    let guests: Vec<Guest> = shared.host.saved_guests();
    let guests = guests
        .iter()
        .map(|g| Guest::from_json(&g.to_json()).unwrap());
    let mut again = share(guests.collect());
    shared.host.stop();
    assert_ne!(again.code(), code);
    again.tree = Arc::clone(&again.tree);
    let mut saved = member.to_json();
    saved["address"] = again.address().into();
    let guest = join(
        Entry::Member(Membership::from_json(&saved).unwrap()),
        "Marie",
    );
    assert_eq!(guest.tree().len(), 200_000);
    again.until(&HostEvent::Joined("Marie".to_owned()));
}

#[test]
fn a_change_reaches_the_guests() {
    let shared = share(Vec::new());
    let guest = with_code(&shared, &shared.code());
    guest.tree();
    *shared.tree.lock().unwrap() = b"changed".to_vec();
    shared.host.changed();
    assert_eq!(guest.tree(), b"changed");
}

#[test]
fn one_code_serves_everyone_until_someone_is_put_out() {
    let shared = share(Vec::new());
    let code = shared.code();
    let first = named(&shared, &code, "Marie");
    first.tree();
    let second = named(&shared, &code, "Paul");
    second.tree();
    assert_eq!(shared.host.people(), ["Anne", "Marie", "Paul"]);
    let member = first.member();
    let id = member.id.clone();
    shared.host.revoke(&id).unwrap();
    assert_eq!(first.end(), ShareError::Revoked);
    // What she then tries to save is refused for what it is, not as a lost connection.
    assert_eq!(
        first.visit.change(&serde_json::json!({"late": true})),
        Err(Refusal::Revoked)
    );
    assert_eq!(join(Entry::Member(member), "x").end(), ShareError::Revoked);
    // She knows the code: it is another one.
    assert_eq!(with_code(&shared, &code).end(), ShareError::Code);
    named(&shared, &shared.code(), "Louise").tree();
    shared.host.stop();
    assert_eq!(second.end(), ShareError::Stopped);
}

#[test]
fn a_code_is_blocked_after_ten_wrong_tries() {
    let shared = share(Vec::new());
    let code = shared.code();
    let last = if code.ends_with('2') { "3" } else { "2" };
    let wrong = format!("{}{last}", &code[..code.len() - 1]);
    for _ in 0..10 {
        assert_eq!(with_code(&shared, &wrong).end(), ShareError::Code);
    }
    assert_eq!(shared.host.code(), None);
    assert_eq!(with_code(&shared, &code).end(), ShareError::Code);
    shared.host.renew_code().unwrap();
    with_code(&shared, &shared.code()).tree();
}

#[test]
fn the_media_files_of_the_tree_are_copied_and_no_other() {
    let shared = share(Vec::new());
    let guest = with_code(&shared, &shared.code());
    guest.tree();
    let media = guest.visit.media();
    let copy = guest.dir.join("copy.jpg");
    let ask = |path: &str, limit| media.copy(path, limit, &copy).unwrap();
    assert_eq!(ask("photos/henri.jpg", 299_999), MediaCopy::TooLong);
    assert!(!copy.exists());
    assert_eq!(ask("photos/henri.jpg", 300_000), MediaCopy::Copied(300_000));
    assert_eq!(std::fs::read(&copy).unwrap(), vec![3; 300_000]);
    for path in ["/etc/passwd", "photos/../photos/henri.jpg", ""] {
        assert_eq!(ask(path, u64::MAX), MediaCopy::Absent, "{path}");
    }
}

#[test]
fn a_guest_sends_a_file_to_the_tree() {
    let shared = share(Vec::new());
    let guest = with_code(&shared, &shared.code());
    guest.tree();
    let media = guest.visit.media();
    let mut image = b"image".to_vec();
    image.resize(3_000_000, 9);
    let mut file = FileSent {
        name: "l’été\r\nX: 1.jpg".to_owned(),
        record: None,
    };
    let kept = media.send(&file, &image).unwrap();
    assert_eq!(kept, "-|l’été\r\nX: 1.jpg|3000000");
    file.record = Some("https://archives.example/1".to_owned());
    let kept = media.send(&file, b"image").unwrap();
    assert!(kept.starts_with("https://archives.example/1|"));
    assert_eq!(media.send(&file, b"program"), Err(Refusal::Kind));
    let long = vec![0; MAX_FILE as usize + 1];
    assert_eq!(media.send(&file, &long), Err(Refusal::TooLong));

    // Who only reads sends nothing, and hears why although the file is long.
    let id = shared.host.guests()[0].id.clone();
    shared.host.allow(&id, false).unwrap();
    assert_eq!(media.send(&file, &image), Err(Refusal::ReadOnly));
    shared.host.revoke(&id).unwrap();
    assert_eq!(media.send(&file, &image), Err(Refusal::Revoked));
    shared.host.stop();
    drop(shared);
    assert!(media.send(&file, &image).is_err());
}

/// The interface of the owner: it writes what `count` guests' changes ask, unless they hold a record of another.
fn writes(shared: &Shared, count: usize) {
    let host = &shared.host;
    for _ in 0..count {
        let proposal = loop {
            if let HostEvent::Change(proposal) = shared.events.recv_timeout(WAIT).unwrap() {
                break proposal;
            }
        };
        assert!(proposal.take());
        let handle = proposal.change["handle"].as_str().unwrap().to_owned();
        let by = Some(&*proposal.guest);
        let answer = host.start_change(by, vec![handle]);
        proposal.answer(answer.map(|()| host.end_change(by, Some(&proposal.change))));
    }
}

fn handles(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn everyone_hears_of_a_change_in_order() {
    let shared = share(Vec::new());
    let first = with_code(&shared, &shared.code());
    first.tree();
    let second = with_code(&shared, &shared.code());
    second.tree();
    let change = |handle: &str| json!({"handle": handle});
    std::thread::scope(|scope| {
        scope.spawn(|| {
            assert_eq!(first.visit.change(&change("a")), Ok(1));
            assert_eq!(second.visit.change(&change("b")), Ok(2));
        });
        writes(&shared, 2);
    });
    // The owner's own.
    shared.host.start_change(None, handles(&["c"])).unwrap();
    assert_eq!(shared.host.end_change(None, Some(&change("c"))), 3);
    for guest in [&first, &second] {
        let told: Vec<_> = (0..3)
            .map(|_| {
                guest.next(|event| match event {
                    GuestEvent::Change { number, change, .. } => Some((number, change)),
                    _ => None,
                })
            })
            .collect();
        assert_eq!(told, [(1, change("a")), (2, change("b")), (3, change("c"))]);
    }
    // A copy says what it holds.
    shared.host.changed();
    let number = first.next(|event| match event {
        GuestEvent::Tree { number, .. } => Some(number),
        _ => None,
    });
    assert_eq!(number, 3);
}

#[test]
fn what_someone_edits_is_held_for_them() {
    let shared = share(Vec::new());
    let host = &shared.host;
    let first = with_code(&shared, &shared.code());
    first.tree();
    let second = with_code(&shared, &shared.code());
    second.tree();
    let name = "Marie-Anne".to_owned();
    assert_eq!(first.visit.hold(&handles(&["a", "b"])), Ok(0));
    let locked = Refusal::Locked(name.clone());
    assert_eq!(
        second.visit.hold(&handles(&["b", "c"])),
        Err(locked.clone())
    );
    assert_eq!(host.hold(handles(&["a"])), Err(locked.clone()));
    assert_eq!(host.start_change(None, handles(&["a"])), Err(locked));
    let seen = second.next(|event| match event {
        GuestEvent::Locks(locks) => locks.into_iter().next(),
        _ => None,
    });
    let wanted = Lock {
        id: host.guests()[0].id.clone(),
        name,
        handles: handles(&["a", "b"]),
    };
    assert_eq!(seen, wanted);
    // Other records are free, and the ones given back too.
    assert_eq!(second.visit.hold(&handles(&["c"])), Ok(0));
    assert_eq!(first.visit.hold(&[]), Ok(0));
    assert_eq!(host.hold(handles(&["a"])), Ok(()));
    let owner = Refusal::Locked("Anne".to_owned());
    assert_eq!(first.visit.hold(&handles(&["a"])), Err(owner));
    // Who leaves holds nothing.
    second.visit.leave();
    while host.locks().len() > 1 {
        shared.events.recv_timeout(WAIT).unwrap();
    }
    assert_eq!(host.hold(handles(&["a", "c"])), Ok(()));
}

#[test]
fn a_guest_who_only_reads_changes_nothing() {
    let shared = share(Vec::new());
    let guest = with_code(&shared, &shared.code());
    guest.tree();
    assert_eq!(guest.visit.hold(&handles(&["a"])), Ok(0));
    let id = shared.host.guests()[0].id.clone();
    shared.host.allow(&id, false).unwrap();
    guest.next(|event| (event == GuestEvent::Rights(false)).then_some(()));
    assert!(shared.host.locks().is_empty());
    let change = json!({"handle": "a"});
    assert_eq!(guest.visit.change(&change), Err(Refusal::ReadOnly));
    assert_eq!(guest.visit.hold(&handles(&["a"])), Err(Refusal::ReadOnly));
    let saved = shared.host.saved_guests()[0].to_json();
    assert_eq!(saved["write"], false);
    // The interface does not answer: the change is not written later.
    shared.host.allow(&id, true).unwrap();
    assert_eq!(guest.visit.change(&change), Err(Refusal::Busy));
    let late = loop {
        if let HostEvent::Change(late) = shared.events.recv_timeout(WAIT).unwrap() {
            break late;
        }
    };
    assert!(!late.take());
}

/// A server that stops answering, and comes back at the same address.
#[test]
fn a_lost_connection_comes_back() {
    let shared = share(Vec::new());
    let relay = Relay::start(shared.address());
    let code = shared.code();
    let address = relay.address.clone();
    let guest = join(
        Entry::Code {
            address,
            code,
            known: None,
        },
        "Marie",
    );
    guest.tree();
    relay.cut();
    guest.next(|event| matches!(event, GuestEvent::Waiting(_)).then_some(()));
    guest.tree();
}

/// Whether who listens sees the second half of the code, once a guest has come with it. The rest of what they must not see is checked at the same time.
fn code_passes_in_clear() -> bool {
    let shared = share(Vec::new());
    *shared.tree.lock().unwrap() = b"Famille Moreau, un secret".repeat(10);
    let relay = Relay::start(shared.address());
    let code = shared.code();
    let address = relay.address.clone();
    let guest = join(
        Entry::Code {
            address,
            code: code.clone(),
            known: None,
        },
        "Marie-Anne",
    );
    guest.tree();
    let seen = relay.seen.lock().unwrap().clone();
    assert!(seen.len() > 1000);
    let (first, second) = code.split_once('-').unwrap();
    let found = |text: &str| seen.windows(text.len()).any(|w| w == text.as_bytes());
    // The first half only says which code it is.
    assert!(found(first));
    for text in ["Marie-Anne", "Moreau", "secret", "HTTP"] {
        assert!(!found(text), "{text}");
    }
    found(second)
}

/// Nobody who listens sees the code, the names or the tree. Three letters or digits may be by chance in the encrypted bytes, or in the number of the guest: only a code seen each time passes in clear.
#[test]
fn nothing_passes_in_clear() {
    assert!(!(0..3).all(|_| code_passes_in_clear()));
}

#[test]
fn a_stranger_gets_nothing() {
    let shared = share(Vec::new());
    for greeting in [&b"GET / HTTP/1.1\r\n\r\n"[..], b"\x00\x02xx", b""] {
        let mut stream = TcpStream::connect(shared.address()).unwrap();
        stream.write_all(greeting).unwrap();
        stream.shutdown(std::net::Shutdown::Write).unwrap();
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer);
        assert!(answer.is_empty());
    }
    let mut stream = TcpStream::connect(shared.address()).unwrap();
    stream.write_all(b"\x00\x08SAGA\xff\xffcK").unwrap();
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    assert_eq!(answer, [0, 1, 1]);
}

#[test]
fn the_addresses_people_type() {
    assert_eq!(
        parse_address(" 192.168.1.20 ").unwrap(),
        "192.168.1.20:41790"
    );
    assert_eq!(parse_address("192.168.1.20:80").unwrap(), "192.168.1.20:80");
    assert_eq!(parse_address("mac.local").unwrap(), "mac.local:41790");
    assert_eq!(parse_address("fe80::1").unwrap(), "[fe80::1]:41790");
    for wrong in ["", "  ", "http://a", "a b", "a:b", ":80"] {
        assert_eq!(parse_address(wrong), None, "{wrong}");
    }
    assert_eq!(show_address("192.168.1.20:41790"), "192.168.1.20");
    assert_eq!(show_address("192.168.1.20:80"), "192.168.1.20:80");
}

/// Passes the bytes between a guest and a server, keeps them, and can cut the connections.
struct Relay {
    address: String,
    seen: Arc<Mutex<Vec<u8>>>,
    streams: Arc<Mutex<Vec<TcpStream>>>,
}

impl Relay {
    fn start(to: String) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let relay = Relay {
            address: listener.local_addr().unwrap().to_string(),
            seen: Arc::default(),
            streams: Arc::default(),
        };
        let (seen, streams) = (Arc::clone(&relay.seen), Arc::clone(&relay.streams));
        std::thread::spawn(move || {
            for guest in listener.incoming() {
                let (guest, server) = (guest.unwrap(), TcpStream::connect(&to).unwrap());
                for (from, into) in [(&guest, &server), (&server, &guest)] {
                    let mut from = from.try_clone().unwrap();
                    let mut into = into.try_clone().unwrap();
                    let seen = Arc::clone(&seen);
                    std::thread::spawn(move || -> io::Result<()> {
                        let mut buffer = [0; 4096];
                        loop {
                            let n = from.read(&mut buffer)?;
                            seen.lock().unwrap().extend(&buffer[..n]);
                            if n == 0 {
                                return into.shutdown(std::net::Shutdown::Both);
                            }
                            into.write_all(&buffer[..n])?;
                        }
                    });
                }
                streams.lock().unwrap().extend([guest, server]);
            }
        });
        relay
    }

    fn cut(&self) {
        for stream in self.streams.lock().unwrap().drain(..) {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }
}

/// A guest kept without the right to write, as a file of another version might hold, may only read.
#[test]
fn a_guest_without_a_written_right_only_reads() {
    let key = "0".repeat(64);
    let kept = serde_json::json!({"id": "a", "name": "Marie", "key": key});
    assert_eq!(Guest::from_json(&kept).unwrap().to_json()["write"], false);
    let kept = serde_json::json!({"id": "a", "name": "Marie", "key": key, "write": true});
    assert_eq!(Guest::from_json(&kept).unwrap().to_json()["write"], true);
}

/// What comes from the network and is not a request or an answer is refused, never read without end nor a reason to stop: a request cut anywhere, bytes changed, a length that lies. The changes are drawn from a fixed seed.
#[test]
fn what_is_not_a_request_is_refused() {
    use super::http::{read_answer, read_request, read_request_json};

    let valid =
        b"POST /changes HTTP/1.1\r\nContent-Length: 13\r\nX-Change: 4\r\n\r\n{\"number\": 4}";
    let mut seed = 0x5A6A_2026_1227_0003u64;
    let mut draw = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below.max(1) as u64) as usize
    };
    for _ in 0..2000 {
        let mut bytes = valid.to_vec();
        match draw(3) {
            0 => bytes.truncate(draw(bytes.len())),
            1 => {
                for _ in 0..=draw(4) {
                    let at = draw(bytes.len());
                    bytes[at] = draw(256) as u8;
                }
            }
            _ => {
                let length = format!("Content-Length: {}", u64::MAX - draw(3) as u64);
                bytes = String::from_utf8_lossy(&bytes)
                    .replace("Content-Length: 13", &length)
                    .into_bytes();
            }
        }
        let _ = read_request(&mut io::BufReader::new(&bytes[..]));
        let _ = read_answer(&mut io::BufReader::new(&bytes[..]));
    }
    // A length beyond what a request may hold is refused before anything is kept for it.
    assert!(read_request_json(&mut io::empty(), 99_999_999_999).is_err());
}
