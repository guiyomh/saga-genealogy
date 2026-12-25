//! What is shared: the records, the server that alone changes them, and a client's copy of them.

use std::io;
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::net;

/// Two programs with other numbers refuse each other.
pub const PROTOCOL: u64 = 1;
const PING: Duration = Duration::from_secs(3);
/// Longer than two pings: a connection that says nothing is lost.
const SILENCE: Duration = Duration::from_secs(8);
const RETRY: Duration = Duration::from_secs(2);

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub name: String,
    pub note: String,
    pub version: u64,
    pub by: String,
}

impl Record {
    fn json(&self) -> Value {
        json!({"name": self.name, "note": self.note, "version": self.version, "by": self.by})
    }

    fn read(value: &Value) -> Option<Self> {
        Some(Record {
            name: value["name"].as_str()?.to_owned(),
            note: value["note"].as_str()?.to_owned(),
            version: value["version"].as_u64()?,
            by: value["by"].as_str()?.to_owned(),
        })
    }
}

/// The answer to a change.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Saved(Record),
    /// The record has changed since the version the change starts from: here it is now.
    Conflict(Record),
    Failed(String),
}

struct Subscriber {
    name: String,
    events: Sender<Value>,
}

/// The server's records, and who listens to them.
pub struct Hub {
    name: String,
    state: Mutex<HubState>,
    pub open: AtomicBool,
}

struct HubState {
    records: Vec<Record>,
    subscribers: Vec<Subscriber>,
}

impl Hub {
    pub fn new(name: &str) -> Arc<Self> {
        let people = [
            ("Jeanne Exemple", "Couturière à Nantes."),
            ("Paul Exemple", "Marin, trois voyages connus."),
            ("Lucie Modèle", "Baptême à retrouver."),
        ];
        let records = people
            .iter()
            .map(|(name, note)| Record {
                name: (*name).to_owned(),
                note: (*note).to_owned(),
                version: 1,
                by: String::new(),
            })
            .collect();
        Arc::new(Hub {
            name: name.to_owned(),
            state: Mutex::new(HubState {
                records,
                subscribers: Vec::new(),
            }),
            open: AtomicBool::new(true),
        })
    }

    pub fn records(&self) -> Vec<Record> {
        lock(&self.state).records.clone()
    }

    /// Everyone connected, the server first.
    pub fn people(&self) -> Vec<String> {
        people(&self.name, &lock(&self.state))
    }

    /// Make the change unless the record has changed since `base`, and tell everyone, in the order of the changes.
    pub fn change(&self, index: usize, base: u64, note: &str, by: &str) -> Answer {
        let mut state = lock(&self.state);
        let Some(record) = state.records.get_mut(index) else {
            return Answer::Failed("Fiche inconnue.".to_owned());
        };
        if record.version != base {
            return Answer::Conflict(record.clone());
        }
        record.version += 1;
        record.note = note.to_owned();
        record.by = by.to_owned();
        let record = record.clone();
        let event = json!({"type": "change", "index": index, "record": record.json()});
        tell(&mut state, &event);
        Answer::Saved(record)
    }

    /// The whole state, then what follows it, with nothing lost in between.
    fn subscribe(&self, name: &str) -> Receiver<Value> {
        let (events, receiver) = channel();
        let mut state = lock(&self.state);
        let records: Vec<Value> = state.records.iter().map(Record::json).collect();
        let _ = events.send(json!({"type": "state", "protocol": PROTOCOL, "records": records}));
        state.subscribers.push(Subscriber {
            name: name.to_owned(),
            events,
        });
        self.tell_people(&mut state);
        receiver
    }

    /// Forget those who no longer listen.
    fn sweep(&self) {
        let mut state = lock(&self.state);
        let before = state.subscribers.len();
        state
            .subscribers
            .retain(|s| s.events.send(json!({"type": "ping"})).is_ok());
        if state.subscribers.len() != before {
            self.tell_people(&mut state);
        }
    }

    fn tell_people(&self, state: &mut HubState) {
        let event = json!({"type": "people", "people": people(&self.name, state)});
        tell(state, &event);
    }
}

fn people(server: &str, state: &HubState) -> Vec<String> {
    let clients = state.subscribers.iter().map(|s| s.name.clone());
    std::iter::once(server.to_owned()).chain(clients).collect()
}

fn tell(state: &mut HubState, event: &Value) {
    for subscriber in &state.subscribers {
        let _ = subscriber.events.send(event.clone());
    }
}

/// Whether an address belongs to this computer or to a local network.
fn is_local(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}

/// Answer the clients on `listener` until the hub closes. `on_client` is told each address that connects.
pub fn serve(hub: Arc<Hub>, listener: TcpListener, on_client: impl Fn(IpAddr) + Send + 'static) {
    let sweeper = Arc::clone(&hub);
    thread::spawn(move || {
        while sweeper.open.load(Ordering::Relaxed) {
            thread::sleep(PING);
            sweeper.sweep();
        }
    });
    thread::spawn(move || {
        for stream in listener.incoming() {
            if !hub.open.load(Ordering::Relaxed) {
                break;
            }
            let Ok(stream) = stream else {
                thread::sleep(Duration::from_millis(50));
                continue;
            };
            let Ok(peer) = stream.peer_addr() else {
                continue;
            };
            if !is_local(peer.ip()) {
                continue;
            }
            on_client(peer.ip());
            let hub = Arc::clone(&hub);
            thread::spawn(move || answer(&hub, &stream));
        }
    });
}

