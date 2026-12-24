//! Port of `os.path` as Gramps uses it: `posixpath` on Linux and macOS, `ntpath` on Windows.
//!
//! A path that Saga keeps or compares as text has one form on every system: `/` between its folders. On Windows, where a path may also start with a drive (`C:/Users/me`) or a share (`//server/share`), [`text`] and [`normpath`] turn `\` into `/`, and the other functions read both. Windows opens such a path as it is. On the other systems `\` is a character like any other.
//!
//! Deviation (`port/notes.md`, M9): `ntpath` writes `\`.

use std::path::{Path, PathBuf};

const WINDOWS: bool = cfg!(windows);

/// The path of a file as text.
pub fn text(path: &Path) -> String {
    slashed(WINDOWS, &path.to_string_lossy())
}

/// A path the system gives as text, in an environment variable for example.
pub fn from_system(path: &str) -> String {
    slashed(WINDOWS, path)
}

/// A path to show the user: with `\` on Windows, where people expect it.
pub fn shown(path: &str) -> String {
    if WINDOWS && !path.contains("://") {
        path.replace('/', "\\")
    } else {
        path.to_owned()
    }
}

/// The path to give to a function of the system that does not read `/`, such as the file manager's.
pub fn to_system(path: &Path) -> PathBuf {
    if WINDOWS {
        PathBuf::from(shown(&path.to_string_lossy()))
    } else {
        path.to_owned()
    }
}

/// A name for a file made from a title: the characters the system refuses become `-`.
pub fn file_name(title: &str) -> String {
    let refused: &[char] = if WINDOWS {
        &['/', '\\', ':', '*', '?', '"', '<', '>', '|']
    } else {
        &['/']
    };
    title.replace(refused, "-")
}

/// `os.path.isabs`.
pub fn isabs(path: &str) -> bool {
    isabs_on(WINDOWS, path)
}

/// `os.path.join`: a later absolute part restarts the path.
pub fn join(parts: &[&str]) -> String {
    join_on(WINDOWS, parts)
}

/// `os.path.normpath`: "." and empty components dropped, ".." resolved where it can be; "." for an empty result.
pub fn normpath(path: &str) -> String {
    normpath_on(WINDOWS, path)
}

/// `os.path.splitdrive`: the drive or the share, nothing on the systems that have none, and the rest.
pub fn splitdrive(path: &str) -> (&str, &str) {
    path.split_at(drive_len(WINDOWS, path))
}

/// `os.path.split`: the folder, without the slashes at its end unless it is the root, and the name.
pub fn split(path: &str) -> (&str, &str) {
    split_on(WINDOWS, path)
}

/// `os.path.basename`.
pub fn basename(path: &str) -> &str {
    split(path).1
}

/// `os.path.dirname`.
pub fn dirname(path: &str) -> &str {
    split(path).0
}

/// `os.path.expanduser`, for a leading `~` alone or followed by a slash; `home` is the user's home directory, without which the path stays as it is.
pub fn expanduser(path: &str, home: Option<&str>) -> String {
    match (path.strip_prefix('~'), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with(|c| is_sep(WINDOWS, c)) => {
            format!("{}{rest}", home.trim_end_matches(|c| is_sep(WINDOWS, c)))
        }
        _ => path.to_owned(),
    }
}

fn is_sep(windows: bool, c: char) -> bool {
    c == '/' || (windows && c == '\\')
}

fn slashed(windows: bool, path: &str) -> String {
    if !windows {
        return path.to_owned();
    }
    // The long form of `std::fs::canonicalize`, which Windows does not read with `/`.
    let path = match path.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_owned(),
    };
    path.replace('\\', "/")
}

/// The length of `C:` or `//server/share` at the start of a path of Windows.
fn drive_len(windows: bool, path: &str) -> usize {
    let bytes = path.as_bytes();
    if !windows {
        return 0;
    }
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return 2;
    }
    let sep = |i: usize| bytes.get(i).is_some_and(|b| is_sep(true, *b as char));
    if !(sep(0) && sep(1)) || sep(2) {
        return 0;
    }
    let next = |from: usize| (from..bytes.len()).find(|i| sep(*i));
    match next(2) {
        Some(server) => next(server + 1).unwrap_or(bytes.len()),
        None => bytes.len(),
    }
}

fn isabs_on(windows: bool, path: &str) -> bool {
    let drive = drive_len(windows, path);
    drive > 2 || path[drive..].starts_with(|c| is_sep(windows, c))
}

