//! The door of the browser extension (`extension/geneanet/`), a Saga addition (`port/notes.md`, M9): the page of a person on Geneanet goes from the browser to Saga, on this computer.
//!
//! It answers this computer only: the server listens on the loopback address. Web pages can reach that address too, so every request must come from an extension (its `Origin`, which a page cannot choose) and be for this address (its `Host`, against a site whose name leads here), and must hold the key its browser was given. A browser gets a key once, against the six digits Saga shows; a code serves once, for ten minutes, and bears few wrong tries.
//!
//! Unlike a shared tree ([`crate::share`]) nothing is encrypted: nothing leaves the computer, and a browser could not speak that tongue.

use std::io::{self, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::share::http::{number, read_body, read_lines};
use crate::share::secure::{random, to_hex};
use crate::share::{invalid, lock};

/// `PORT` of `extension/geneanet/link.js`.
pub const PORT: u16 = 41791;
/// `PROTOCOL` of `extension/geneanet/link.js`: a Saga and an extension with other numbers say so.
const PROTOCOL: u64 = 1;

/// The wrong tries a code bears, out of a million.
const MAX_FAILURES: u32 = 5;
const CODE_LASTS: Duration = Duration::from_secs(600);
const SILENCE: Duration = Duration::from_secs(30);
const MAX_CONNECTIONS: usize = 8;
/// The images of a person, in their original size.
const MAX_PERSON: u64 = 256 * 1024 * 1024;
const MAX_CODE: u64 = 1024;

/// A browser that has a key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Browser {
    /// "Firefox", as the extension says.
    pub name: String,
    /// The SHA-256 of its key: whoever reads the file where it is kept cannot send anything.
    key: String,
}

/// What a browser asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    /// Which tree is open.
    State,
    /// Whether the tree has this person, sent without images.
    Look(Vec<u8>),
    /// Take this person.
    Receive(Vec<u8>),
}

/// Answers a [`Call`], on the thread of its connection; `None` when no tree is open.
pub type Answer = Box<dyn Fn(Call) -> Option<Value> + Send + Sync>;
/// Hears that the browsers or the code changed.
pub type Notify = Box<dyn Fn() + Send + Sync>;

struct Code {
    digits: String,
    until: Instant,
    failures: u32,
}

struct State {
    browsers: Vec<Browser>,
    code: Option<Code>,
}

/// The open door.
pub struct Door {
    port: u16,
    state: Mutex<State>,
    open: AtomicBool,
    connections: AtomicUsize,
    answer: Answer,
    notify: Notify,
}

impl std::fmt::Debug for Door {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Door").field("port", &self.port).finish()
    }
}

struct Head {
    method: String,
    path: String,
    origin: String,
    key: String,
    length: u64,
}

fn digest(key: &str) -> String {
    to_hex(&Sha256::digest(key.as_bytes()))
}

/// Whether a request comes from an extension: a page has the address of its site there.
fn is_extension(origin: &str) -> bool {
    ["moz-extension://", "chrome-extension://"]
        .iter()
        .any(|scheme| origin.starts_with(scheme))
}

fn new_code() -> io::Result<String> {
    let number = u64::from_le_bytes(random::<8>()?) % 1_000_000;
    Ok(format!("{number:06}"))
}

impl Door {
    /// Open the door on `port` (0: a free one) to the `browsers` that have a key. An error when another program has the port, such as another Saga.
    pub fn open(
        port: u16,
        browsers: Vec<Browser>,
        answer: Answer,
        notify: Notify,
    ) -> io::Result<Arc<Self>> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let door = Arc::new(Door {
            port: listener.local_addr()?.port(),
            state: Mutex::new(State {
                browsers,
                code: None,
            }),
            open: AtomicBool::new(true),
            connections: AtomicUsize::new(0),
            answer,
            notify,
        });
        let server = Arc::clone(&door);
        thread::spawn(move || server.listen(&listener));
        Ok(door)
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn browsers(&self) -> Vec<Browser> {
        lock(&self.state).browsers.clone()
    }

    /// Take the key of a browser back.
    pub fn forget(&self, browser: &Browser) {
        lock(&self.state).browsers.retain(|b| b != browser);
        (self.notify)();
    }

    /// The six digits to type in the browser; `None` when they served, are too old or were tried wrongly too often.
    pub fn code(&self) -> Option<String> {
        let state = lock(&self.state);
        let code = state.code.as_ref()?;
        (code.failures < MAX_FAILURES && Instant::now() < code.until).then(|| code.digits.clone())
    }

