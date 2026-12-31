//! Where the media files named in an imported file are.

use std::path::Path;

use saga_db::DbGeneric;

use crate::libgedcom::parser::basename;

/// `__find_file` of gramps/plugins/lib/libgedcom.py: `(found, path)` of a media file, looked for where the imported file is and in the media directory.
pub(crate) fn find_file(db: &DbGeneric, fullname: &str, altpath: &str) -> (bool, String) {
    let mut fullname = fullname.replace('\\', "/");
    if Path::new(&fullname).is_file() {
        return (true, fullname);
    }
    let chars: Vec<char> = fullname.chars().collect();
    if chars.len() > 3 && chars[1] == ':' {
        fullname = chars[2..].iter().collect();
    }
    let join = |a: &str, b: &str| saga_model::path::join(&[a, b]);
    let other = join(altpath, &fullname);
    if Path::new(&other).is_file() {
        return (true, other);
    }
    let base = basename(&fullname);
    let other = join(altpath, &base);
    if Path::new(&other).is_file() {
        return (true, other);
    }
    // An invalid variable in the media path raises in Gramps; Saga looks no further.
    let env = saga_db::file::FileEnv::from_process();
    let kept = |name: &str| {
        let full = saga_db::file::media_path_full(db, name, None, &env);
        full.is_ok_and(|full| Path::new(&full).is_file())
    };
    if kept(&fullname) {
        return (true, fullname);
    }
    if kept(&base) {
        return (true, base);
    }
    (false, fullname)
}
