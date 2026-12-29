//! Just enough HTTP/1.1 for a shared tree: one request for each connection, and server-sent events.

use std::io::{self, BufRead, Read, Write};

use serde::Serialize;
use serde_json::Value;

use super::wire::{Event, FileSent};

use super::invalid;

const MAX_HEAD: u64 = 16 * 1024;
/// The body of a request; an answer has the limit its reader gives.
const MAX_REQUEST: u64 = 16 * 1024 * 1024;
/// The number of the last change a copy of the tree holds.
const CHANGE_HEADER: &str = "saga-change";
/// What a guest says of the file they send, in JSON.
pub(super) const FILE_HEADER: &str = "saga-file";

pub(super) struct Request {
    pub method: String,
    pub path: String,
    /// The length of the body, which follows.
    pub length: u64,
    pub file: Option<FileSent>,
}

struct Head {
    first: String,
    /// The length of the body.
    length: u64,
    change: u64,
}

/// The first line of a request or an answer, and its headers.
pub(crate) fn read_lines(reader: &mut impl BufRead) -> io::Result<(String, Vec<(String, String)>)> {
    let mut head = reader.take(MAX_HEAD);
    let mut first = String::new();
    head.read_line(&mut first)?;
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        if head.read_line(&mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let line = line.trim_end();
        if line.is_empty() {
            return Ok((first.trim_end().to_owned(), headers));
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.to_lowercase(), value.trim().to_owned()));
        }
    }
}

/// The number a header gives, 0 without it.
pub(crate) fn number(headers: &[(String, String)], name: &str) -> io::Result<u64> {
    let mut values = headers.iter().filter(|(n, _)| n == name);
    let value = values.next().map(|(_, value)| value.parse());
    value.unwrap_or(Ok(0)).map_err(|_| invalid("not a number"))
}

fn read_head(reader: &mut impl BufRead) -> io::Result<Head> {
    let (first, headers) = read_lines(reader)?;
    Ok(Head {
        first,
        length: number(&headers, "content-length")?,
        change: number(&headers, CHANGE_HEADER)?,
    })
}

pub(crate) fn read_body(reader: &mut impl Read, length: u64, limit: u64) -> io::Result<Vec<u8>> {
    if length > limit {
        return Err(invalid("too long"));
    }
    let mut body = Vec::new();
    if reader.take(length).read_to_end(&mut body)? as u64 != length {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(body)
}

pub(super) fn read_request(reader: &mut impl BufRead) -> io::Result<Request> {
    let (first, headers) = read_lines(reader)?;
    let mut words = first.split(' ');
    let (Some(method), Some(path)) = (words.next(), words.next()) else {
        return Err(invalid("not a request"));
    };
    Ok(Request {
        method: method.to_owned(),
        path: path.to_owned(),
        length: number(&headers, "content-length")?,
        file: headers
            .iter()
            .find(|(name, _)| name == FILE_HEADER)
            .and_then(|(_, file)| serde_json::from_str(file).ok()),
    })
}

/// The body of a request in JSON; one that is not is nothing.
pub(super) fn read_request_json(reader: &mut impl Read, length: u64) -> io::Result<Value> {
    let body = read_body(reader, length, MAX_REQUEST)?;
    Ok(serde_json::from_slice(&body).unwrap_or(Value::Null))
}

/// A copy of the tree, which holds the changes up to the number `change`.
pub(super) fn respond_tree(stream: &mut impl Write, change: u64, tree: &[u8]) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 200 -\r\nContent-Type: application/x-saga-tree\r\n{CHANGE_HEADER}: {change}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        tree.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(tree)
}

/// The first `length` bytes of a file.
pub(super) fn respond_file(
    stream: &mut impl Write,
    file: impl Read,
    length: u64,
) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 200 -\r\nContent-Type: application/octet-stream\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(head.as_bytes())?;
    let mut file = io::BufReader::with_capacity(64 * 1024, file.take(length));
    io::copy(&mut file, stream)?;
    Ok(())
}

pub(super) fn respond_json(
    stream: &mut impl Write,
    status: u16,
    body: &impl Serialize,
) -> io::Result<()> {
    let body = serde_json::to_string(body)?;
    let head = format!(
        "HTTP/1.1 {status} -\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all((head + &body).as_bytes())
}

pub(super) fn start_events(stream: &mut impl Write) -> io::Result<()> {
    stream.write_all(
        b"HTTP/1.1 200 -\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
    )
}

pub(super) fn send_event(stream: &mut impl Write, event: &Event) -> io::Result<()> {
    let event = serde_json::to_string(event)?;
    stream.write_all(format!("data: {event}\n\n").as_bytes())
}

pub(super) fn ask(
    stream: &mut impl Write,
    method: &str,
    path: &str,
    body: &impl Serialize,
) -> io::Result<()> {
    let body = serde_json::to_value(body)?;
    let body = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: saga\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all((head + &body).as_bytes())
}

/// Send a file to `/files`.
pub(super) fn send_file(stream: &mut impl Write, file: &FileSent, bytes: &[u8]) -> io::Result<()> {
    // JSON escapes the ends of lines: the header is one line whatever the name.
    let head = format!(
        "POST /files HTTP/1.1\r\nHost: saga\r\n{FILE_HEADER}: {}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        serde_json::to_string(file)?,
        bytes.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(bytes)
}

/// The head of an answer.
pub(super) struct Answer {
    pub status: u16,
    /// The length of the body.
    pub length: u64,
    /// For a copy of the tree, the number of the last change it holds.
    pub change: u64,
}

pub(super) fn read_answer(reader: &mut impl BufRead) -> io::Result<Answer> {
    let head = read_head(reader)?;
    let status = head
        .first
        .strip_prefix("HTTP/1.1 ")
        .and_then(|rest| rest.get(..3))
        .and_then(|status| status.parse().ok())
        .ok_or_else(|| invalid("not an HTTP answer"))?;
    Ok(Answer {
        status,
        length: head.length,
        change: head.change,
    })
}

/// The body of an answer in JSON.
pub(super) fn read_json(reader: &mut impl Read, length: u64) -> io::Result<Value> {
    serde_json::from_slice(&read_body(reader, length, MAX_REQUEST)?)
        .map_err(|_| invalid("not JSON"))
}

/// The next event of a stream.
pub(super) fn next_event(reader: &mut impl BufRead) -> io::Result<Event> {
    loop {
        let mut line = String::new();
        if reader.by_ref().take(MAX_REQUEST).read_line(&mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        if let Some(data) = line.strip_prefix("data: ") {
            let value = serde_json::from_str(data).map_err(|_| invalid("not JSON"))?;
            return Ok(Event::of(value));
        }
    }
}
