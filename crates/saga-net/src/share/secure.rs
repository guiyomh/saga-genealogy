//! The encrypted connection of a shared tree: Noise (`Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s`), with a key both computers know.
//!
//! The first time, they know a code only. Its first half says which code it is, and the second is the password of a SPAKE2 exchange, which gives both the same key if they have the same password, and lets who listens or guesses try one password for each connection to the server, never more. The server counts them ([`super::server`]). Afterwards the key is the one the server gave the guest.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use snow::{Builder, TransportState};
use spake2::{Ed25519Group, Identity, Password, Spake2};

use super::{PROTOCOL, ShareError, invalid};

const NOISE: &str = "Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s";
const MAGIC: &[u8; 4] = b"SAGA";
/// The largest message of Noise, and what is left of it for the text.
const MAX_FRAME: usize = 65535;
const MAX_TEXT: usize = MAX_FRAME - 16;
/// 32 letters and digits, without those that look alike (0 and O, 1 and I).
const ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
const HALF: usize = 3;

pub(crate) type Key = [u8; 32];

/// How a client says who it is, before anything is encrypted.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// With the first half of a code.
    Code,
    /// With the number of a guest who has a key.
    Guest,
}

pub(crate) fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(bytes)
}

pub(crate) fn new_key() -> io::Result<Key> {
    random()
}

/// A new number for a guest.
pub(super) fn new_id() -> io::Result<String> {
    Ok(to_hex(&random::<16>()?))
}

/// A new code: `K7M-42P`.
pub(super) fn new_code() -> io::Result<String> {
    let letters: String = random::<{ 2 * HALF }>()?
        .iter()
        .map(|byte| char::from(ALPHABET[usize::from(byte % 32)]))
        .collect();
    Ok(format!("{}-{}", &letters[..HALF], &letters[HALF..]))
}

/// The two halves of a code as it was typed, in any case, with its dash or not.
pub(super) fn code_halves(code: &str) -> Option<(String, String)> {
    let letters: String = code
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let known = letters.bytes().all(|b| ALPHABET.contains(&b));
    (known && letters.len() == 2 * HALF)
        .then(|| (letters[..HALF].to_owned(), letters[HALF..].to_owned()))
}