fn answer(hub: &Hub, stream: &TcpStream) -> io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(SILENCE))?;
    stream.set_write_timeout(Some(SILENCE))?;
    let request = net::read_request(stream)?;
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/hello") => net::respond_json(
            stream,
            200,
            &json!({"protocol": PROTOCOL, "name": hub.name}),
        ),
        ("POST", "/changes") => {
            let change = request.json();
            let (Some(index), Some(base), Some(note), Some(by)) = (
                change["index"].as_u64(),
                change["base"].as_u64(),
                change["note"].as_str(),
                change["by"].as_str(),
            ) else {
                return net::respond_json(stream, 400, &json!({"error": "bad change"}));
            };
            match hub.change(index as usize, base, note, by) {
                Answer::Saved(record) => net::respond_json(stream, 200, &record.json()),
                Answer::Conflict(record) => net::respond_json(stream, 409, &record.json()),
                Answer::Failed(error) => net::respond_json(stream, 404, &json!({"error": error})),
            }
        }
        // The name of who listens is in the body: hence POST.
        ("POST", "/events") => {
            let name = request.json()["name"]
                .as_str()
                .unwrap_or("Sans nom")
                .to_owned();
            net::start_events(stream)?;
            let events = hub.subscribe(&name);
            while hub.open.load(Ordering::Relaxed) {
                match events.recv_timeout(SILENCE) {
                    Ok(event) => net::send_event(stream, &event)?,
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            Ok(())
        }
        _ => net::respond_json(stream, 404, &json!({"error": "unknown"})),
    }
}

/// What a client knows of its server.
#[derive(Clone, Debug, Default)]
pub struct Copy {
    pub records: Vec<Record>,
    pub people: Vec<String>,
    pub connected: bool,
    /// Why it is not connected.
    pub error: Option<(io::ErrorKind, String)>,
    pub refused: bool,
}

pub struct Client {
    pub host: String,
    pub name: String,
    pub copy: Mutex<Copy>,
    pub open: AtomicBool,
}

impl Client {
    /// Follow the server at `host` until the client closes, coming back each time the connection is lost. `log` is told what happens.
    pub fn join(host: &str, name: &str, log: impl Fn(String) + Send + 'static) -> Arc<Self> {
        let client = Arc::new(Client {
            host: host.to_owned(),
            name: name.to_owned(),
            copy: Mutex::default(),
            open: AtomicBool::new(true),
        });
        let follower = Arc::clone(&client);
        thread::spawn(move || {
            let mut said = String::new();
            while follower.open.load(Ordering::Relaxed) {
                let error = match follower.follow(&log) {
                    Ok(()) => return,
                    Err(error) => error,
                };
                let was_connected = {
                    let mut copy = lock(&follower.copy);
                    copy.error = Some((error.kind(), error.to_string()));
                    std::mem::take(&mut copy.connected)
                };
                let message = format!("{:?} : {error}", error.kind());
                if was_connected || said != message {
                    let what = if was_connected {
                        "Connexion perdue"
                    } else {
                        "Connexion impossible"
                    };
                    log(format!("{what} ({message})"));
                    said = message;
                }
                thread::sleep(RETRY);
            }
        });
        client
    }

    /// One connection, until it is lost; `Ok` when there is no point in trying again.
    fn follow(&self, log: &impl Fn(String)) -> io::Result<()> {
        let started = Instant::now();
        let (_, hello) = net::call(&self.host, "GET", "/hello", &Value::Null, SILENCE)?;
        let took = started.elapsed();
        if hello["protocol"] != PROTOCOL {
            log("Le serveur a une autre version : connexion refusée".to_owned());
            lock(&self.copy).refused = true;
            return Ok(());
        }
        let name = json!({"name": self.name});
        let mut events = net::events(&self.host, "/events", &name, SILENCE)?;
        while self.open.load(Ordering::Relaxed) {
            let event = events.next()?;
            let mut copy = lock(&self.copy);
            match event["type"].as_str() {
                Some("state") => {
                    copy.records = event["records"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Record::read)
                        .collect();
                    copy.connected = true;
                    copy.error = None;
                    log(format!(
                        "Connecté à « {} », premier échange en {} ms",
                        hello["name"].as_str().unwrap_or("?"),
                        took.as_millis()
                    ));
                }
                Some("change") => {
                    let index = event["index"].as_u64().unwrap_or(u64::MAX) as usize;
                    if let (Some(slot), Some(record)) =
                        (copy.records.get_mut(index), Record::read(&event["record"]))
                    {
                        if record.by != self.name {
                            log(format!(
                                "Changement reçu de {} : {}",
                                record.by, record.name
                            ));
                        }
                        *slot = record;
                    }
                }
                Some("people") => {
                    copy.people = event["people"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|name| name.as_str().map(str::to_owned))
                        .collect();
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn change(&self, index: usize, base: u64, note: &str) -> Answer {
        if !lock(&self.copy).connected {
            return Answer::Failed("Pas de connexion : lecture seule.".to_owned());
        }
        let change = json!({"index": index, "base": base, "note": note, "by": self.name});
        match net::call(&self.host, "POST", "/changes", &change, SILENCE) {
            Ok((200, record)) => Record::read(&record).map(Answer::Saved),
            Ok((409, record)) => Record::read(&record).map(Answer::Conflict),
            Ok((status, _)) => Some(Answer::Failed(format!("Le serveur a répondu {status}."))),
            Err(error) => Some(Answer::Failed(format!("Envoi impossible : {error}"))),
        }
        .unwrap_or_else(|| Answer::Failed("Réponse illisible.".to_owned()))
    }
}
