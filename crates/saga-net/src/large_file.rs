//! The download of a large file, such as the model that reads handwriting (`port/plans/transcribe.md`): a Saga addition.
//!
//! It is written to the disk as it comes, goes on from what an earlier download left, and is checked by its SHA-256.

use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::http;

/// The longest silence of the server, in seconds. There is no limit to the whole download, which takes as long as the line needs.
const SILENCE: u64 = 30;

/// Why a file is not there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    /// The user stopped it; what came is kept.
    Cancelled,
    /// The request failed or was cut; what came is kept.
    Network(String),
    /// The file could not be written.
    Disk(String),
    /// What came is not the file expected, and was removed.
    Corrupt,
}

impl fmt::Display for DownloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("cancelled"),
            Self::Network(error) | Self::Disk(error) => f.write_str(error),
            Self::Corrupt => f.write_str("not the file expected"),
        }
    }
}

impl std::error::Error for DownloadError {}

/// Download the file at `url`, of `size` bytes and of that `sha256` (hexadecimal, lower case), into `to`. What `to` holds already is the beginning of the file, from an earlier download. `progress` is told the bytes held, as they come. Blocking: run it on a background thread, and set `cancel` to stop it, which takes effect at the next bytes received or after 30 seconds of silence.
pub fn download(
    url: &str,
    to: &Path,
    size: u64,
    sha256: &str,
    progress: &dyn Fn(u64),
    cancel: &AtomicBool,
) -> Result<(), DownloadError> {
    let disk = |error: std::io::Error| DownloadError::Disk(format!("{}: {error}", to.display()));
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(to)
        .map_err(disk)?;
    let mut held = file.seek(SeekFrom::End(0)).map_err(disk)?;
    if held > size {
        held = restart(&mut file).map_err(disk)?;
    }
    progress(held);
    if held < size {
        fetch(url, &mut file, held, size, progress, cancel, &disk)?;
        file.sync_all().map_err(disk)?;
    }
    file.seek(SeekFrom::Start(0)).map_err(disk)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(DownloadError::Cancelled);
        }
        match file.read(&mut buffer).map_err(disk)? {
            0 => break,
            n => hash.update(&buffer[..n]),
        }
    }
    let found: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if found != sha256 {
        drop(file);
        std::fs::remove_file(to).map_err(disk)?;
        return Err(DownloadError::Corrupt);
    }
    Ok(())
}

/// Forget what the file holds.
fn restart(file: &mut File) -> std::io::Result<u64> {
    file.set_len(0)?;
    file.seek(SeekFrom::Start(0))
}

/// Ask for the bytes from `held` on, and write them.
fn fetch(
    url: &str,
    file: &mut File,
    mut held: u64,
    size: u64,
    progress: &dyn Fn(u64),
    cancel: &AtomicBool,
    disk: &dyn Fn(std::io::Error) -> DownloadError,
) -> Result<(), DownloadError> {
    let network = |error: &dyn fmt::Display| DownloadError::Network(error.to_string());
    let agent = http::config(15, 0, concat!("Saga/", env!("CARGO_PKG_VERSION")))
        .timeout_global(None)
        .timeout_per_read(Some(Duration::from_secs(SILENCE)))
        .build()
        .new_agent();
    // Compressed, the bytes would not be those of the file, nor their count.
    let mut request = agent.get(url).header("Accept-Encoding", "identity");
    if held > 0 {
        request = request.header("Range", format!("bytes={held}-"));
    }
    let response = request.call().map_err(|e| network(&e))?;
    // A server that does not know ranges sends the whole file.
    if held > 0 && response.status().as_u16() != 206 {
        held = restart(file).map_err(disk)?;
        progress(held);
    }
    // One byte more than expected is enough to know that it is another file, which its sum will say.
    let mut body = response.into_body().into_reader().take(size - held + 1);
    let mut buffer = vec![0; 1 << 18];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(DownloadError::Cancelled);
        }
        let n = body.read(&mut buffer).map_err(|e| network(&e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n]).map_err(disk)?;
        held += n as u64;
        progress(held);
    }
    if held < size {
        return Err(DownloadError::Network(format!("{held} / {size}")));
    }
    Ok(())
}