pub(crate) fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn key_from_hex(text: &str) -> Option<Key> {
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    let mut key = [0; 32];
    for (byte, pair) in key.iter_mut().zip(text.as_bytes().chunks(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(key)
}

fn write_frame(stream: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    let length = u16::try_from(bytes.len()).map_err(|_| invalid("a message is too long"))?;
    stream.write_all(&[&length.to_be_bytes(), bytes].concat())
}

fn read_frame(stream: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut length = [0; 2];
    stream.read_exact(&mut length)?;
    let mut bytes = vec![0; usize::from(u16::from_be_bytes(length))];
    stream.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn noise(error: snow::Error) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

/// The answers of the server to a greeting.
const WELCOME: u8 = 0;
const OTHER_VERSION: u8 = 1;
const UNKNOWN: u8 = 2;

/// The greeting of a client: what it is, its version, and who comes.
fn greeting(kind: Kind, id: &str) -> Vec<u8> {
    let kind = match kind {
        Kind::Code => b'c',
        Kind::Guest => b'g',
    };
    [MAGIC, &PROTOCOL.to_be_bytes()[..], &[kind], id.as_bytes()].concat()
}

/// A connection where everything is encrypted.
pub(crate) struct SecureStream<S> {
    stream: S,
    state: TransportState,
    /// What was received and not read yet.
    text: Vec<u8>,
    read: usize,
}

fn password_exchange<S: Read + Write>(
    stream: &mut S,
    password: &str,
    client: bool,
) -> io::Result<Key> {
    let password = Password::new(password.as_bytes());
    let (us, them) = (Identity::new(b"saga guest"), Identity::new(b"saga host"));
    let (state, message) = if client {
        Spake2::<Ed25519Group>::start_a(&password, &us, &them)
    } else {
        Spake2::<Ed25519Group>::start_b(&password, &us, &them)
    };
    write_frame(stream, &message)?;
    state
        .finish(&read_frame(stream)?)
        .ok()
        .and_then(|key| key.try_into().ok())
        .ok_or_else(|| invalid("the code exchange failed"))
}

impl<S: Read + Write> SecureStream<S> {
    /// The client's side, with a code or a guest's key.
    fn initiate(mut stream: S, kind: Kind, id: &str, secret: Secret) -> Result<Self, ShareError> {
        let greeting = greeting(kind, id);
        write_frame(&mut stream, &greeting)?;
        match read_frame(&mut stream)?.as_slice() {
            [WELCOME] => {}
            [OTHER_VERSION] => return Err(ShareError::Version),
            [UNKNOWN] => return Err(secret.refused()),
            _ => return Err(invalid("this is not Saga").into()),
        }
        let refused = secret.refused();
        let key = match secret {
            Secret::Password(password) => password_exchange(&mut stream, &password, true)?,
            Secret::Key(key) => key,
        };
        let mut noise_state = NOISE
            .parse()
            .and_then(|params| Builder::new(params).psk(0, &key))
            .and_then(|builder| builder.prologue(&greeting))
            .and_then(|builder| builder.build_initiator())
            .map_err(noise)?;
        let mut buffer = vec![0; MAX_FRAME];
        let n = noise_state.write_message(&[], &mut buffer).map_err(noise)?;
        write_frame(&mut stream, &buffer[..n])?;
        // The server closes the connection when the keys differ.
        let answer = read_frame(&mut stream).map_err(|error| match error.kind() {
            io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset => refused.clone(),
            _ => error.into(),
        })?;
        noise_state
            .read_message(&answer, &mut buffer)
            .map_err(|_| refused)?;
        Ok(Self::new(
            stream,
            noise_state.into_transport_mode().map_err(noise)?,
        ))
    }

    /// Come with the code of the sharing.
    pub(super) fn with_code(stream: S, code: &str) -> Result<Self, ShareError> {
        let (id, password) = code_halves(code).ok_or(ShareError::Code)?;
        Self::initiate(stream, Kind::Code, &id, Secret::Password(password))
    }

    /// Come back as a guest.
    pub(crate) fn with_key(stream: S, id: &str, key: Key) -> Result<Self, ShareError> {
        Self::initiate(stream, Kind::Guest, id, Secret::Key(key))
    }

    /// The server's side: `secret` finds what the guest who greets must know, or nothing when they are not expected. Returns who came.
    pub(crate) fn accept(
        mut stream: S,
        secret: impl FnOnce(Kind, &str) -> Option<Secret>,
    ) -> io::Result<(Self, Kind, String)> {
        let greeting = read_frame(&mut stream)?;
        let rest = greeting
            .strip_prefix(MAGIC)
            .filter(|rest| rest.len() >= 3)
            .ok_or_else(|| invalid("this is not Saga"))?;
        if rest[..2] != PROTOCOL.to_be_bytes() {
            write_frame(&mut stream, &[OTHER_VERSION])?;
            return Err(invalid("another version"));
        }
        let kind = match rest[2] {
            b'c' => Kind::Code,
            b'g' => Kind::Guest,
            _ => return Err(invalid("unknown greeting")),
        };
        let id = String::from_utf8_lossy(&rest[3..]).into_owned();
        let Some(secret) = secret(kind, &id) else {
            write_frame(&mut stream, &[UNKNOWN])?;
            return Err(invalid("unknown guest"));
        };
        write_frame(&mut stream, &[WELCOME])?;
        let key = match secret {
            Secret::Password(password) => password_exchange(&mut stream, &password, false)?,
            Secret::Key(key) => key,
        };
        let mut noise_state = NOISE
            .parse()
            .and_then(|params| Builder::new(params).psk(0, &key))
            .and_then(|builder| builder.prologue(&greeting))
            .and_then(|builder| builder.build_responder())
            .map_err(noise)?;
        let mut buffer = vec![0; MAX_FRAME];
        noise_state
            .read_message(&read_frame(&mut stream)?, &mut buffer)
            .map_err(noise)?;
        let n = noise_state.write_message(&[], &mut buffer).map_err(noise)?;
        write_frame(&mut stream, &buffer[..n])?;
        let state = noise_state.into_transport_mode().map_err(noise)?;
        Ok((Self::new(stream, state), kind, id))
    }

    fn new(stream: S, state: TransportState) -> Self {
        SecureStream {
            stream,
            state,
            text: Vec::new(),
            read: 0,
        }
    }
}

/// What a guest must know.
pub(crate) enum Secret {
    Password(String),
    Key(Key),
}

impl Secret {
    /// What the client says when the server does not accept it.
    fn refused(&self) -> ShareError {
        match self {
            Secret::Password(_) => ShareError::Code,
            Secret::Key(_) => ShareError::Revoked,
        }
    }
}

impl SecureStream<TcpStream> {
    /// Set here and not on a clone of the connection: on Windows, each clone has its own.
    pub(crate) fn set_read_timeout(&self, timeout: Duration) -> io::Result<()> {
        self.stream.set_read_timeout(Some(timeout))
    }
}

impl<S: Read> Read for SecureStream<S> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.read == self.text.len() {
            let mut length = [0; 2];
            match self.stream.read_exact(&mut length) {
                Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(0),
                other => other?,
            }
            let mut frame = vec![0; usize::from(u16::from_be_bytes(length))];
            self.stream.read_exact(&mut frame)?;
            self.text.resize(frame.len(), 0);
            let n = self
                .state
                .read_message(&frame, &mut self.text)
                .map_err(noise)?;
            self.text.truncate(n);
            self.read = 0;
        }
        let n = out.len().min(self.text.len() - self.read);
        out[..n].copy_from_slice(&self.text[self.read..self.read + n]);
        self.read += n;
        Ok(n)
    }
}

impl<S: Write> Write for SecureStream<S> {
    fn write(&mut self, text: &[u8]) -> io::Result<usize> {
        if text.is_empty() {
            return Ok(0);
        }
        let text = &text[..text.len().min(MAX_TEXT)];
        let mut frame = vec![0; text.len() + 16];
        let n = self.state.write_message(text, &mut frame).map_err(noise)?;
        write_frame(&mut self.stream, &frame[..n])?;
        Ok(text.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}