    /// Other digits, in place of those there are.
    pub fn renew_code(&self) -> io::Result<()> {
        let digits = new_code()?;
        lock(&self.state).code = Some(Code {
            digits,
            until: Instant::now() + CODE_LASTS,
            failures: 0,
        });
        Ok(())
    }

    /// No code serves any more.
    pub fn drop_code(&self) {
        lock(&self.state).code = None;
    }

    /// Close the door: the thread that listens keeps it open otherwise.
    pub fn close(&self) {
        if self.open.swap(false, Ordering::SeqCst) {
            // Wake the thread that waits for a connection, so that the port is free again.
            let address = (Ipv4Addr::LOCALHOST, self.port).into();
            let _ = TcpStream::connect_timeout(&address, Duration::from_millis(500));
        }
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
            if self.connections.load(Ordering::SeqCst) >= MAX_CONNECTIONS {
                continue;
            }
            self.connections.fetch_add(1, Ordering::SeqCst);
            let door = Arc::clone(self);
            thread::spawn(move || {
                if let Err(error) = door.serve(stream) {
                    log::debug!("browser: {error}");
                }
                door.connections.fetch_sub(1, Ordering::SeqCst);
            });
        }
    }

    fn head(&self, reader: &mut BufReader<TcpStream>) -> io::Result<Head> {
        let (first, headers) = read_lines(reader)?;
        let header = |name: &str| {
            let mut found = headers.iter().filter(|(n, _)| n == name);
            found.next().map(|(_, v)| v.clone()).unwrap_or_default()
        };
        if header("host") != format!("127.0.0.1:{}", self.port) {
            return Err(invalid("for another host"));
        }
        let origin = header("origin");
        if !is_extension(&origin) {
            return Err(invalid("not from an extension"));
        }
        let mut words = first.split(' ');
        let (Some(method), Some(path)) = (words.next(), words.next()) else {
            return Err(invalid("not a request"));
        };
        let key = header("authorization");
        Ok(Head {
            method: method.to_owned(),
            path: path.to_owned(),
            origin,
            key: key.strip_prefix("Bearer ").unwrap_or_default().to_owned(),
            length: number(&headers, "content-length")?,
        })
    }

    fn serve(&self, stream: TcpStream) -> io::Result<()> {
        stream.set_read_timeout(Some(SILENCE))?;
        stream.set_write_timeout(Some(SILENCE))?;
        let mut reader = BufReader::new(stream);
        // Who is not an extension hears nothing, not even that Saga is there.
        let head = self.head(&mut reader)?;
        let (status, body) = self.reply(&head, &mut reader)?;
        let body = body.to_string();
        let text = format!(
            "HTTP/1.1 {status} -\r\nAccess-Control-Allow-Origin: {}\r\nAccess-Control-Allow-Headers: Authorization, Content-Type\r\nVary: Origin\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            head.origin,
            body.len(),
        );
        reader.get_mut().write_all(text.as_bytes())
    }

    fn reply(&self, head: &Head, reader: &mut BufReader<TcpStream>) -> io::Result<(u16, Value)> {
        let refused = |status: u16, why: &str| Ok((status, json!({ "error": why })));
        match (head.method.as_str(), head.path.as_str()) {
            ("OPTIONS", _) => return Ok((200, Value::Null)),
            ("POST", "/pair") => {
                let body = read_body(reader, head.length, MAX_CODE)?;
                let asked = serde_json::from_slice(&body).unwrap_or_default();
                return self.pair(&asked);
            }
            ("POST", "/state" | "/look" | "/person") => {}
            _ => return refused(404, "unknown"),
        }
        let key = digest(&head.key);
        if !lock(&self.state).browsers.iter().any(|b| b.key == key) {
            return refused(401, "unpaired");
        }
        let body = read_body(reader, head.length, MAX_PERSON)?;
        let call = match head.path.as_str() {
            "/look" => Call::Look(body),
            "/person" => Call::Receive(body),
            _ => Call::State,
        };
        match (self.answer)(call) {
            Some(mut answer) => {
                answer["protocol"] = PROTOCOL.into();
                Ok((200, answer))
            }
            None => refused(409, "no tree"),
        }
    }

    /// Give a key against the code.
    fn pair(&self, asked: &Value) -> io::Result<(u16, Value)> {
        if asked["protocol"] != PROTOCOL {
            return Ok((426, json!({ "error": "version", "protocol": PROTOCOL })));
        }
        let typed = asked["code"].as_str().unwrap_or_default();
        let good = self.code().is_some_and(|code| code == typed);
        let mut state = lock(&self.state);
        if !good {
            if let Some(code) = &mut state.code {
                code.failures += 1;
            }
            drop(state);
            (self.notify)();
            return Ok((403, json!({ "error": "code" })));
        }
        // Taken by one browser, even when two send it at once.
        if state.code.take().is_none_or(|code| code.digits != typed) {
            return Ok((403, json!({ "error": "code" })));
        }
        let key = to_hex(&random::<32>()?);
        let name = asked["name"].as_str().unwrap_or_default();
        let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
        state.browsers.push(Browser {
            name,
            key: digest(&key),
        });
        drop(state);
        (self.notify)();
        Ok((200, json!({ "key": key, "protocol": PROTOCOL })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    const EXTENSION: &str = "moz-extension://1234";

    fn door() -> Arc<Door> {
        let answer = |call| match call {
            Call::State => Some(json!({ "tree": "Moreau" })),
            Call::Look(_) => None,
            Call::Receive(bytes) => Some(json!({ "size": bytes.len() })),
        };
        Door::open(0, Vec::new(), Box::new(answer), Box::new(|| {})).unwrap()
    }

    /// The status and the body of the answer; 0 when the connection is closed without one.
    fn ask(
        door: &Door,
        path: &str,
        origin: &str,
        host: &str,
        key: &str,
        body: &str,
    ) -> (u16, Value) {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, door.port())).unwrap();
        let text = format!(
            "POST {path} HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\nAuthorization: Bearer {key}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(text.as_bytes()).unwrap();
        let mut answer = String::new();
        // A connection closed with something unread may be reset.
        let _ = stream.read_to_string(&mut answer);
        let Some((head, body)) = answer.split_once("\r\n\r\n") else {
            return (0, Value::Null);
        };
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, serde_json::from_str(body).unwrap())
    }

    fn good(door: &Door, path: &str, key: &str, body: &str) -> (u16, Value) {
        let host = format!("127.0.0.1:{}", door.port());
        ask(door, path, EXTENSION, &host, key, body)
    }

    fn pair(door: &Door, code: &str) -> (u16, Value) {
        let asked = json!({ "protocol": PROTOCOL, "name": "Firefox", "code": code });
        good(door, "/pair", "", &asked.to_string())
    }

    #[test]
    fn a_browser_gets_a_key_once_against_the_code() {
        let door = door();
        assert_eq!(pair(&door, "").0, 403);
        door.renew_code().unwrap();
        let code = door.code().unwrap();
        assert!(code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()));
        let (status, answer) = pair(&door, &code);
        assert_eq!(status, 200);
        let key = answer["key"].as_str().unwrap();
        // The code served.
        assert_eq!(door.code(), None);
        assert_eq!(pair(&door, &code).0, 403);

        assert_eq!(good(&door, "/state", key, "").1["tree"], "Moreau");
        assert_eq!(good(&door, "/person", key, "12345").1["size"], 5);
        assert_eq!(good(&door, "/look", key, "").0, 409);
        assert_eq!(good(&door, "/state", "another", "").0, 401);

        let [browser] = &door.browsers()[..] else {
            panic!("one browser")
        };
        assert_eq!(browser.name, "Firefox");
        // What is kept does not open the door.
        assert_eq!(good(&door, "/state", &browser.key, "").0, 401);
        door.forget(browser);
        assert_eq!(good(&door, "/state", key, "").0, 401);
    }

    #[test]
    fn a_code_bears_few_wrong_tries() {
        let door = door();
        door.renew_code().unwrap();
        let code = door.code().unwrap();
        let wrong = if code == "000000" { "000001" } else { "000000" };
        for _ in 0..MAX_FAILURES {
            assert_eq!(pair(&door, wrong).0, 403);
        }
        assert_eq!(door.code(), None);
        assert_eq!(pair(&door, &code).0, 403);
    }

    #[test]
    fn a_page_of_the_web_hears_nothing() {
        let door = door();
        let host = format!("127.0.0.1:{}", door.port());
        for (origin, host) in [
            ("https://gw.geneanet.org", host.as_str()),
            ("null", &host),
            ("", &host),
            (EXTENSION, "evil.example"),
        ] {
            assert_eq!(ask(&door, "/pair", origin, host, "", "{}").0, 0);
        }
    }

    #[test]
    fn an_extension_of_another_version_is_told_so() {
        let door = door();
        door.renew_code().unwrap();
        let asked = json!({ "protocol": 99, "code": door.code() });
        assert_eq!(good(&door, "/pair", "", &asked.to_string()).0, 426);
        // It is not a wrong try.
        assert!(door.code().is_some());
    }

    #[test]
    fn a_closed_door_gives_its_port_back() {
        let first = door();
        let port = first.port();
        first.close();
        thread::sleep(Duration::from_millis(200));
        TcpListener::bind((Ipv4Addr::LOCALHOST, port)).unwrap();
    }
}
