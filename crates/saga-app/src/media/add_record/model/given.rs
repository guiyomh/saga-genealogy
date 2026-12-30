//! The images given for a record to add, each with the files that show it: those of the tree, those of the user, the scans of a PDF.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::mediaref::Rect;
use saga_usecases::edit::SaveError;
use saga_usecases::media::known_file;
use saga_usecases::record_image::{is_pdf, pdf_scans};

use crate::failure::Failure;
use crate::media::add_record::model::{Image, OnImage, on_image};
use crate::media::record_card::capital;
use crate::media::record_image::image_name;
use crate::media::thumbnails::{SIZE_NORMAL, Thumbnails};

/// The thumbnails of the images of a record to add. They go with it: its files may be scans written for it alone.
fn thumbnails() -> Thumbnails {
    Thumbnails::new(std::env::temp_dir().join("saga-record-thumbnails"))
}

/// The thumbnail of a file of [`Given::files`], made when it is missing; for a background thread.
pub fn thumbnail_of(file: &Path) -> Option<PathBuf> {
    let made =
        thumbnails().get_thumbnail_path(&saga_model::path::text(file), None, None, SIZE_NORMAL);
    made.file().map(Path::to_owned)
}

/// An image given for a record.
#[derive(Debug)]
pub struct Given {
    pub image: Image,
    /// What is shown: a file, the scans of a PDF, or nothing when the file of an image of the tree is missing.
    files: Vec<PathBuf>,
    /// The files written aside to be shown, removed with this.
    made: Vec<PathBuf>,
    title: String,
    /// The frames of the other records on it, each with its name.
    pub others: Vec<(Rect, String)>,
    /// The source and the place of another record it shows.
    pub cited: Option<(String, String)>,
    /// The user gave a file, and the tree had its image.
    pub reused: bool,
}

/// Write an image aside, to show it.
fn write_aside(extension: &str, bytes: &[u8]) -> Result<PathBuf, Failure> {
    static FILES: AtomicU64 = AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "saga-record-{}-{}.{extension}",
        std::process::id(),
        FILES.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, bytes)?;
    Ok(path)
}

