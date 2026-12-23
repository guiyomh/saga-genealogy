//! Installing the model (`saga_transcribe::install`, a Saga addition), with files of a few bytes and no network: the downloads are copies.
#![cfg(unix)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

use saga_transcribe::Model;
use saga_transcribe::install::{InstallError, Offer, RemoteFile, State};

/// A folder with the files "on the Internet" and the one they are installed in, removed when dropped.
struct World {
    root: PathBuf,
    offer: Offer,
}

impl World {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("saga-install-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let program = root.join("net/llama-b1");
        std::fs::create_dir_all(&program).unwrap();
        std::fs::write(program.join("llama-mtmd-cli"), "the program").unwrap();
        let packed = Command::new("tar")
            .arg("-czf")
            .arg(root.join("net/llama.tar.gz"))
            .arg("-C")
            .arg(root.join("net"))
            .arg("llama-b1")
            .status()
            .unwrap();
        assert!(packed.success());
        std::fs::write(root.join("net/reader.mmproj.gguf"), "projector").unwrap();
        std::fs::write(root.join("net/reader.gguf"), "the weights").unwrap();
        let file = |name: &str| {
            let path = root.join("net").join(name);
            RemoteFile {
                url: path.display().to_string(),
                name: name.to_owned(),
                size: std::fs::metadata(&path).unwrap().len(),
                sha256: String::new(),
            }
        };
        let offer = Offer {
            program: Some(file("llama.tar.gz")),
            files: vec![file("reader.mmproj.gguf"), file("reader.gguf")],
            ..Offer::churro()
        };
        World { root, offer }
    }

    fn dir(&self) -> PathBuf {
        self.root.join("data/transcribe")
    }

    fn state(&self) -> State {
        self.offer.state(&self.dir())
    }

    /// Install, the download of `cut` stopping after three bytes; gives the names asked and the last progress told.
    fn install(&self, cut: Option<&str>) -> (Result<(), InstallError>, Vec<String>, u64) {
        let (asked, told) = (RefCell::new(Vec::new()), RefCell::new(0));
        let fetch = |file: &RemoteFile, to: &Path, progress: &dyn Fn(u64), _: &AtomicBool| {
            asked.borrow_mut().push(file.name.clone());
            let bytes = std::fs::read(&file.url).unwrap();
            if cut == Some(file.name.as_str()) {
                std::fs::write(to, &bytes[..3]).unwrap();
                return Err(InstallError::Cancelled);
            }
            std::fs::write(to, &bytes).unwrap();
            progress(file.size);
            Ok(())
        };
        let result = self.offer.install(
            &self.dir(),
            &fetch,
            &|n| *told.borrow_mut() = n,
            &AtomicBool::new(false),
        );
        (result, asked.into_inner(), told.into_inner())
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn a_model_is_installed_then_removed() {
    let world = World::new("whole");
    assert_eq!(world.state(), State::Absent);
    let (result, asked, told) = world.install(None);
    assert_eq!(result, Ok(()));
    assert_eq!(asked, ["llama.tar.gz", "reader.mmproj.gguf", "reader.gguf"]);
    assert_eq!(told, world.offer.size());
    assert_eq!(world.state(), State::Installed);
    assert!(Model::in_dir(&world.dir()).is_ok());
    assert_eq!(world.offer.remove(&world.dir()), Ok(()));
    assert_eq!(world.state(), State::Absent);
    assert!(!world.dir().exists());
    // Again: nothing to remove is not an error.
    assert_eq!(world.offer.remove(&world.dir()), Ok(()));
}

#[test]
fn a_stopped_installation_goes_on_with_what_is_missing() {
    let world = World::new("stopped");
    let (result, _, _) = world.install(Some("reader.gguf"));
    assert_eq!(result, Err(InstallError::Cancelled));
    let held = world.offer.size() - "the weights".len() as u64 + 3;
    assert_eq!(world.state(), State::Partial(held));
    let (result, asked, _) = world.install(None);
    assert_eq!((result, asked), (Ok(()), vec!["reader.gguf".to_owned()]));
    assert_eq!(world.state(), State::Installed);
}

/// An archive that does not unpack leaves no folder that would pass for the program.
#[test]
fn a_program_that_does_not_unpack_is_an_error() {
    let world = World::new("tar");
    std::fs::write(&world.offer.program.as_ref().unwrap().url, "not a tar").unwrap();
    let (result, _, _) = world.install(None);
    assert!(matches!(result, Err(InstallError::Disk(_))), "{result:?}");
    assert!(!world.dir().join("llama").exists());
}

#[test]
fn a_disk_without_room_is_refused_before_any_download() {
    let mut world = World::new("room");
    world.offer.files[1].size = u64::MAX / 4;
    let (result, asked, _) = world.install(None);
    assert!(
        matches!(result, Err(InstallError::NoRoom { needed, free }) if needed > free),
        "{result:?}"
    );
    assert!(asked.is_empty());
}

#[test]
fn a_computer_without_program_is_refused() {
    let mut world = World::new("system");
    world.offer.program = None;
    assert_eq!(world.install(None).0, Err(InstallError::NoProgram));
}

#[test]
fn removing_leaves_the_files_of_the_user() {
    let world = World::new("mine");
    world.install(None).0.unwrap();
    std::fs::write(world.dir().join("notes.txt"), "mine").unwrap();
    world.offer.remove(&world.dir()).unwrap();
    assert_eq!(
        std::fs::read_to_string(world.dir().join("notes.txt")).unwrap(),
        "mine"
    );
    assert_eq!(world.state(), State::Absent);
}
