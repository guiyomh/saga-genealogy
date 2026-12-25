//! The trial's program: its page in the web browser, and what the page asks for. See README.md.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod net;
mod share;
#[cfg(test)]
mod tests;

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::net::{IpAddr, TcpListener, TcpStream};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use share::{Answer, Client, Hub, Record, lock};

const PORT: u16 = 7979;
/// A page that is closed asks for nothing any more. A hidden one still asks once a minute.
const ABANDONED: Duration = Duration::from_secs(180);

enum Role {
    None,
    Server(Arc<Hub>),
    Client(Arc<Client>),
}

struct App {
    role: Mutex<Role>,
    journal: Arc<Mutex<Vec<(u64, String)>>>,
    seen: Mutex<Instant>,
    /// In the address of the page, so that no other page can use the program.
    token: String,
}

fn log(journal: &Mutex<Vec<(u64, String)>>, line: String) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let mut journal = lock(journal);
    if journal.len() < 500 {
        journal.push((now, line));
    }
}

fn main() -> io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let random = || RandomState::new().build_hasher().finish();
    let app = Arc::new(App {
        role: Mutex::new(Role::None),
        journal: Arc::default(),
        seen: Mutex::new(Instant::now()),
        token: format!("{:016x}{:016x}", random(), random()),
    });
    let url = format!(
        "http://127.0.0.1:{}/{}/",
        listener.local_addr()?.port(),
        app.token
    );
    if std::env::var_os("SAGA_TRIAL_NO_BROWSER").is_some() {
        println!("{url}");
    } else {
        open_browser(&url)?;
    }
    let watched = Arc::clone(&app);
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(10));
            if lock(&watched.seen).elapsed() > ABANDONED {
                std::process::exit(0);
            }
        }
    });
    for stream in listener.incoming().flatten() {
        let app = Arc::clone(&app);
        thread::spawn(move || answer(&app, &stream));
    }
    Ok(())
}

fn open_browser(url: &str) -> io::Result<()> {
    let mut command = if cfg!(target_os = "macos") {
        Command::new("/usr/bin/open")
    } else if cfg!(windows) {
        let mut command = Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler");
        command
    } else {
        Command::new("xdg-open")
    };
    command.arg(url).spawn().map(|_| ())
}

fn answer(app: &App, stream: &TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let request = net::read_request(stream)?;
    let Some(path) = request
        .path
        .strip_prefix('/')
        .and_then(|path| path.strip_prefix(app.token.as_str()))
    else {
        return net::respond_json(stream, 404, &Value::Null);
    };
    *lock(&app.seen) = Instant::now();
    let body = request.json();
    let text = |name: &str| body[name].as_str().unwrap_or("").trim().to_owned();
    match (request.method.as_str(), path) {
        ("GET", "/") => net::respond(
            stream,
            200,
            "text/html; charset=utf-8",
            include_bytes!("page.html"),
        ),
        ("GET", "/state") => net::respond_json(stream, 200, &state(app)),
        ("POST", "/serve") => {
            let result = start_server(app, &text("name"));
            net::respond_json(stream, 200, &json!({"error": result.err()}))
        }
        ("POST", "/join") => {
            start_client(app, &text("name"), &text("address"));
            net::respond_json(stream, 200, &json!({}))
        }
        ("POST", "/leave") => {
            leave(app);
            net::respond_json(stream, 200, &json!({}))
        }
        ("POST", "/save") => net::respond_json(stream, 200, &save(app, &body)),
        ("POST", "/quit") => {
            net::respond_json(stream, 200, &json!({}))?;
            std::process::exit(0);
        }
        _ => net::respond_json(stream, 404, &Value::Null),
    }
}

fn start_server(app: &App, name: &str) -> Result<(), String> {
    let mut role = lock(&app.role);
    if !matches!(*role, Role::None) {
        return Ok(());
    }
    let listener = TcpListener::bind(("0.0.0.0", PORT))
        .map_err(|error| format!("Le port {PORT} ne peut pas être ouvert : {error}"))?;
    let hub = Hub::new(name);
    let journal = Arc::clone(&app.journal);
    let known = Mutex::new(Vec::<IpAddr>::new());
    share::serve(Arc::clone(&hub), listener, move |address| {
        let mut known = lock(&known);
        if !known.contains(&address) {
            known.push(address);
            log(&journal, format!("Première visite de {address}"));
        }
    });
    log(&app.journal, format!("Serveur ouvert sur le port {PORT}"));
    *role = Role::Server(hub);
    Ok(())
}

/// `host:port` from what was typed or pasted.
fn host_of(address: &str) -> String {
    let address = address.trim();
    let address = address.strip_prefix("http://").unwrap_or(address);
    let address = address.trim_end_matches('/');
    if address.contains(':') {
        address.to_owned()
    } else {
        format!("{address}:{PORT}")
    }
}

