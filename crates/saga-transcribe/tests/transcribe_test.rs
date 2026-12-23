//! Reading an image with a local model (`saga_transcribe`, a Saga addition), with a script in place of llama.cpp's program (`tests/data/model/llama-mtmd-cli`): no test needs the model.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use saga_transcribe::{Model, TranscribeError, Transcription};

fn model_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/model")
}

/// A folder for one test, removed when dropped.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("saga-transcribe-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("directory");
        Dir(dir)
    }

    fn file(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(&path, "the image").expect("file");
        path
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What the script answers for an image of that name.
fn read(name: &str, context: &str) -> Result<Transcription, TranscribeError> {
    let dir = Dir::new(name);
    let image = dir.file(name);
    Model::in_dir(&model_dir())
        .expect("model")
        .read(&image, context, &AtomicBool::new(false))
}

fn whole(text: &str) -> Result<Transcription, TranscribeError> {
    Ok(Transcription {
        text: text.to_owned(),
        complete: true,
    })
}

#[test]
fn the_text_is_what_the_model_answers_between_its_tags() {
    assert_eq!(read("record.jpg", ""), whole("the image"));
    assert_eq!(
        read("blocks.jpg", ""),
        whole("N° 18\n\nL’an mil\nhuit cent")
    );
}

#[test]
fn a_text_cut_short_says_so() {
    assert_eq!(
        read("cut.jpg", ""),
        Ok(Transcription {
            text: "L’an mil".to_owned(),
            complete: false,
        })
    );
}

#[test]
fn an_answer_without_text_is_an_error() {
    assert_eq!(read("empty.jpg", ""), Err(TranscribeError::NoText));
}

#[test]
fn the_context_ends_the_instructions() {
    assert_eq!(
        read("context.jpg", " Villeneuve, Yonne, 1850 "),
        whole("Context: Villeneuve, Yonne, 1850")
    );
    let without = read("context.jpg", "  ").expect("text").text;
    assert!(!without.contains("Context"), "{without}");
}

/// llama.cpp would take `a,b.jpg` for two images.
#[test]
fn an_image_whose_name_has_a_comma_is_read() {
    assert_eq!(read("Villeneuve, 1850.jpg", ""), whole("the image"));
}

#[test]
fn a_failure_says_what_the_program_said_last() {
    let Err(TranscribeError::Failed(message)) = read("fails.jpg", "") else {
        panic!("the script fails");
    };
    assert!(message.contains("failed to decode buffer"), "{message}");
}

#[test]
fn a_reading_can_be_cancelled() {
    let dir = Dir::new("cancel");
    let image = dir.file("slow.jpg");
    let model = Model::in_dir(&model_dir()).expect("model");
    let cancel = AtomicBool::new(false);
    let start = Instant::now();
    let result = std::thread::scope(|scope| {
        let reading = scope.spawn(|| model.read(&image, "", &cancel));
        std::thread::sleep(Duration::from_millis(200));
        cancel.store(true, Ordering::Relaxed);
        reading.join().expect("thread")
    });
    assert_eq!(result, Err(TranscribeError::Cancelled));
    assert!(start.elapsed() < Duration::from_secs(20));
}

#[test]
fn an_image_that_is_not_there_is_not_read() {
    let image = model_dir().join("missing.jpg");
    let model = Model::in_dir(&model_dir()).expect("model");
    assert_eq!(
        model.read(&image, "", &AtomicBool::new(false)),
        Err(TranscribeError::NoImage(image))
    );
}

#[test]
fn the_model_is_found_in_the_folders_of_its_folder() {
    let dir = Dir::new("found");
    let root = dir.0.clone();
    assert_eq!(
        Model::in_dir(&root),
        Err(TranscribeError::NoProgram(root.clone()))
    );
    dir.file("llama/llama-b1/llama-mtmd-cli");
    assert_eq!(
        Model::in_dir(&root),
        Err(TranscribeError::NoModel(root.clone()))
    );
    dir.file("model/reader.Q8_0.gguf");
    assert_eq!(
        Model::in_dir(&root),
        Err(TranscribeError::NoModel(root.clone()))
    );
    dir.file("model/reader.mmproj-Q8_0.gguf");
    assert!(Model::in_dir(&root).is_ok());
    // Which of two models to use is not Saga's to guess.
    dir.file("model/other.gguf");
    assert_eq!(Model::in_dir(&root), Err(TranscribeError::NoModel(root)));
}
