//! Installing the model that reads handwriting: what Saga offers, where it comes from, and what of it is on the disk.
//!
//! The model is not part of Saga: the user asks for it, sees its size and its licence, and can remove it. This module knows the files and their places; the requests are the caller's (`saga_net::large_file`), since this crate has no network.

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;

use crate::Model;

/// The folder of the model, in the folder of Saga's data.
pub const FOLDER: &str = "transcribe";
/// The folder of llama.cpp's program, in the model's.
const PROGRAM_FOLDER: &str = "llama";
/// What a file or a folder has at the end of its name until it is whole.
const PART: &str = ".part";
/// The room left on the disk beside the downloads: llama.cpp takes 60 MB unpacked.
const MARGIN: u64 = 500_000_000;

/// A file on the Internet, known by its size and its SHA-256: another file at the same address is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFile {
    pub url: String,
    /// Its name on the disk.
    pub name: String,
    pub size: u64,
    /// In hexadecimal, lower case.
    pub sha256: String,
}

impl RemoteFile {
    fn new(url: &str, size: u64, sha256: &str) -> Self {
        RemoteFile {
            url: url.to_owned(),
            name: url.rsplit('/').next().unwrap_or(url).to_owned(),
            size,
            sha256: sha256.to_owned(),
        }
    }
}

/// A model Saga offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub name: String,
    pub author: String,
    /// The page of the model, by its authors.
    pub page: String,
    pub licence: String,
    pub licence_page: String,
    /// The archive of llama.cpp's program for this computer, `None` when it has none.
    pub program: Option<RemoteFile>,
    /// The projector and the weights, the small one first.
    pub files: Vec<RemoteFile>,
}

/// What of a model is on the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Absent,
    /// An installation was stopped, with so many bytes held.
    Partial(u64),
    Installed,
}

/// Why a model is not installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallError {
    /// llama.cpp has no program for this system and processor.
    NoProgram,
    /// The disk has `free` bytes, and `needed` are.
    NoRoom { needed: u64, free: u64 },
    /// The user stopped it; what came is kept.
    Cancelled,
    /// A download failed or was cut; what came is kept.
    Network(String),
    /// A download gave another file, which was not kept.
    Corrupt,
    /// The disk refused.
    Disk(String),
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoProgram => f.write_str("no program for this computer"),
            Self::NoRoom { needed, free } => write!(f, "{needed} bytes needed, {free} free"),
            Self::Cancelled => f.write_str("cancelled"),
            Self::Network(error) | Self::Disk(error) => f.write_str(error),
            Self::Corrupt => f.write_str("not the file expected"),
        }
    }
}

impl std::error::Error for InstallError {}

/// Downloads a file into a path, from what the path holds already: `saga_net::large_file::download`, or a test's. It tells the bytes held as they come, and stops when the flag is set.
pub type Fetch<'a> =
    dyn Fn(&RemoteFile, &Path, &dyn Fn(u64), &AtomicBool) -> Result<(), InstallError> + 'a;

/// llama.cpp's program for this computer, at the version the reading was tried with. Only the one for macOS was tried.
fn program() -> Option<RemoteFile> {
    let (name, size, sha256) = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => (
            "macos-arm64.tar.gz",
            17_904_885,
            "05243ecfffeabc37a9f8c575a5e32cf8f41ed97b32063781501981fb2eac3c52",
        ),
        ("linux", "x86_64") => (
            "ubuntu-x64.tar.gz",
            24_810_168,
            "45dd694302f026b8ef0002860d18443017ad41565ec56b6532d13ce314eec745",
        ),
        ("linux", "aarch64") => (
            "ubuntu-arm64.tar.gz",
            20_239_033,
            "41200fc98b8580b0de797cada4ae8329dde73c3ecc38cb1e7374052965fcae9a",
        ),
        ("windows", "x86_64") => (
            "win-cpu-x64.zip",
            27_763_282,
            "04cafc9d3b4950b7f1e35643e9db30cdc6d2abea959a29a7a0c5348f91fc17b1",
        ),
        ("windows", "aarch64") => (
            "win-cpu-arm64.zip",
            15_584_291,
            "fba99457b1a99807d520ee96bb1a621948ca4b8ffa1c95cade8c88fc7e739cfb",
        ),
        _ => return None,
    };
    Some(RemoteFile::new(
        &format!(
            "https://github.com/ggml-org/llama.cpp/releases/download/b13662/llama-b13662-bin-{name}"
        ),
        size,
        sha256,
    ))
}

impl Offer {
    /// CHURRO, converted for llama.cpp by a third party. Its licence is to be settled before a release offers it (`port/plans/transcribe.md`).
    pub fn churro() -> Self {
        // A fixed revision: the sums are those of its files.
        let at = "https://huggingface.co/mradermacher/churro-3B-GGUF/resolve/b61eefa412972bb680512255a717bf02564cd0c1";
        Offer {
            name: "CHURRO 3B".to_owned(),
            author: "Stanford University".to_owned(),
            page: "https://huggingface.co/stanford-oval/churro-3B".to_owned(),
            licence: "Qwen Research License".to_owned(),
            licence_page: "https://huggingface.co/Qwen/Qwen2.5-VL-3B-Instruct/blob/main/LICENSE"
                .to_owned(),
            program: program(),
            files: vec![
                RemoteFile::new(
                    &format!("{at}/churro-3B.mmproj-Q8_0.gguf"),
                    847_768_960,
                    "02c7f9d645e070736269a4a177cd4f919b8e700be706ca9d3aee83665974c823",
                ),
                RemoteFile::new(
                    &format!("{at}/churro-3B.Q8_0.gguf"),
                    3_285_475_392,
                    "4cc4890947115ec5b63c422afceb3587dcde3185377520816f73666e4ffa57d4",
                ),
            ],
        }
    }

