//! Port of what Gramps uses of Python's `mimetypes` module: `guess_type` of a file path and `types_map`, on the module's default tables only.

use crate::mimetypes_data::{ENCODINGS_MAP, SUFFIX_MAP, TYPES_MAP};

fn lookup<'a>(table: &'a [(&'a str, &'a str)], key: &str) -> Option<&'a str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// `os.path.splitext` of a POSIX path.
pub fn splitext(path: &str) -> (String, String) {
    let sep = path.rfind('/').map_or(0, |i| i + 1);
    let name = &path[sep..];
    let leading = name.len() - name.trim_start_matches('.').len();
    match name[leading..].rfind('.') {
        Some(dot) => {
            let at = sep + leading + dot;
            (path[..at].to_owned(), path[at..].to_owned())
        }
        None => (path.to_owned(), String::new()),
    }
}

/// `mimetypes.types_map.get(ext)`.
pub fn types_map(ext: &str) -> Option<&'static str> {
    lookup(TYPES_MAP, ext)
}

/// `mimetypes.guess_type(path)[0]` for a file path.
pub fn guess_type(path: &str) -> Option<&'static str> {
    let (mut base, mut ext) = splitext(path);
    while let Some(suffix) = lookup(SUFFIX_MAP, &ext.to_lowercase()) {
        (base, ext) = splitext(&format!("{base}{suffix}"));
    }
    if lookup(ENCODINGS_MAP, &ext).is_some() {
        (_, ext) = splitext(&base);
    }
    lookup(TYPES_MAP, &ext.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_of_paths() {
        assert_eq!(guess_type("/a/b/photo.JPG"), Some("image/jpeg"));
        assert_eq!(guess_type("/a/b/photo.png"), Some("image/png"));
        assert_eq!(guess_type("/a/b.d/noext"), None);
        assert_eq!(guess_type("/a/.hidden"), None);
        assert_eq!(guess_type("/a/x.tgz"), Some("application/x-tar"));
        assert_eq!(
            splitext("/a/b.tar.gz"),
            ("/a/b.tar".to_owned(), ".gz".to_owned())
        );
    }
}
