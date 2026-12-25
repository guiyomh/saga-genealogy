//! Reading a recording of the Geneanet extension, a Saga addition (`saga_calc::tool::geneanet`). `data/geneanet.tar` is made by the extension's own code (`just extension-fixture`), with an invented family. What the plan says of a tree is tested with what it writes, in `saga-usecases` (`geneanet_test.rs`).

use saga_calc::tool::geneanet::{ReadError, Recording};

fn recording() -> Vec<u8> {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/geneanet.tar");
    std::fs::read(file).unwrap()
}

#[test]
fn reads_the_people_and_their_images() {
    let recording = Recording::read(recording()).unwrap();
    let names: Vec<String> = recording.people.iter().map(|p| p.name()).collect();
    assert_eq!(
        names,
        [
            "Jean DURAND",
            "Léa PETIT",
            "Zoé DURAND",
            "Ulysse INCONNU",
            "Paul DURAND"
        ]
    );
    let jean = &recording.people[0];
    assert_eq!(jean.birth, Some((1872, 4, 5)));
    assert_eq!(jean.death, None);
    let birth = &jean.images[0];
    assert!(birth.record);
    assert_eq!(birth.date, Some((1872, 4, 5)));
    assert_eq!(
        recording.image(birth),
        Some((b"JPEG of 10-0".as_slice(), "jpg"))
    );
    assert_eq!(jean.images[3].date, Some((1900, 0, 0)));
    // The extension could not download this one.
    assert_eq!(jean.images[4].title, "Perdu");
    assert_eq!(recording.image(&jean.images[4]), None);
}

#[test]
fn refuses_what_is_not_a_whole_recording() {
    let bytes = recording();
    let read = |bytes: Vec<u8>| Recording::read(bytes).unwrap_err();
    assert_eq!(read(Vec::new()), ReadError::NotARecording);
    assert_eq!(read(b"0 HEAD\n".repeat(200)), ReadError::NotARecording);
    // Another tar archive.
    let mut other = bytes.clone();
    other[..13].copy_from_slice(b"something.txt");
    assert_eq!(read(other), ReadError::NotARecording);
    // Cut in the description, then in an image.
    assert_eq!(read(bytes[..1000].to_vec()), ReadError::Damaged);
    let image = bytes.windows(12).position(|w| w == b"JPEG of 10-0");
    assert_eq!(
        read(bytes[..image.unwrap() + 5].to_vec()),
        ReadError::Damaged
    );
    // A size that is no number, or that goes past every address.
    let mut size = bytes.clone();
    size[124..135].copy_from_slice(b"77777777777");
    assert_eq!(read(size.clone()), ReadError::Damaged);
    size[124..135].copy_from_slice(b"-0000000001");
    assert_eq!(read(size), ReadError::Damaged);
    // A version to come.
    let mut recent = bytes;
    let at = recent
        .windows(12)
        .position(|w| w == b"\"version\": 1")
        .unwrap();
    recent[at + 11] = b'2';
    assert_eq!(read(recent), ReadError::TooRecent);
}
