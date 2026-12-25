//! Just enough HTTP/1.1 for the trial: one request per connection, and server-sent events.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use serde_json::Value;

const MAX_HEAD: u64 = 16 * 1024;
const MAX_BODY: usize = 64 * 1024;

pub struct Request {
    pub method: String,
    pub path: String,
    pub body: Vec<u8>,
}

impl Request {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// The first line and the length of the body.
fn read_head(reader: &mut impl BufRead) -> io::Result<(String, Option<usize>)> {
    let mut head = reader.take(MAX_HEAD);
    let mut first = String::new();
    head.read_line(&mut first)?;
    let mut length = None;
    loop {
        let mut line = String::new();
        if head.read_line(&mut line)? == 0 {
            return Err(invalid("the head is cut"));
        }
        let line = line.trim_end();
        if line.is_empty() {
            return Ok((first.trim_end().to_owned(), length));
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = Some(value.trim().parse().map_err(|_| invalid("bad length"))?);
        }
    }
}

fn read_body(reader: &mut impl Read, length: usize) -> io::Result<Vec<u8>> {
    if length > MAX_BODY {
        return Err(invalid("too long"));
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(body)
}

pub fn read_request(stream: &TcpStream) -> io::Result<Request> {
    let mut reader = BufReader::new(stream);
    let (first, length) = read_head(&mut reader)?;
    let mut words = first.split(' ');
    let (Some(method), Some(path)) = (words.next(), words.next()) else {
        return Err(invalid("not a request"));
    };
    Ok(Request {
        method: method.to_owned(),
        path: path.to_owned(),
        body: read_body(&mut reader, length.unwrap_or(0))?,
    })
}

pub fn respond(mut stream: &TcpStream, status: u16, kind: &str, body: &[u8]) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status} -\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(&[head.as_bytes(), body].concat())
}

pub fn respond_json(stream: &TcpStream, status: u16, body: &Value) -> io::Result<()> {
    respond(
        stream,
        status,
        "application/json",
        body.to_string().as_bytes(),
    )
}

pub fn start_events(mut stream: &TcpStream) -> io::Result<()> {
    stream.write_all(b"HTTP/1.1 200 -\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n")
}

pub fn send_event(mut stream: &TcpStream, event: &Value) -> io::Result<()> {
    stream.write_all(format!("data: {event}\n\n").as_bytes())
}

/// Connect to the first address of `host` that answers.
fn connect(host: &str, timeout: Duration) -> io::Result<TcpStream> {
    let mut last = invalid("no address");
    for address in host.to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, timeout) {
            Ok(stream) => {
                stream.set_nodelay(true)?;
                stream.set_read_timeout(Some(timeout))?;
                stream.set_write_timeout(Some(timeout))?;
                return Ok(stream);
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

fn ask(mut stream: &TcpStream, host: &str, method: &str, path: &str, body: &str) -> io::Result<()> {
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all((head + body).as_bytes())
}

fn status_of(first: &str) -> io::Result<u16> {
    first
        .strip_prefix("HTTP/1.1 ")
        .and_then(|rest| rest.get(..3))
        .and_then(|status| status.parse().ok())
        .ok_or_else(|| invalid("not an HTTP answer"))
}

/// One request and its answer in JSON.
pub fn call(
    host: &str,
    method: &str,
    path: &str,
    body: &Value,
    timeout: Duration,
) -> io::Result<(u16, Value)> {
    let stream = connect(host, timeout)?;
    let body = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    ask(&stream, host, method, path, &body)?;
    let mut reader = BufReader::new(&stream);
    let (first, length) = read_head(&mut reader)?;
    let status = status_of(&first)?;
    let body = read_body(&mut reader, length.ok_or_else(|| invalid("no length"))?)?;
    let body = serde_json::from_slice(&body).map_err(|_| invalid("not JSON"))?;
    Ok((status, body))
}

/// The events of `path`, one after the other, until the connection is lost: an end, an error, or a silence longer than `timeout`.
pub struct Events {
    reader: BufReader<TcpStream>,
}

pub fn events(host: &str, path: &str, body: &Value, timeout: Duration) -> io::Result<Events> {
    let stream = connect(host, timeout)?;
    ask(&stream, host, "POST", path, &body.to_string())?;
    let mut reader = BufReader::new(stream);
    let (first, _) = read_head(&mut reader)?;
    if status_of(&first)? != 200 {
        return Err(invalid("the server refused"));
    }
    Ok(Events { reader })
}

impl Events {
    pub fn next(&mut self) -> io::Result<Value> {
        loop {
            let mut line = String::new();
            if self.reader.read_line(&mut line)? == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            if let Some(data) = line.strip_prefix("data: ") {
                return serde_json::from_str(data).map_err(|_| invalid("not JSON"));
            }
        }
    }
}
