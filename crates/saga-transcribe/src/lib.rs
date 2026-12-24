//! Reading the handwriting of a record's image with a model that runs on the user's computer: a Saga addition, Gramps has no such feature (`port/plans/transcribe.md`, `port/notes.md`, M9).
//!
//! The model runs in a program of its own, `llama-mtmd-cli` of llama.cpp, which Saga starts for one image and which ends with it: its memory is given back, and its crash is not Saga's. [`Model::in_dir`] finds the program and the model's two files, [`Model::read`] reads an image. Nothing leaves the computer. The text is a draft: names, dates and ages are what the model misreads most, so the user corrects it before it is kept.

#![forbid(unsafe_code)]

pub mod compare;
pub mod install;

use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

/// The program of llama.cpp that reads an image.
const PROGRAM: &str = if cfg!(windows) {
    "llama-mtmd-cli.exe"
} else {
    "llama-mtmd-cli"
};

/// How many levels of folders [`Model::in_dir`] looks into: llama.cpp's archive has a folder of its own.
const DEPTH: usize = 3;

/// The most tokens an image may take: a page at the size the archives publish it. More is slower and needs more memory; less loses the small letters.
const IMAGE_TOKENS: &str = "4096";
/// The most tokens the text may take: about five pages of a register. A model that repeats itself stops there.
const TEXT_TOKENS: &str = "3000";
/// The tokens of the image, the instructions and the text together.
const CONTEXT_TOKENS: &str = "9000";

/// The instructions CHURRO was trained with (`DEFAULT_OCR_SYSTEM_PROMPT` and `DEFAULT_OCR_USER_PROMPT` of its `churro_ocr/prompts/ocr.py`, Apache-2.0).
const SYSTEM_PROMPT: &str = "You are an expert in diplomatic transcription of historical documents from various languages. Your task is to extract the full text from a given page. Only output the transcribed text between <output> and </output> tags.";
const USER_PROMPT: &str = include_str!("prompt.txt");

/// Why an image could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranscribeError {
    /// The folder has no `llama-mtmd-cli`.
    NoProgram(PathBuf),
    /// The folder has not exactly one model with its projector (`….gguf` and `…mmproj….gguf`).
    NoModel(PathBuf),
    /// The image is not a file.
    NoImage(PathBuf),
    /// The program could not start, or failed: what it said last.
    Failed(String),
    /// The model answered without any text.
    NoText,
    /// The user stopped the reading.
    Cancelled,
}

impl fmt::Display for TranscribeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoProgram(dir) => write!(f, "no {PROGRAM} in {}", dir.display()),
            Self::NoModel(dir) => write!(f, "not one model in {}", dir.display()),
            Self::NoImage(path) => write!(f, "no image {}", path.display()),
            Self::Failed(message) => f.write_str(message),
            Self::NoText => f.write_str("no text"),
            Self::Cancelled => f.write_str("cancelled"),
        }
    }
}

impl std::error::Error for TranscribeError {}

/// What was read on an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcription {
    pub text: String,
    /// Whether the model came to the end of the image; when not, the text is cut.
    pub complete: bool,
}

/// A model on the disk, with the program that runs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    program: PathBuf,
    /// The model's weights.
    weights: PathBuf,
    /// Its projector, which turns an image into what the model reads.
    projector: PathBuf,
}

impl Model {
    /// The model kept in `dir` or its folders.
    pub fn in_dir(dir: &Path) -> Result<Self, TranscribeError> {
        let mut files = Vec::new();
        list(dir, DEPTH, &mut files);
        files.sort();
        let name = |path: &PathBuf| {
            path.file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        };
        let program = files
            .iter()
            .find(|p| name(p) == PROGRAM)
            .ok_or_else(|| TranscribeError::NoProgram(dir.to_owned()))?;
        let (projectors, weights): (Vec<_>, Vec<_>) = files
            .iter()
            .filter(|p| name(p).ends_with(".gguf"))
            .partition(|p| name(p).contains("mmproj"));
        let ([projector], [weights]) = (projectors.as_slice(), weights.as_slice()) else {
            return Err(TranscribeError::NoModel(dir.to_owned()));
        };
        Ok(Model {
            program: program.clone(),
            weights: (*weights).clone(),
            projector: (*projector).clone(),
        })
    }