    /// The bytes to download, in all.
    pub fn size(&self) -> u64 {
        self.program.iter().chain(&self.files).map(|f| f.size).sum()
    }

    /// The bytes of the downloads that `dir` holds.
    fn held(&self, dir: &Path) -> u64 {
        let length = |path: PathBuf| std::fs::metadata(path).map_or(0, |m| m.len());
        let file = |file: &RemoteFile| {
            length(dir.join(&file.name))
                .max(length(part(dir, &file.name)))
                .min(file.size)
        };
        let program = self.program.as_ref().map_or(0, |archive| {
            if dir.join(PROGRAM_FOLDER).is_dir() {
                archive.size
            } else {
                file(archive)
            }
        });
        program + self.files.iter().map(file).sum::<u64>()
    }

    /// What `dir` holds of the model. A model the user put there by hand is installed too.
    pub fn state(&self, dir: &Path) -> State {
        if Model::in_dir(dir).is_ok() {
            return State::Installed;
        }
        match self.held(dir) {
            0 => State::Absent,
            held => State::Partial(held),
        }
    }

    /// Install the model in `dir`, from what an earlier installation left. `progress` is told the bytes held of [`Self::size`]. Blocking, for minutes: run it on a background thread, and set `cancel` to stop it.
    pub fn install(
        &self,
        dir: &Path,
        fetch: &Fetch<'_>,
        progress: &dyn Fn(u64),
        cancel: &AtomicBool,
    ) -> Result<(), InstallError> {
        let archive = self.program.as_ref().ok_or(InstallError::NoProgram)?;
        std::fs::create_dir_all(dir).map_err(|e| disk(dir, &e))?;
        let needed = self.size() - self.held(dir) + MARGIN;
        if let Some(free) = free_space(dir)
            && free < needed
        {
            return Err(InstallError::NoRoom { needed, free });
        }
        let mut before = 0;
        // The program first: a system it does not run on is known before the gigabytes come.
        let folder = dir.join(PROGRAM_FOLDER);
        if !folder.is_dir() {
            let packed = part(dir, &archive.name);
            fetch(archive, &packed, &|held| progress(held), cancel)?;
            unpack(&packed, dir)?;
            let _ = std::fs::remove_file(&packed);
        }
        before += archive.size;
        progress(before);
        for file in &self.files {
            let whole = dir.join(&file.name);
            if !whole.is_file() {
                let coming = part(dir, &file.name);
                fetch(file, &coming, &|held| progress(before + held), cancel)?;
                std::fs::rename(&coming, &whole).map_err(|e| disk(&whole, &e))?;
            }
            before += file.size;
            progress(before);
        }
        Model::in_dir(dir)
            .map(|_| ())
            .map_err(|error| InstallError::Disk(error.to_string()))
    }

    /// Remove what [`Self::install`] put in `dir`, whole or not, and nothing else.
    pub fn remove(&self, dir: &Path) -> Result<(), InstallError> {
        let gone = |path: PathBuf, result: std::io::Result<()>| match result {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(disk(&path, &error)),
            _ => Ok(()),
        };
        for file in self.files.iter().chain(&self.program) {
            for path in [dir.join(&file.name), part(dir, &file.name)] {
                gone(path.clone(), std::fs::remove_file(&path))?;
            }
        }
        for path in [dir.join(PROGRAM_FOLDER), part(dir, PROGRAM_FOLDER)] {
            gone(path.clone(), std::fs::remove_dir_all(&path))?;
        }
        // It stays when it holds something of the user's.
        let _ = std::fs::remove_dir(dir);
        Ok(())
    }
}

fn part(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}{PART}"))
}

fn disk(path: &Path, error: &std::io::Error) -> InstallError {
    InstallError::Disk(format!("{}: {error}", path.display()))
}

/// Unpack llama.cpp's archive into its folder of `dir`, which appears only when it is whole. The system's `tar` does it: Windows 10 has one too, which also reads the ZIP files llama.cpp gives there.
fn unpack(archive: &Path, dir: &Path) -> Result<(), InstallError> {
    let coming = part(dir, PROGRAM_FOLDER);
    let _ = std::fs::remove_dir_all(&coming);
    std::fs::create_dir_all(&coming).map_err(|e| disk(&coming, &e))?;
    // By its path on Windows, where the `tar` of Git, which does not read ZIP, may come first.
    let tar = match std::env::var_os("SystemRoot") {
        Some(root) if cfg!(windows) => Path::new(&root).join("System32").join("tar.exe"),
        _ => PathBuf::from("tar"),
    };
    let output = Command::new(&tar)
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(&coming)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| disk(&tar, &e))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(InstallError::Disk(format!("tar: {}", said.trim())));
    }
    let folder = dir.join(PROGRAM_FOLDER);
    std::fs::rename(&coming, &folder).map_err(|e| disk(&folder, &e))
}

/// The bytes free for the user on the disk of `dir`; `None` when the system does not say.
#[cfg(unix)]
pub fn free_space(dir: &Path) -> Option<u64> {
    // The folder may not be there yet: its disk is that of the first of its parents that is.
    let stat = dir.ancestors().find_map(|d| rustix::fs::statvfs(d).ok())?;
    Some(stat.f_bavail * stat.f_frsize)
}

/// Not asked on Windows: a full disk is then known when it refuses.
#[cfg(not(unix))]
pub fn free_space(_dir: &Path) -> Option<u64> {
    None
}
