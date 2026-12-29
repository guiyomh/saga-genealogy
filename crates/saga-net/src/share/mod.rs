//! A tree shared between computers of one local network: the Saga that has it open serves it ([`server`]), others join it with an address and a code ([`client`]).
//!
//! Requests and answers are HTTP/1.1 with JSON, one request per connection, and a stream of server-sent events that says what happens on the other side (`port/notes.md`, M9). All of it goes through an encrypted connection ([`secure`]): the code of the sharing, the same for everyone and new each time, serves to agree on a key that both computers keep.

pub mod client;
pub(crate) mod http;
pub(crate) mod secure;
pub mod server;
pub(crate) mod wire;

use std::io;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub use wire::FileSent;

/// Two versions of Saga with other numbers refuse each other.
pub const PROTOCOL: u16 = 3;
/// The port a shared tree is served on, unless another program has it.
pub const PORT: u16 = 41790;
/// The longest media file a guest sends to the tree: a page of a register scanned without loss is well under it.
pub const MAX_FILE: u64 = 100 * 1024 * 1024;

/// How long the owner's Saga has to write a change of a guest, who waits for it.
const WRITE: Duration = Duration::from_secs(3);
const PING: Duration = Duration::from_secs(3);
/// Longer than two pings: a connection that says nothing is lost.
const SILENCE: Duration = Duration::from_secs(8);

/// Why a computer does not join a shared tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShareError {
    /// Nobody answers at the address, or no more: it can be tried again.
    Unreachable(io::ErrorKind),
    /// What was typed is not an address.
    Address,
    /// The other Saga has another version.
    Version,
    /// The code is wrong, is an earlier one, or was tried too often.
    Code,
    /// This computer is not invited any more.
    Revoked,
    /// The owner of the tree stopped sharing it.
    Stopped,
    /// The other computer answered something else than expected, or its tree could not be read or kept.
    Failed(String),
}

/// Why a guest's change is not made, or a record not opened for editing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Someone else, by their name, is editing it.
    Locked(String),
    /// It is not any more as this computer has it.
    Changed,
    /// The guest may only read.
    ReadOnly,
    /// The change brings the path of a file the tree does not have.
    Media,
    /// The file sent is neither an image nor a PDF.
    Kind,
    /// The file sent is longer than [`MAX_FILE`].
    TooLong,
    /// The file sent could not be written on the owner's computer.
    NotKept,
    /// The owner's Saga is doing something else.
    Busy,
    /// The connection is lost.
    Cut,
    /// The owner's Saga is an earlier one, which takes no file. Never sent: the guest's side says it.
    Earlier,
    /// The guest is not invited any more: the owner put them out, or sharing began again with another code. Never sent: the guest's side says it when the owner's does not know it any more.
    Revoked,
}

/// The records someone is editing: nobody else may change them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lock {
    /// The guest, or empty for the owner of the tree.
    pub id: String,
    pub name: String,
    pub handles: Vec<String>,
}

impl From<io::Error> for ShareError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::InvalidData | io::ErrorKind::StorageFull => {
                ShareError::Failed(error.to_string())
            }
            kind => ShareError::Unreachable(kind),
        }
    }
}

pub(crate) fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

/// What a person types for an address: `192.168.1.20`, a computer's name, with its port or not. `None` when it cannot be one.
pub fn parse_address(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().any(|c| c.is_whitespace() || c == '/') {
        return None;
    }
    if let Ok(ip) = text.parse::<IpAddr>() {
        return Some(SocketAddr::new(ip, PORT).to_string());
    }
    match text.rsplit_once(':') {
        Some((host, port)) => {
            (!host.is_empty() && port.parse::<u16>().is_ok()).then(|| text.to_owned())
        }
        None => Some(format!("{text}:{PORT}")),
    }
}

/// An address as it is shown: without the port when it is the usual one.
pub fn show_address(address: &str) -> &str {
    address
        .strip_suffix(PORT.to_string().as_str())
        .and_then(|address| address.strip_suffix(':'))
        .unwrap_or(address)
}

/// The address of this computer on its local network, the one the system would use to reach others; nothing is sent. The addresses of virtual networks are so left out.
pub fn local_address() -> Option<IpAddr> {
    ["192.0.2.1:9", "192.168.0.1:9", "10.0.0.1:9"]
        .iter()
        .filter_map(|to| {
            let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
            socket.connect(to).ok()?;
            Some(socket.local_addr().ok()?.ip())
        })
        .find(|ip| is_local(*ip) && !ip.is_loopback())
}

/// Whether an address belongs to this computer or to a local network.
fn is_local(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}

#[cfg(test)]
mod tests;
