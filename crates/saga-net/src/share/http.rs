//! Just enough HTTP/1.1 for a shared tree: one request for each connection, and server-sent events.

use std::io::{self, BufRead, Read, Write};

use serde_json::Value;

use super::invalid;

const MAX_HEAD: u64 = 16 * 1024;
/// The body of a request; an answer has the limit its reader gives.
const MAX_REQUEST: u64 = 64 * 1024;

pub(super) struct Request {
    pub method: String,
    pub path: String,
    pub body: Value,
}

/// The first line and the length of the body.
fn read_head(reader: &mut impl BufRead) -> io::Result<(String, u64)> {
    let mut head = reader.take(MAX_HEAD);
    let mut first = String::new();
    head.read_line(&mut first)?;
    let mut length = 0;
    loop {
        let mut line = String::new();
        if head.read_line(&mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let line = line.trim_end();
        if line.is_empty() {
            return Ok((first.trim_end().to_owned(), length));
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().map_err(|_| invalid("bad length"))?;
        }
    }
}

fn read_body(reader: &mut impl Read, length: u64, limit: u64) -> io::Result<Vec<u8>> {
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
    let (first, length) = read_head(reader)?;
    let mut words = first.split(' ');
    let (Some(method), Some(path)) = (words.next(), words.next()) else {
        return Err(invalid("not a request"));
    };
    let body = read_body(reader, length, MAX_REQUEST)?;
    Ok(Request {
        method: method.to_owned(),
        path: path.to_owned(),
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    })
}

pub(super) fn respond(
    stream: &mut impl Write,
    status: u16,
    kind: &str,
    body: &[u8],
) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status} -\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)
}

pub(super) fn respond_json(stream: &mut impl Write, status: u16, body: &Value) -> io::Result<()> {
    respond(
        stream,
        status,
        "application/json",
        body.to_string().as_bytes(),
    )
}

pub(super) fn start_events(stream: &mut impl Write) -> io::Result<()> {
    stream.write_all(
        b"HTTP/1.1 200 -\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
    )
}

pub(super) fn send_event(stream: &mut impl Write, event: &Value) -> io::Result<()> {
    stream.write_all(format!("data: {event}\n\n").as_bytes())
}

pub(super) fn ask(
    stream: &mut impl Write,
    method: &str,
    path: &str,
    body: &Value,
) -> io::Result<()> {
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

/// The head of an answer: its status and the length of its body.
pub(super) fn read_status(reader: &mut impl BufRead) -> io::Result<(u16, u64)> {
    let (first, length) = read_head(reader)?;
    let status = first
        .strip_prefix("HTTP/1.1 ")
        .and_then(|rest| rest.get(..3))
        .and_then(|status| status.parse().ok())
        .ok_or_else(|| invalid("not an HTTP answer"))?;
    Ok((status, length))
}

/// The body of an answer in JSON.
pub(super) fn read_json(reader: &mut impl Read, length: u64) -> io::Result<Value> {
    serde_json::from_slice(&read_body(reader, length, MAX_REQUEST)?)
        .map_err(|_| invalid("not JSON"))
}

/// The next event of a stream.
pub(super) fn next_event(reader: &mut impl BufRead) -> io::Result<Value> {
    loop {
        let mut line = String::new();
        if reader.by_ref().take(MAX_REQUEST).read_line(&mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        if let Some(data) = line.strip_prefix("data: ") {
            return serde_json::from_str(data).map_err(|_| invalid("not JSON"));
        }
    }
}
