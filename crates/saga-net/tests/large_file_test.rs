//! The download of a large file (`saga_net::large_file`, a Saga addition), against a server of the test's own on the loopback address.

use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use saga_net::large_file::{DownloadError, download};

const FILE: &[u8] = b"the beginning and the end";
/// `printf 'the beginning and the end' | shasum -a 256`
const SHA256: &str = "7d0747249ae7522acf0dadf9d07462c6d8f86b7ebedd5dcf1c050b2cc454c5a0";

/// Answer one request with `head` and `body`, then hang up; gives the address, and the request's head in lower case.
fn serve(head: String, body: &'static [u8]) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/model", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let (mut asked, mut buf) = (Vec::new(), [0u8; 4096]);
        while !asked.ends_with(b"\r\n\r\n") {
            let n = stream.read(&mut buf).unwrap();
            assert!(n > 0, "the request stops before its end");
            asked.extend_from_slice(&buf[..n]);
        }
        stream.write_all(head.as_bytes()).unwrap();
        let _ = stream.write_all(body);
        String::from_utf8(asked).unwrap().to_lowercase()
    });
    (url, server)
}

fn answer(status: &str, length: usize) -> String {
    format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n")
}

/// A file for one test, removed when dropped.
struct Target(PathBuf);

impl Target {
    fn new(name: &str, holds: &[u8]) -> Self {
        let path = std::env::temp_dir().join(format!("saga-large-{}-{name}", std::process::id()));
        std::fs::write(&path, holds).unwrap();
        Target(path)
    }

    fn holds(&self) -> Vec<u8> {
        std::fs::read(&self.0).unwrap()
    }

    fn get(&self, url: &str) -> Result<(), DownloadError> {
        let size = FILE.len() as u64;
        download(url, &self.0, size, SHA256, &|_| (), &AtomicBool::new(false))
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn a_file_is_written_and_its_progress_told() {
    let target = Target::new("whole", b"");
    let (url, server) = serve(answer("200 OK", FILE.len()), FILE);
    let told = RefCell::new(Vec::new());
    let size = FILE.len() as u64;
    let result = download(
        &url,
        &target.0,
        size,
        SHA256,
        &|n| told.borrow_mut().push(n),
        &AtomicBool::new(false),
    );
    assert_eq!(result, Ok(()));
    assert_eq!(target.holds(), FILE);
    assert_eq!(told.borrow().first(), Some(&0));
    assert_eq!(told.borrow().last(), Some(&size));
    let head = server.join().unwrap();
    assert!(head.contains("accept-encoding: identity"), "{head}");
    assert!(!head.contains("range:"), "{head}");
    let agent = format!("user-agent: saga/{}\r\n", env!("CARGO_PKG_VERSION"));
    assert!(head.contains(&agent), "{head}");
}

#[test]
fn a_cut_download_keeps_what_came_and_goes_on_from_there() {
    let target = Target::new("cut", b"");
    let (url, server) = serve(answer("200 OK", FILE.len()), &FILE[..10]);
    assert!(matches!(target.get(&url), Err(DownloadError::Network(_))));
    server.join().unwrap();
    assert_eq!(target.holds(), &FILE[..10]);

    let rest = &FILE[10..];
    let (url, server) = serve(answer("206 Partial Content", rest.len()), rest);
    assert_eq!(target.get(&url), Ok(()));
    assert_eq!(target.holds(), FILE);
    assert!(server.join().unwrap().contains("range: bytes=10-\r\n"));
}

#[test]
fn a_server_without_ranges_starts_the_file_again() {
    let target = Target::new("no-range", &FILE[..10]);
    let (url, server) = serve(answer("200 OK", FILE.len()), FILE);
    assert_eq!(target.get(&url), Ok(()));
    assert_eq!(target.holds(), FILE);
    server.join().unwrap();
}

/// Neither a wrong beginning nor another file is kept, or the next download would go on from it.
#[test]
fn a_file_that_is_not_the_one_expected_is_removed() {
    let target = Target::new("corrupt", b"THE BEGINN");
    let rest = &FILE[10..];
    let (url, server) = serve(answer("206 Partial Content", rest.len()), rest);
    assert_eq!(target.get(&url), Err(DownloadError::Corrupt));
    assert!(!target.0.exists());
    server.join().unwrap();
}

/// No request: nothing answers at this address.
#[test]
fn a_file_that_is_whole_is_only_checked() {
    let target = Target::new("held", FILE);
    assert_eq!(target.get("http://127.0.0.1:1/"), Ok(()));
}

#[test]
fn a_cancelled_download_keeps_what_came() {
    let target = Target::new("cancel", b"");
    let (url, server) = serve(answer("200 OK", FILE.len()), &FILE[..10]);
    let cancel = AtomicBool::new(false);
    let result = download(
        &url,
        &target.0,
        FILE.len() as u64,
        SHA256,
        &|n| cancel.store(n > 0, Ordering::Relaxed),
        &cancel,
    );
    assert_eq!(result, Err(DownloadError::Cancelled));
    assert_eq!(target.holds(), &FILE[..10]);
    server.join().unwrap();
}

#[test]
fn a_refusal_of_the_server_keeps_what_was_held() {
    let target = Target::new("refused", &FILE[..10]);
    let (url, server) = serve(answer("503 Service Unavailable", 0), b"");
    assert!(matches!(target.get(&url), Err(DownloadError::Network(_))));
    assert_eq!(target.holds(), &FILE[..10]);
    server.join().unwrap();
}