fn join_on(windows: bool, parts: &[&str]) -> String {
    let mut path = String::new();
    for (i, part) in parts.iter().enumerate() {
        if i == 0 || drive_len(windows, part) > 0 {
            path = (*part).to_owned();
        } else if isabs_on(windows, part) {
            // `/folder` is on the drive of what comes before.
            path.truncate(drive_len(windows, &path));
            path.push_str(part);
        } else {
            if !path.is_empty() && !path.ends_with(|c| is_sep(windows, c)) {
                path.push('/');
            }
            path.push_str(part);
        }
    }
    path
}

fn normpath_on(windows: bool, path: &str) -> String {
    if path.is_empty() {
        return ".".to_owned();
    }
    let path = slashed(windows, path);
    let (drive, rest) = path.split_at(drive_len(windows, &path));
    // POSIX allows one or two leading slashes, but treats three or more as one.
    let slashes = if !rest.starts_with('/') {
        0
    } else if !windows && rest.starts_with("//") && !rest.starts_with("///") {
        2
    } else {
        1
    };
    let mut comps: Vec<&str> = Vec::new();
    for comp in rest.split('/') {
        if comp.is_empty() || comp == "." {
            continue;
        }
        if comp != ".." || (slashes == 0 && comps.is_empty()) || comps.last() == Some(&"..") {
            comps.push(comp);
        } else {
            comps.pop();
        }
    }
    let result = format!("{drive}{}{}", "/".repeat(slashes), comps.join("/"));
    if result.is_empty() {
        ".".to_owned()
    } else {
        result
    }
}

fn split_on(windows: bool, path: &str) -> (&str, &str) {
    let drive = drive_len(windows, path);
    let name = path[drive..]
        .rfind(|c| is_sep(windows, c))
        .map_or(drive, |i| drive + i + 1);
    let (head, name) = path.split_at(name);
    let folder = drive + head[drive..].trim_end_matches(|c| is_sep(windows, c)).len();
    // The root keeps its slashes.
    (
        if folder == drive {
            head
        } else {
            &head[..folder]
        },
        name,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posix_paths() {
        for (path, normal) in [
            ("", "."),
            ("/", "/"),
            ("//", "//"),
            ("a//b/./c/..", "a/b"),
            ("///a/../..", "/"),
            ("a/../..", ".."),
            ("../a/..", ".."),
            ("/../a", "/a"),
            ("//a", "//a"),
            ("///a", "/a"),
            ("../a", "../a"),
            (r"a\b", r"a\b"),
            ("C:/a", "C:/a"),
        ] {
            assert_eq!(normpath_on(false, path), normal, "{path}");
        }
        assert!(!isabs_on(false, "C:/a"));
        assert_eq!(join_on(false, &["/a", "b", "c"]), "/a/b/c");
        assert_eq!(join_on(false, &["/a/", "/b"]), "/b");
        assert_eq!(join_on(false, &["", "b"]), "b");
        assert_eq!(split_on(false, "/a//b"), ("/a", "b"));
        assert_eq!(split_on(false, "/b"), ("/", "b"));
        assert_eq!(split_on(false, "b"), ("", "b"));
        assert_eq!(split_on(false, r"a\b"), ("", r"a\b"));
    }

    #[test]
    fn windows_paths() {
        for (path, normal) in [
            (r"C:\Users\me\..\x.jpg", "C:/Users/x.jpg"),
            (r"C:\..", "C:/"),
            ("c:a", "c:a"),
            (r"\\server\share\a\.\b", "//server/share/a/b"),
            (r"\\?\C:\a", "C:/a"),
            (r"\\?\UNC\server\share\a", "//server/share/a"),
            (r"photos\a.jpg", "photos/a.jpg"),
            (r"\a", "/a"),
        ] {
            assert_eq!(normpath_on(true, path), normal, "{path}");
        }
        for path in [r"C:\a", "C:/a", r"\\server\share", "/a"] {
            assert!(isabs_on(true, path), "{path}");
        }
        for path in ["C:a", "a", "é:/a"] {
            assert!(!isabs_on(true, path), "{path}");
        }
        assert_eq!(join_on(true, &[r"C:\a\", "b"]), r"C:\a\b");
        assert_eq!(join_on(true, &["C:/a", "D:/b"]), "D:/b");
        assert_eq!(join_on(true, &["C:/a", "/b"]), "C:/b");
        assert_eq!(split_on(true, r"C:\a\b"), (r"C:\a", "b"));
        assert_eq!(split_on(true, "C:/b"), ("C:/", "b"));
        assert_eq!(split_on(true, "C:b"), ("C:", "b"));
    }

    #[test]
    fn the_home_directory() {
        assert_eq!(expanduser("~/a", Some("/home/u/")), "/home/u/a");
        assert_eq!(expanduser("~", Some("/home/u")), "/home/u");
        assert_eq!(expanduser("~u/a", Some("/home/u")), "~u/a");
        assert_eq!(expanduser("~/a", None), "~/a");
    }
}
