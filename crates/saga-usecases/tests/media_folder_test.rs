//! The media folder of a tree and its change (`saga_usecases::media_folder`), Saga additions. The files are invented.

mod common;

use std::path::{Path, PathBuf};

use common::TempDir;
use saga_db::DbGeneric;
use saga_db::file::FileEnv;
use saga_model::media::Media;
use saga_usecases::edit::SaveError;
use saga_usecases::media::{MediaPaths, add_files};
use saga_usecases::media_folder::{self, Copied, copy, finish, leave, offer, plan};

/// A tree on disk, with media at these paths.
fn tree(dir: &TempDir, paths: &[&str]) -> DbGeneric {
    std::fs::create_dir_all(dir.0.join("trees")).unwrap();
    let mut db = DbGeneric::create(&dir.0.join("trees/family.saga"), "Family").unwrap();
    db.with_txn::<_, saga_db::DbError>("media", |db, trans| {
        for path in paths {
            let mut media = Media::new();
            media.path = (*path).to_owned();
            media.mime = "image/jpeg".to_owned();
            db.add_media(&mut media, trans, true)?;
        }
        Ok(())
    })
    .unwrap();
    db
}

fn write(file: &Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

fn read(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap_or_default()
}

fn paths(db: &DbGeneric) -> Vec<String> {
    let mut paths: Vec<String> = db.iter_media().map(|m| m.unwrap().path).collect();
    paths.sort();
    paths
}

fn full(db: &DbGeneric, path: &str) -> PathBuf {
    PathBuf::from(MediaPaths::of(db).full_path(path).unwrap())
}

fn change(db: &mut DbGeneric, setting: Option<&str>) -> Result<usize, SaveError> {
    let plan = plan(db, setting).unwrap();
    let mut copied = Copied::default();
    copy(&plan, &mut copied)?;
    finish(db, plan, copied)
}

#[test]
fn a_tree_has_its_folder_beside_it() {
    let dir = TempDir::new("media-beside");
    let mut db = tree(&dir, &[]);
    let beside = dir.0.join("trees/Saga Media");
    assert_eq!(MediaPaths::of(&db).base(), Some(beside.clone()));
    // Nothing is made until there is a file to keep.
    assert!(!beside.exists());
    // An import may still give the tree a media path; not once it has files beside it.
    assert!(!db.has_media_folder());
    let scan = dir.0.join("scan.pdf");
    write(&scan, "scan");
    add_files(&mut db, std::slice::from_ref(&scan)).unwrap();
    let kept = full(&db, &paths(&db)[0]);
    assert!(kept.starts_with(&beside), "{}", kept.display());
    assert_eq!((read(&kept), read(&scan)), ("scan".into(), "scan".into()));

    assert!(db.has_media_folder());

    // The tree does not keep the folder: it follows the file of the tree, and no export says it.
    assert_eq!(db.own_mediapath(), None);

    // A backup in another folder reads the images of the tree.
    let copy = dir.0.join("backups/family-copy.saga");
    std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
    db.save_copy(&copy, "copy", None).unwrap();
    let mut backup = DbGeneric::load(&copy, true).unwrap();
    assert_eq!(MediaPaths::of(&backup).base(), Some(beside));
    backup.close().unwrap();
    db.close().unwrap();
}

#[test]
fn the_files_follow_the_folder() {
    let dir = TempDir::new("media-follow");
    let mut db = tree(
        &dir,
        &[
            "Records/a.jpg",
            "b.jpg",
            "../out.jpg",
            "gone.jpg",
            "http://x.org/i.jpg",
        ],
    );
    let (old, new) = (dir.0.join("trees/Saga Media"), dir.0.join("new"));
    write(&old.join("Records/a.jpg"), "a");
    write(&old.join("b.jpg"), "b");
    write(&old.join("other.txt"), "not of the tree");
    write(&dir.0.join("trees/out.jpg"), "out");
    let setting = new.to_string_lossy().into_owned();

    let planned = plan(&db, Some(&setting)).unwrap();
    assert_eq!(
        (planned.count(), planned.staying(), planned.size),
        (2, 0, 2)
    );
    assert_eq!((&planned.from, &planned.to), (&old, &new));
    // Looking changes nothing.
    assert!(!new.exists());

    assert_eq!(change(&mut db, Some(&setting)).unwrap(), 2);
    assert_eq!(db.own_mediapath(), Some(setting));
    assert_eq!(read(&new.join("Records/a.jpg")), "a");
    assert_eq!(read(&new.join("b.jpg")), "b");
    assert!(!old.join("Records").exists() && !old.join("b.jpg").exists());
    assert_eq!(read(&old.join("other.txt")), "not of the tree");
    // A file outside of the folder stays, and is still found.
    let out = dir.0.join("trees/out.jpg");
    let out = out.to_string_lossy().into_owned();
    assert!(paths(&db).contains(&out), "{:?}", paths(&db));
    assert!(MediaPaths::of(&db).found(&out));

    // And back beside the tree.
    assert_eq!(change(&mut db, None).unwrap(), 2);
    assert_eq!(db.own_mediapath(), None);
    assert_eq!(read(&old.join("Records/a.jpg")), "a");
    assert!(!new.join("b.jpg").exists());
    db.close().unwrap();
}

/// A file with the same name and another content, or a file that comes meanwhile: nothing is lost.
#[test]
fn no_file_is_replaced() {
    let dir = TempDir::new("media-replace");
    let mut db = tree(&dir, &["a.jpg", "b.jpg"]);
    let (old, new) = (dir.0.join("trees/Saga Media"), dir.0.join("new"));
    write(&old.join("a.jpg"), "a");
    write(&old.join("b.jpg"), "b");
    write(&new.join("b.jpg"), "another");
    let setting = new.to_string_lossy().into_owned();
    let failed = change(&mut db, Some(&setting));
    assert!(
        matches!(failed, Err(SaveError::Dialog { .. })),
        "{failed:?}"
    );
    assert_eq!(db.own_mediapath(), None);
    assert_eq!(read(&new.join("b.jpg")), "another");
    assert!(!new.join("a.jpg").exists(), "the copies made are removed");
    assert_eq!(
        (read(&old.join("a.jpg")), read(&old.join("b.jpg"))),
        ("a".into(), "b".into())
    );

    // The same content there already is used, and what is added while the files are copied goes too.
    write(&new.join("b.jpg"), "b");
    let plan = plan(&db, Some(&setting)).unwrap();
    let mut copied = Copied::default();
    copy(&plan, &mut copied).unwrap();
    write(&old.join("c.jpg"), "c");
    db.with_txn::<_, saga_db::DbError>("media", |db, trans| {
        let mut media = Media::new();
        media.path = "c.jpg".to_owned();
        db.add_media(&mut media, trans, true)
    })
    .unwrap();
    assert_eq!(finish(&mut db, plan, copied).unwrap(), 3);
    assert_eq!(read(&new.join("c.jpg")), "c");
    assert!(!old.join("c.jpg").exists());
    db.close().unwrap();
}

/// A link to the folder is the folder: its files are not taken for copies, and stay.
#[cfg(unix)]
#[test]
fn a_link_to_the_folder_moves_nothing() {
    let dir = TempDir::new("media-link");
    let mut db = tree(&dir, &["a.jpg"]);
    let old = dir.0.join("trees/Saga Media");
    write(&old.join("a.jpg"), "a");
    let link = dir.0.join("link");
    std::os::unix::fs::symlink(&old, &link).unwrap();
    assert_eq!(change(&mut db, Some(&link.to_string_lossy())).unwrap(), 0);
    assert_eq!(read(&link.join("a.jpg")), "a");
    db.close().unwrap();
}

/// The files of a tree made before the folder beside it are in the pictures directory, which is the user's: they are still found, those Saga wrote are moved, the user's own are copied.
#[test]
fn the_files_in_the_pictures_directory() {
    let pictures = PathBuf::from(FileEnv::from_process().user_pictures);
    let name = format!("saga-test-{}", std::process::id());
    let own = format!("{name}/scan.jpg");
    let saga = format!("{}/{name}.jpg", saga_usecases::i18n::tr("Received images"));
    let dir = TempDir::new("media-pictures");
    let mut db = tree(&dir, &[&own, &saga]);
    assert_eq!(offer(&db), None);
    write(&pictures.join(&own), "own");
    write(&pictures.join(&saga), "saga");
    assert_eq!(read(&full(&db, &own)), "own");

    let offered = offer(&db).unwrap();
    assert_eq!((offered.count(), offered.staying()), (2, 1));
    leave(&mut db);
    assert_eq!(offer(&db), None);
    assert!(!media_folder::plan(&db, None).unwrap().is_empty());

    assert_eq!(change(&mut db, None).unwrap(), 2);
    let (own_stays, saga_stays) = (pictures.join(&own).exists(), pictures.join(&saga).exists());
    std::fs::remove_dir_all(pictures.join(&name)).unwrap();
    assert!(own_stays && !saga_stays);
    let beside = dir.0.join("trees/Saga Media");
    assert_eq!(read(&beside.join(&own)), "own");
    assert_eq!(read(&full(&db, &saga)), "saga");
    db.close().unwrap();
}