fn stem(file: &Path) -> String {
    let stem = file.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

impl Given {
    fn new(image: Image, title: String) -> Self {
        Given {
            image,
            files: Vec::new(),
            made: Vec::new(),
            title,
            others: Vec::new(),
            cited: None,
            reused: false,
        }
    }

    /// An image of the tree.
    pub fn of_tree(media: Handle, known: OnImage) -> Self {
        let mut given = Given::new(Image::Tree(media), known.title);
        given.files = known.file.into_iter().collect();
        given.others = known.frames;
        given.cited = known.cited;
        given
    }

    /// A file of the user, or the scans of a PDF.
    pub fn of_file(file: &Path) -> Result<Self, Failure> {
        if !is_pdf(file) {
            let mut given = Given::new(Image::File(file.to_owned()), stem(file));
            given.files = vec![file.to_owned()];
            return Ok(given);
        }
        let scans = pdf_scans(file).map_err(|error| match error {
            SaveError::Dialog { title, text } => Failure(format!("{title}. {text}")),
            SaveError::Db(error) => error.into(),
        })?;
        let mut given = Given::new(Image::Pdf(file.to_owned(), scans.len()), String::new());
        for scan in scans {
            given.made.push(write_aside(scan.extension, &scan.bytes)?);
        }
        given.files.clone_from(&given.made);
        Ok(given)
    }

    /// An image downloaded.
    pub fn downloaded(name: String, bytes: Vec<u8>) -> Result<Self, Failure> {
        let extension = Path::new(&name).extension();
        let extension = extension.map_or("jpg".into(), |e| e.to_string_lossy());
        let file = write_aside(&extension, &bytes)?;
        let title = stem(Path::new(&name));
        let mut given = Given::new(Image::Downloaded { name, bytes }, title);
        given.files = vec![file.clone()];
        given.made = vec![file];
        Ok(given)
    }

    /// The images of the tree that it is, when the tree has them all; else itself.
    pub fn or_of_tree(self, db: &DbGeneric) -> Vec<Self> {
        let known = self.files.iter().map(|file| known_file(db, file));
        match known.collect::<Option<Vec<Handle>>>() {
            Some(known) if !known.is_empty() => known
                .into_iter()
                .map(|media| {
                    let on_it = on_image(db, &media);
                    let mut given = Given::of_tree(media, on_it);
                    given.reused = true;
                    given
                })
                .collect(),
            _ => vec![self],
        }
    }

    /// What each image of the record it is shows: `None` for one whose file is missing.
    pub fn files(&self) -> impl Iterator<Item = Option<&PathBuf>> {
        (0..self.image.count()).map(|i| self.files.get(i))
    }
}

impl Drop for Given {
    fn drop(&mut self) {
        let thumbnails = thumbnails();
        for file in &self.files {
            let path = saga_model::path::text(file);
            let _ = std::fs::remove_file(thumbnails.build_thumb_path(&path, None, SIZE_NORMAL));
        }
        for file in &self.made {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// The names of the images of the record: "View 5", as its title says, else "Image 2".
pub fn names(images: &[Given]) -> Vec<String> {
    let titles = images
        .iter()
        .flat_map(|given| std::iter::repeat_n(given.title.as_str(), given.image.count()));
    let names = titles.enumerate();
    names
        .map(|(i, title)| capital(&image_name(title, i)))
        .collect()
}

/// Take an image off the record; the other scans of its PDF stay, each an image of its own.
pub fn take_out(images: &mut Vec<Given>, index: usize) -> Result<(), Failure> {
    let mut first = 0;
    for at in 0..images.len() {
        let count = images[at].image.count();
        if index >= first + count {
            first += count;
            continue;
        }
        let mut left = Vec::new();
        if let Image::Pdf(pdf, _) = &images[at].image {
            for (i, scan) in images[at].files.iter().enumerate() {
                if first + i != index {
                    let extension = scan.extension().unwrap_or_default().to_string_lossy();
                    let name = format!("{}.{extension}", stem(pdf));
                    let mut given = Given::downloaded(name, std::fs::read(scan)?)?;
                    given.title.clear();
                    left.push(given);
                }
            }
        }
        images.splice(at..=at, left);
        return Ok(());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PDF of three scans is three images; the one taken off leaves the others, which can be saved without the PDF. The files written to show them go with them.
    #[test]
    fn a_scan_is_taken_out_of_its_pdf() {
        let folder = std::env::temp_dir().join(format!("saga-given-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut pdf = b"%PDF-1.3\n".to_vec();
        let scan = |i: u8| [b"\xff\xd8 scan ".as_slice(), &[b'0' + i], b"\xff\xd9"].concat();
        for i in 1..=3 {
            let scan = scan(i);
            let head = format!(
                "{i} 0 obj\n<</Subtype /Image /Width 9 /Height 9 /Filter /DCTDecode /Length {}>>\nstream\n",
                scan.len()
            );
            pdf.extend([head.as_bytes(), &scan, b"\nendstream\nendobj\n"].concat());
        }
        let (file, photo) = (
            folder.join("record.pdf"),
            folder.join("Valbrune, view 5.jpg"),
        );
        std::fs::write(&file, pdf).unwrap();
        std::fs::write(&photo, scan(4)).unwrap();

        let given = [&photo, &file].map(|file| Given::of_file(file).unwrap());
        let mut images = Vec::from(given);
        assert_eq!(images[1].image, Image::Pdf(file, 3));
        assert_eq!(names(&images), ["View 5", "Image 2", "Image 3", "Image 4"]);
        // The middle scan: the third image of the record.
        take_out(&mut images, 2).unwrap();
        let left = images.iter().map(|given| given.image.clone());
        let scan_of = |i| Image::Downloaded {
            name: "record.jpg".to_owned(),
            bytes: scan(i),
        };
        assert_eq!(
            left.collect::<Vec<_>>(),
            [Image::File(photo.clone()), scan_of(1), scan_of(3)]
        );
        assert_eq!(names(&images), ["View 5", "Image 2", "Image 3"]);
        let made: Vec<PathBuf> = images.iter().flat_map(|g| g.made.clone()).collect();
        assert_eq!(made.len(), 2);
        assert!(made.iter().all(|file| file.is_file()));
        drop(images);
        assert!(!made.iter().any(|file| file.exists()));
        assert!(photo.is_file());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