    /// Read `image`, a JPEG or PNG file of one record or one page: on a double page, the model may leave a side out. `context` says what is known of it, such as the commune, the department, the year, the type of the record and the people, which corrects the names; but the model may copy a name that only looks like the one written. Empty when nothing is known. Blocking, for a minute or more: run it on a background thread, and set `cancel` to stop it.
    pub fn read(
        &self,
        image: &Path,
        context: &str,
        cancel: &AtomicBool,
    ) -> Result<Transcription, TranscribeError> {
        if !image.is_file() {
            return Err(TranscribeError::NoImage(image.to_owned()));
        }
        let image = ImageFile::new(image)?;
        let context = context.trim();
        let prompt = if context.is_empty() {
            USER_PROMPT.trim_end().to_owned()
        } else {
            format!("{}\n\nContext: {context}", USER_PROMPT.trim_end())
        };
        let child = background(&self.program)
            .arg("--model")
            .arg(&self.weights)
            .arg("--mmproj")
            .arg(&self.projector)
            .arg("--image")
            .arg(image.path())
            .args(["--image-max-tokens", IMAGE_TOKENS])
            .args(["--ctx-size", CONTEXT_TOKENS])
            .args(["--predict", TEXT_TOKENS])
            .args(["--temp", "0"])
            .args(["--system-prompt", SYSTEM_PROMPT])
            .args(["--prompt", &prompt])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                TranscribeError::Failed(format!("{}: {error}", self.program.display()))
            })?;
        let answer = wait(child, cancel)?;
        let transcription = parse(&answer);
        if transcription.text.is_empty() {
            return Err(TranscribeError::NoText);
        }
        Ok(transcription)
    }
}

/// A program run without a window: on Windows, a program of the console opens one otherwise.
pub(crate) fn background(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// The files of `dir` and, `depth` levels down, of its folders. A folder that cannot be read has none.
fn list(dir: &Path, depth: usize, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_file() {
            files.push(path);
        } else if depth > 0 && path.is_dir() {
            list(&path, depth - 1, files);
        }
    }
}

/// The image as the program can be given it: `--image` takes several files separated by commas, so a file whose path has one is copied under another name for the time of the reading.
struct ImageFile {
    path: PathBuf,
    copied: bool,
}

impl ImageFile {
    fn new(image: &Path) -> Result<Self, TranscribeError> {
        static COPIES: AtomicU64 = AtomicU64::new(0);
        if !image.to_string_lossy().contains(',') {
            return Ok(ImageFile {
                path: image.to_owned(),
                copied: false,
            });
        }
        let copy = ImageFile {
            path: std::env::temp_dir().join(format!(
                "saga-transcribe-{}-{}",
                std::process::id(),
                COPIES.fetch_add(1, Ordering::Relaxed)
            )),
            copied: true,
        };
        std::fs::copy(image, &copy.path)
            .map_err(|error| TranscribeError::Failed(format!("{}: {error}", image.display())))?;
        Ok(copy)
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ImageFile {
    fn drop(&mut self) {
        if self.copied {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// What the program wrote, once it has ended well.
fn wait(mut child: Child, cancel: &AtomicBool) -> Result<String, TranscribeError> {
    // Both are read while it runs: a full pipe would stop it.
    let out = child.stdout.take().map(read_all);
    let err = child.stderr.take().map(read_all);
    let status = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(TranscribeError::Cancelled);
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(TranscribeError::Failed(error.to_string()));
            }
        }
    };
    let text = |reader: Option<thread::JoinHandle<String>>| {
        reader.and_then(|r| r.join().ok()).unwrap_or_default()
    };
    let (out, err) = (text(out), text(err));
    if status.success() {
        return Ok(out);
    }
    let last = err.lines().rev().find(|line| !line.trim().is_empty());
    Err(TranscribeError::Failed(match last {
        Some(line) => format!("{PROGRAM}: {} ({status})", line.trim()),
        None => format!("{PROGRAM}: {status}"),
    }))
}

fn read_all(mut from: impl Read + Send + 'static) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = from.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// The text of the model's answer: what is between `<output>` and `</output>`, which CHURRO sometimes writes once for each block of the page; the whole answer when it has no such tag.
fn parse(answer: &str) -> Transcription {
    let complete = answer.matches("<output>").count() <= answer.matches("</output>").count();
    let blocks: Vec<&str> = answer
        .split("<output>")
        .flat_map(|part| part.split("</output>"))
        .map(str::trim)
        .filter(|block| !block.is_empty())
        .collect();
    Transcription {
        text: blocks.join("\n\n"),
        complete,
    }
}
