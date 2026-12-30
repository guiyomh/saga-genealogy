//! The images of media whose path is a URL (`saga_app::media::remote_media`), fetched from a local server.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;

use saga_app::media::remote_media;

/// Serve `body` once, then stop; returns the URL.
fn serve_once(body: Vec<u8>, name: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 4096];
        let _ = stream.read(&mut buf);
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes()).unwrap();
        stream.write_all(&body).unwrap();
    });
    format!("http://127.0.0.1:{port}/{name}")
}

fn png() -> Vec<u8> {
    let img = image::RgbImage::from_pixel(4, 3, image::Rgb([200, 30, 30]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("saga-remote-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn which_media_are_fetched() {
    assert!(remote_media::wants_image("https://x/y.jpg", "image/jpeg"));
    assert!(remote_media::wants_image("http://x/y?t=1", "unknown"));
    assert!(remote_media::wants_image(
        "http://x/y",
        saga_xml::mime::REMOTE_MIME
    ));
    assert!(!remote_media::wants_image(
        "http://x/y.pdf",
        "application/pdf"
    ));
    assert!(!remote_media::wants_image("photos/y.jpg", "image/jpeg"));
}

#[test]
fn image_is_downloaded_once() {
    let dir = scratch("once");
    // A query string and no extension, as Geneanet's URLs.
    let url = serve_once(png(), "medium.jpg?t=1754751125");
    assert_eq!(remote_media::cached(&dir, &url), None);
    let path = remote_media::fetch(&dir, &url).unwrap();
    assert_eq!(path.extension().unwrap(), "png");
    assert!(path.starts_with(remote_media::remote_dir(&dir)));
    assert_eq!(remote_media::cached(&dir, &url).as_ref(), Some(&path));
    // The server is gone: the copy is used.
    assert_eq!(remote_media::fetch(&dir, &url).unwrap(), path);
    let thumbs = saga_app::media::thumbnails::Thumbnails::new(dir.join("thumbs"));
    let thumb = thumbs.get_thumbnail_path(
        &path.to_string_lossy(),
        Some("image/"),
        None,
        saga_app::media::thumbnails::SIZE_NORMAL,
    );
    assert!(thumb.file().is_some_and(|p| p.is_file()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn not_an_image_is_not_kept_nor_retried() {
    let dir = scratch("html");
    let url = serve_once(b"<html>moved</html>".to_vec(), "page");
    assert!(remote_media::fetch(&dir, &url).is_err());
    assert!(remote_media::failed(&url));
    assert_eq!(remote_media::cached(&dir, &url), None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Geneanet's terms forbid automatic access: a preview does not ask it, and its image still waits for "Download the web images".
#[test]
fn a_preview_does_not_ask_geneanet() {
    let dir = scratch("geneanet");
    let url = "https://gw.geneanet.org/public/img/media/deposits/aa/bb/1/medium.jpg?t=1";
    assert!(remote_media::fetch(&dir, url).is_err());
    assert!(!remote_media::failed(url));
    // A copy downloaded on a click is shown.
    let copy = remote_media::store(&dir, url, &png()).unwrap();
    assert_eq!(remote_media::fetch(&dir, url).unwrap(), copy);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Over HTTPS with the system's TLS; needs the network, so run by hand: `cargo test -p saga-app --test remote_media_test -- --ignored`.
#[test]
#[ignore]
fn https_download() {
    let dir = scratch("https");
    let url =
        "https://upload.wikimedia.org/wikipedia/commons/4/47/PNG_transparency_demonstration_1.png";
    let path = remote_media::fetch(&dir, url);
    let path = path.unwrap_or_else(|e| panic!("{e}"));
    assert!(path.is_file());
    let _ = std::fs::remove_dir_all(&dir);
}
