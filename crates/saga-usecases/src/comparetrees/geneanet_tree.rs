//! "Compare with another tree" from a recording of Saga's Geneanet extension, a Saga addition (`port/notes.md`, M9): `saga_calc::tool::geneanet_tree` writes its people as a GEDCOM tree, read here as if someone had sent it, with the images the recording holds.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use saga_calc::tool::geneanet::Recording;
use saga_calc::tool::geneanet_tree::tree_of;
use saga_db::user::User;
use saga_model::person::Person;

use super::OtherTree;
use crate::exchange::{ImportFailure, Message};
use crate::geneanet::unreadable;
use crate::i18n::tr;

/// A folder of the system's temporary one, for the user alone, deleted with the tree read from it.
pub(super) struct Unpacked(PathBuf);

impl Unpacked {
    fn new() -> std::io::Result<Self> {
        let name = format!("saga-geneanet-{}", saga_db::id::create_id());
        let path = std::env::temp_dir().join(name);
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut folder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
        folder.create(&path)?;
        Ok(Unpacked(path))
    }
}

impl Drop for Unpacked {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            log::warn!("{}: {error}", self.0.display());
        }
    }
}

fn failed(detail: String) -> ImportFailure {
    let title = tr("Could not read the trace");
    ImportFailure::Failed(vec![Message::error(title, detail)])
}

pub(super) fn read(file: &Path, user: Box<dyn User>) -> Result<OtherTree, ImportFailure> {
    let io = |error: std::io::Error| failed(error.to_string());
    let bytes = std::fs::read(file).map_err(io)?;
    let mut read = of_recording(&recording(bytes)?, user)?;
    file.clone_into(&mut read.file);
    Ok(read)
}

pub(crate) fn recording(bytes: Vec<u8>) -> Result<Recording, ImportFailure> {
    Recording::read(bytes).map_err(|error| failed(unreadable(error)))
}

pub(crate) fn of_recording(
    recording: &Recording,
    user: Box<dyn User>,
) -> Result<OtherTree, ImportFailure> {
    let io = |error: std::io::Error| failed(error.to_string());
    let folder = Unpacked::new().map_err(io)?;
    // The names are Saga's own: those of the archive could lead out of the folder.
    let count = RefCell::new((0, Ok(())));
    let tree = tree_of(recording, |image| {
        let (bytes, extension) = recording.image(image)?;
        let (count, written) = &mut *count.borrow_mut();
        *count += 1;
        let name = format!("image-{count}.{extension}");
        if written.is_ok() {
            *written = std::fs::write(folder.0.join(&name), bytes);
        }
        Some(name)
    });
    count.into_inner().1.map_err(io)?;
    let tree = tree.ok_or_else(|| {
        failed(tr(
            "An older extension saved this file, with the images alone: update the extension and record the people again.",
        ))
    })?;
    let gedcom = folder.0.join("geneanet.ged");
    std::fs::write(&gedcom, &tree.gedcom).map_err(io)?;
    let mut read = super::read(&gedcom, None, user)?;
    for id in &tree.contemporaries {
        if let Ok(Some(mut person)) = read.db.get_from_saga_id::<Person>(id) {
            person.private = true;
            let kept = read.db.with_txn("private", |db, trans| {
                db.commit(&mut person, trans, None);
                Ok::<(), saga_db::DbError>(())
            });
            kept.map_err(|error| failed(error.to_string()))?;
        }
    }
    let handle = |id: &String| read.db.get_from_saga_id::<Person>(id).ok()??.handle;
    read.seen = tree.seen.iter().map(|id| handle(id.as_ref()?)).collect();
    // The dates of the file are Geneanet's, not GEDCOM's.
    read.gedcom = false;
    read._images = Some(folder);
    Ok(read)
}
