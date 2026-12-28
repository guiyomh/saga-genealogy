//! What the downloads send and what they make of the answers, against a server of the test's own on the loopback address.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::JoinHandle;

use saga_calc::tool::recordimage::{
    ImageAddress, ImageError, ImageRequest, ManifestRequest, RecordImage,
};
use saga_net::releases::{self, ReleasesError};
use saga_net::{recordimage, remote_media};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Answer one request per body, in order, `$ROOT` in a body being the server's address; gives that address, and the heads of the requests once all are answered.
fn serve(status: &'static str, bodies: Vec<Vec<u8>>) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let root = format!("http://{}", listener.local_addr().unwrap());
    let address = root.clone();
    let server = std::thread::spawn(move || {
        let mut heads = Vec::new();
        for body in bodies {
            let body = match String::from_utf8(body) {
                Ok(text) => text.replace("$ROOT", &address).into_bytes(),
                Err(bytes) => bytes.into_bytes(),
            };
            let (mut stream, _) = listener.accept().unwrap();
            let mut head = Vec::new();
            let mut buf = [0u8; 4096];
            while !head.ends_with(b"\r\n\r\n") {
                let n = stream.read(&mut buf).unwrap();
                assert!(n > 0, "the request stops before its end");
                head.extend_from_slice(&buf[..n]);
            }
            heads.push(String::from_utf8(head).unwrap().to_lowercase());
            let answer = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(answer.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
        }
        heads
    });
    (root, server)
}

/// The request line and headers, less the host.
fn lines(head: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = head
        .trim_end()
        .lines()
        .filter(|l| !l.starts_with("host: "))
        .collect();
    lines[1..].sort_unstable();
    lines
}

fn request(root: &str) -> ImageRequest {
    ImageRequest::Manifest(ManifestRequest {
        manifest: format!("{root}/ark:/1/a/manifest"),
        canvas: None,
        view: Some(1),
    })
}

const MANIFEST: &str = r#"{"sequences": [{"canvases": [{"@id": "$ROOT/canvas/1", "images": [{"resource": {"@id": "$ROOT/images/register_1.jpg"}}]}]}]}"#;

/// Two requests, the manifest then the image, which name Saga and nothing of the user.
#[test]
fn a_record_image_takes_two_requests() {
    let jpeg = b"\xFF\xD8\xFFsynthetic".to_vec();
    let (root, server) = serve("200 OK", vec![MANIFEST.into(), jpeg.clone()]);
    assert_eq!(
        recordimage::fetch(&request(&root)),
        Ok(RecordImage {
            bytes: jpeg,
            file_name: "register_1.jpg".to_owned(),
        })
    );
    let agent = format!("user-agent: saga/{VERSION} (genealogy software)");
    let heads = server.join().unwrap();
    assert_eq!(heads.len(), 2);
    for (head, path) in heads
        .iter()
        .zip(["/ark:/1/a/manifest", "/images/register_1.jpg"])
    {
        assert_eq!(
            lines(head),
            [
                &format!("get {path} http/1.1"),
                "accept-encoding: gzip",
                "accept: */*",
                &agent,
            ]
        );
    }
}

/// One request when the link gives the image's address, without cookie or referrer; an answer that is not an image is not kept.
#[test]
fn a_direct_record_image_takes_one_request() {
    let jpeg = b"\xFF\xD8\xFFsynthetic".to_vec();
    let direct = |root: &str| {
        ImageRequest::Direct(ImageAddress {
            url: format!("{root}/images/a.jpg"),
            file_name: "a.jpg".to_owned(),
        })
    };
    let (root, server) = serve("200 OK", vec![jpeg.clone()]);
    assert_eq!(
        recordimage::fetch(&direct(&root)),
        Ok(RecordImage {
            bytes: jpeg,
            file_name: "a.jpg".to_owned(),
        })
    );
    assert_eq!(
        lines(&server.join().unwrap()[0]),
        [
            "get /images/a.jpg http/1.1",
            "accept-encoding: gzip",
            "accept: */*",
            &format!("user-agent: saga/{VERSION} (genealogy software)"),
        ]
    );
    let (root, server) = serve("200 OK", vec![b"<html></html>".to_vec()]);
    assert_eq!(recordimage::fetch(&direct(&root)), Err(ImageError::NoImage));
    server.join().unwrap();
}

#[test]
fn a_record_image_that_cannot_be_had_says_why() {
    for (bodies, error) in [
        (vec![b"<html></html>".to_vec()], ImageError::NotIiif),
        (vec![b"{}".to_vec()], ImageError::NotIiif),
        (
            vec![MANIFEST.into(), b"<html></html>".to_vec()],
            ImageError::NoImage,
        ),
    ] {
        let (root, server) = serve("200 OK", bodies);
        assert_eq!(recordimage::fetch(&request(&root)), Err(error));
        server.join().unwrap();
    }
    let (root, server) = serve("404 Not Found", vec![Vec::new()]);
    assert_eq!(
        recordimage::fetch(&request(&root)),
        Err(ImageError::Network("http status: 404".to_owned()))
    );
    server.join().unwrap();
    // A refusal, and a request to slow down, with or without the time.
    for (status, error) in [
        ("403 Forbidden", ImageError::Refused(403)),
        ("429 Too Many Requests", ImageError::SlowDown(None)),
        (
            "503 Service Unavailable\r\nRetry-After: 40",
            ImageError::SlowDown(Some(40)),
        ),
    ] {
        let (root, server) = serve(status, vec![b"no".to_vec()]);
        assert_eq!(recordimage::fetch(&request(&root)), Err(error));
        server.join().unwrap();
    }
}

/// The request for a media's image says no more than Saga's name and version.
#[test]
fn a_media_image_is_asked_with_the_name_of_saga_only() {
    let (root, server) = serve("200 OK", vec![b"bytes".to_vec()]);
    assert_eq!(
        remote_media::download(&format!("{root}/medium.jpg?t=1")),
        Ok(b"bytes".to_vec())
    );
    let heads = server.join().unwrap();
    assert_eq!(
        lines(&heads[0]),
        [
            "get /medium.jpg?t=1 http/1.1",
            "accept-encoding: gzip",
            "accept: */*",
            &format!("user-agent: saga/{VERSION}"),
        ]
    );
}

/// One request for the versions of Saga, which names Saga and nothing of the user.
#[test]
fn the_versions_of_saga_take_one_request() {
    let list = r#"[{"tag_name": "v0.2.0"}, {"tag_name": "v0.3.0", "prerelease": true}]"#;
    let (root, server) = serve("200 OK", vec![list.into()]);
    let found = releases::fetch_from(&format!("{root}/releases")).unwrap();
    let versions: Vec<String> = found.iter().map(|r| r.version.to_string()).collect();
    assert_eq!(versions, ["0.3.0", "0.2.0"]);
    assert_eq!(
        lines(&server.join().unwrap()[0]),
        [
            "get /releases http/1.1",
            "accept-encoding: gzip",
            "accept: */*",
            &format!("user-agent: saga/{VERSION}"),
        ]
    );
}

#[test]
fn versions_that_cannot_be_had_say_why() {
    let (root, server) = serve("403 Forbidden", vec![b"{}".to_vec()]);
    assert!(matches!(
        releases::fetch_from(&root),
        Err(ReleasesError::Http(_))
    ));
    server.join().unwrap();
    let (root, server) = serve("200 OK", vec![b"<html>".to_vec()]);
    assert!(matches!(
        releases::fetch_from(&root),
        Err(ReleasesError::Unreadable(_))
    ));
    server.join().unwrap();
}