fn start_client(app: &App, name: &str, address: &str) {
    let mut role = lock(&app.role);
    if !matches!(*role, Role::None) {
        return;
    }
    let host = host_of(address);
    log(&app.journal, format!("Connexion à {host}…"));
    let journal = Arc::clone(&app.journal);
    *role = Role::Client(Client::join(&host, name, move |line| log(&journal, line)));
}

fn leave(app: &App) {
    let mut role = lock(&app.role);
    match &*role {
        Role::None => return,
        Role::Server(hub) => {
            hub.open.store(false, Ordering::Relaxed);
            // The server waits for a connection before it sees that it is closed.
            let _ = TcpStream::connect(("127.0.0.1", PORT));
        }
        Role::Client(client) => client.open.store(false, Ordering::Relaxed),
    }
    log(&app.journal, "Arrêt".to_owned());
    *role = Role::None;
}

fn save(app: &App, body: &Value) -> Value {
    let (Some(index), Some(base), Some(note)) = (
        body["index"].as_u64(),
        body["base"].as_u64(),
        body["note"].as_str(),
    ) else {
        return json!({"error": "Demande illisible."});
    };
    let index = index as usize;
    // The lock is let go before the network is asked, which may take seconds.
    let (hub, client) = match &*lock(&app.role) {
        Role::None => (None, None),
        Role::Server(hub) => (Some(Arc::clone(hub)), None),
        Role::Client(client) => (None, Some(Arc::clone(client))),
    };
    let started = Instant::now();
    let answer = if let Some(hub) = hub {
        hub.change(index, base, note, &hub.people()[0])
    } else if let Some(client) = client {
        client.change(index, base, note)
    } else {
        return json!({"error": "Rien n’est partagé."});
    };
    let took = started.elapsed().as_millis();
    let (line, value) = match answer {
        Answer::Saved(record) => (
            format!("Enregistré : {} ({took} ms)", record.name),
            json!({"saved": show(&record)}),
        ),
        Answer::Conflict(record) => (
            format!("Conflit sur {}, modifiée par {}", record.name, record.by),
            json!({"conflict": show(&record)}),
        ),
        Answer::Failed(error) => (format!("Refusé : {error}"), json!({"error": error})),
    };
    log(&app.journal, line);
    value
}

fn show(record: &Record) -> Value {
    json!({"name": record.name, "note": record.note, "version": record.version, "by": record.by})
}

fn state(app: &App) -> Value {
    let mut state = json!({
        "system": format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        "journal": lock(&app.journal).iter().map(|(at, line)| json!([at, line])).collect::<Vec<_>>(),
    });
    let show_all = |records: &[Record]| records.iter().map(show).collect::<Vec<_>>();
    match &*lock(&app.role) {
        Role::None => state["role"] = Value::Null,
        Role::Server(hub) => {
            state["role"] = "server".into();
            state["connected"] = true.into();
            state["addresses"] = addresses().into();
            state["people"] = hub.people().into();
            state["records"] = show_all(&hub.records()).into();
        }
        Role::Client(client) => {
            let copy = lock(&client.copy).clone();
            state["role"] = "client".into();
            state["host"] = client.host.clone().into();
            state["connected"] = copy.connected.into();
            state["people"] = copy.people.into();
            state["records"] = show_all(&copy.records).into();
            state["error"] = if copy.refused {
                "Les deux programmes n’ont pas la même version.".into()
            } else {
                copy.error
                    .map(|(kind, message)| explain(kind, &message))
                    .into()
            };
        }
    }
    state
}

/// What to look at, for each way a connection fails.
fn explain(kind: io::ErrorKind, message: &str) -> String {
    use io::ErrorKind as Kind;
    let advice = match kind {
        Kind::HostUnreachable | Kind::NetworkUnreachable | Kind::PermissionDenied
            if cfg!(target_os = "macos") =>
        {
            "macOS bloque sans doute la connexion. Acceptez sa question, ou autorisez « Essai Saga » dans Réglages Système > Confidentialité et sécurité > Réseau local."
        }
        Kind::HostUnreachable | Kind::NetworkUnreachable => {
            "L’autre ordinateur est introuvable. Vérifiez l’adresse, et que les deux sont sur le même réseau."
        }
        Kind::ConnectionRefused => {
            "L’ordinateur répond, mais le partage n’y est pas ouvert. Cliquez sur « Partager » sur le serveur."
        }
        Kind::TimedOut | Kind::WouldBlock => {
            "Pas de réponse. Un pare-feu bloque peut-être le serveur, ou l’adresse est fausse."
        }
        _ => "La connexion a échoué.",
    };
    format!("{advice} ({message})")
}

/// The addresses of this computer on its local networks, those of homes first.
fn addresses() -> Vec<String> {
    let mut found: Vec<_> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|interface| match interface.ip() {
            IpAddr::V4(ip) if ip.is_private() => Some(ip),
            _ => None,
        })
        .collect();
    found.sort_by_key(|ip| (ip.octets()[0] != 192, *ip));
    found.dedup();
    found.iter().map(ToString::to_string).collect()
}
