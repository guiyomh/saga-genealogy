//! Port of gramps/gen/utils/file.py
//!
//! File and folder utilities: media paths, relative paths, checksums. The rules of the paths are [`saga_model::path`]'s.
//!
//! Deviations (`port/notes.md`, M3): Gramps reads its environment from `gramps/gen/const.py` (`USER_HOME`, `USER_PICTURES`, `ENV`); here the caller passes it as a [`FileEnv`], which [`FileEnv::from_process`] builds the way `const.py` does, from `SAGAHOME` (`GRAMPSHOME` in Gramps) or `HOME`, with Saga's directories in place of Gramps'. The database's save path, `db.get_save_path()`, is an argument, since the in-memory database has no directory. `get_empty_tempdir` and `rm_tempdir` are not ported: nothing in the file formats uses them. `create_checksum` computes MD5 itself, as `hashlib.md5` does.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use saga_model::path;
pub use saga_model::path::{isabs, join, normpath};

use crate::generic::DbGeneric;

/// `_NEW_NAME_PATTERN`.
const NEW_NAME_PATTERN: (&str, &str) = ("Untitled_", ".");

/// What gramps/gen/const.py gives these functions: `USER_HOME`, `USER_PICTURES` and the `ENV` dictionary (`os.environ` updated with Gramps' own variables).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileEnv {
    /// `USER_HOME`.
    pub user_home: String,
    /// `USER_PICTURES`.
    pub user_pictures: String,
    /// The user data directory of Gramps, where Saga first kept the files of a tree without a media path: read only, for the files that are still there.
    pub former_data: Option<String>,
    /// `dict(os.environ)` updated with `ENV`, for `str.format` in `expand_path`.
    pub vars: BTreeMap<String, String>,
}

/// The user's directories that gramps/gen/const.py computes and the rest follows from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppDirs {
    /// `USER_HOME`.
    pub user_home: String,
    /// `USER_DATA`.
    pub user_data: String,
    /// `USER_CONFIG`.
    pub user_config: String,
    /// `USER_CACHE`.
    pub user_cache: String,
}

impl AppDirs {
    /// The directories for the given environment variables, named `saga` where Gramps' are named `gramps`: in `SAGAHOME`; else, with `USERPROFILE`, which Windows sets, in `APPDATA`; else in the XDG directories GLib gives (`XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME` or their defaults in `HOME`). `SAFEMODE` gives the configuration directory.
    ///
    /// Deviation: on Windows the cache is in `LOCALAPPDATA`, where GLib gives the directory of Internet Explorer's cache, which Windows empties.
    pub fn from_vars(vars: &BTreeMap<String, String>) -> Self {
        let var = |name: &str| {
            vars.get(name)
                .filter(|dir| !dir.is_empty())
                .map(|dir| path::from_system(dir))
        };
        let home = home_dir(vars).unwrap_or_default();
        let xdg = |name: &str, default: &str| {
            join(&[
                &var(name).unwrap_or_else(|| join(&[&home, default])),
                "saga",
            ])
        };
        let profile = var("USERPROFILE");
        let (user_home, user_data, user_config) = if let Some(saga_home) = home_var(vars) {
            let saga_home = path::from_system(&saga_home);
            let data = join(&[&saga_home, "saga"]);
            (saga_home, data.clone(), data)
        } else if let Some(profile) = &profile {
            let roaming = var("APPDATA").unwrap_or_else(|| join(&[profile, "AppData", "Roaming"]));
            let data = join(&[&roaming, "saga"]);
            (profile.clone(), data.clone(), data)
        } else {
            (
                home.clone(),
                xdg("XDG_DATA_HOME", ".local/share"),
                xdg("XDG_CONFIG_HOME", ".config"),
            )
        };
        let user_cache = match &profile {
            Some(profile) if var("XDG_CACHE_HOME").is_none() => {
                let local =
                    var("LOCALAPPDATA").unwrap_or_else(|| join(&[profile, "AppData", "Local"]));
                join(&[&local, "saga", "cache"])
            }
            _ => xdg("XDG_CACHE_HOME", ".cache"),
        };
        AppDirs {
            user_home,
            user_data,
            user_config: vars
                .get("SAFEMODE")
                .map_or(user_config, |dir| path::from_system(dir)),
            user_cache,
        }
    }
}

/// The user's home directory, for `~`: `USERPROFILE` on Windows, where `HOME` is that of a Unix shell if there is one; `HOME` elsewhere.
pub fn home_dir(vars: &BTreeMap<String, String>) -> Option<String> {
    let names: &[&str] = if cfg!(windows) {
        &["USERPROFILE", "HOME"]
    } else {
        &["HOME"]
    };
    names
        .iter()
        .find_map(|name| vars.get(*name).filter(|dir| !dir.is_empty()))
        .map(|dir| path::from_system(dir))
}

/// [`home_dir`] of this process.
pub fn process_home() -> Option<String> {
    home_dir(&std::env::vars().collect())
}

impl FileEnv {
    /// The environment of this process, as gramps/gen/const.py reads it: `USER_HOME` as [`AppDirs`] gives it; `USER_PICTURES` is the user's pictures directory, as GLib gives it: on Windows the one of the system, which may be in OneDrive, elsewhere `XDG_PICTURES_DIR` of `user-dirs.dirs` in the configuration directory, else `Pictures` in the home directory. `vars` holds the variables of `os.environ` and the directories of `const.ENV` that do not depend on the installation (`ROOT_DIR`, `GLADE_DIR`, `PLUGINS_DIR`, `DATA_DIR` and `IMAGE_DIR` are left out).
    pub fn from_process() -> Self {
        let vars: BTreeMap<String, String> = std::env::vars().collect();
        let pictures = system_pictures(&vars);
        let mut env = Self::from_vars(vars);
        if let Some(pictures) = pictures {
            env.user_pictures = pictures;
        }
        env
    }

    /// [`FileEnv::from_process`] on the given environment variables, without asking the system for the pictures directory.
    pub fn from_vars(vars: BTreeMap<String, String>) -> Self {
        let home = home_dir(&vars).unwrap_or_default();
        let AppDirs {
            user_home,
            user_data,
            user_config,
            user_cache,
        } = AppDirs::from_vars(&vars);
        // Saga never kept anything there on Windows.
        let former_data = (!cfg!(windows)).then(|| match vars.get("XDG_DATA_HOME") {
            Some(dir) if !dir.is_empty() => join(&[dir, "gramps"]),
            _ => join(&[&home, ".local/share", "gramps"]),
        });
        let version_dir_name = concat!(
            "saga",
            env!("CARGO_PKG_VERSION_MAJOR"),
            env!("CARGO_PKG_VERSION_MINOR")
        );
        let version_dir = join(&[&user_config, version_dir_name]);
        let user_data_version = join(&[&user_data, version_dir_name]);
        let thumb_dir = join(&[&user_cache, "thumb"]);
        let mut vars = vars;
        for (key, value) in [
            ("USER_HOME", user_home.clone()),
            ("USER_CACHE", user_cache),
            ("USER_CONFIG", user_config),
            ("USER_DATA", user_data.clone()),
            ("VERSION", "6.0.8".to_owned()),
            ("major_version", "6.0".to_owned()),
            ("VERSION_DIR", version_dir),
            ("USER_DATA_VERSION", user_data_version.clone()),
            ("THUMB_NORMAL", join(&[&thumb_dir, "normal"])),
            ("THUMB_LARGE", join(&[&thumb_dir, "large"])),
            ("THUMB_DIR", thumb_dir),
            ("USER_PLUGINS", join(&[&user_data_version, "plugins"])),
        ] {
            vars.insert(key.to_owned(), value);
        }
        Self {
            user_home,
            user_pictures: join(&[&home, "Pictures"]),
            former_data,
            vars,
        }
    }
}

impl FileEnv {
    /// Where Saga kept the files of the trees without a media path before [`MEDIA_FOLDER`], the latest first.
    pub fn former_media(&self) -> impl Iterator<Item = String> {
        let pictures = Some(&self.user_pictures).filter(|dir| !dir.is_empty());
        pictures
            .into_iter()
            .chain(&self.former_data)
            .map(|dir| abspath(dir))
    }
}

/// The pictures directory the system names, if it does.
#[cfg(not(windows))]
fn system_pictures(vars: &BTreeMap<String, String>) -> Option<String> {
    let home = home_dir(vars).unwrap_or_default();
    let config = match vars.get("XDG_CONFIG_HOME") {
        Some(dir) if !dir.is_empty() => dir.clone(),
        _ => join(&[&home, ".config"]),
    };
    let dirs = std::fs::read_to_string(join(&[&config, "user-dirs.dirs"])).ok()?;
    xdg_pictures(&dirs, &home)
}

/// The pictures directory the system names, which the user or OneDrive may have moved: the registry has it, with variables such as `%USERPROFILE%`.
#[cfg(windows)]
fn system_pictures(vars: &BTreeMap<String, String>) -> Option<String> {
    let folders = r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";
    let value = windows_registry::CURRENT_USER
        .open(folders)
        .and_then(|key| key.get_string("My Pictures"))
        .ok()?;
    let value = path::from_system(&expand_percent(&value, vars)?);
    isabs(&value).then_some(value)
}

/// The value with its `%NAME%` replaced; `None` when a variable is missing. The names ignore case.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn expand_percent(value: &str, vars: &BTreeMap<String, String>) -> Option<String> {
    let mut out = String::new();
    let mut rest = value;
    while let Some((before, after)) = rest.split_once('%') {
        let (name, after) = after.split_once('%')?;
        out.push_str(before);
        out.push_str(
            vars.iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, value)| value)?,
        );
        rest = after;
    }
    Some(out + rest)
}

/// The directory that holds Saga's own in place of the user's home: `SAGAHOME`, where Gramps reads `GRAMPSHOME` (`port/notes.md`, M9).
pub fn home_var(vars: &BTreeMap<String, String>) -> Option<String> {
    vars.get("SAGAHOME").filter(|dir| !dir.is_empty()).cloned()
}

#[cfg_attr(windows, allow(dead_code))]
/// `XDG_PICTURES_DIR` of a `user-dirs.dirs` file: an absolute path, or one under `$HOME`.
fn xdg_pictures(dirs: &str, home: &str) -> Option<String> {
    let value = dirs
        .lines()
        .find_map(|line| line.trim().strip_prefix("XDG_PICTURES_DIR="))?
        .trim()
        .trim_matches('"');
    match value.strip_prefix("$HOME/") {
        Some(rest) => Some(join(&[home, rest])),
        None => isabs(value).then(|| value.to_owned()),
    }
}

/// `os.path.abspath`, against the current directory.
pub fn abspath(name: &str) -> String {
    if isabs(name) {
        normpath(name)
    } else {
        let cwd = std::env::current_dir()
            .map(|p| path::text(&p))
            .unwrap_or_default();
        normpath(&join(&[&cwd, name]))
    }
}

/// `find_file`: the name if it is a file, else "".
pub fn find_file(filename: &str) -> String {
    if Path::new(filename).is_file() {
        filename.to_owned()
    } else {
        String::new()
    }
}

/// `find_folder`: the name if it is a directory, else "".
pub fn find_folder(filename: &str) -> String {
    if Path::new(filename).is_dir() {
        filename.to_owned()
    } else {
        String::new()
    }
}

/// `get_new_filename`: the first `folder/Untitled_<n>.<ext>` that is not a file.
pub fn get_new_filename(ext: &str, folder: Option<&str>, env: &FileEnv) -> String {
    let folder = folder.unwrap_or("~/");
    let home = home_dir(&env.vars).unwrap_or_default();
    let name = |ix: u64| {
        path::expanduser(
            &format!(
                "{folder}/{}{ix}{}{ext}",
                NEW_NAME_PATTERN.0, NEW_NAME_PATTERN.1
            ),
            Some(&home),
        )
    };
    let mut ix = 1;
    while Path::new(&name(ix)).is_file() {
        ix += 1;
    }
    name(ix)
}

/// `relative_path`: the path of `original` relative to the directory `base`; `original` unchanged when either is not absolute or `base` is not a directory.
pub fn relative_path(original: &str, base: &str) -> String {
    if !Path::new(base).is_dir() || !isabs(base) || !isabs(original) {
        return original.to_owned();
    }
    let original = normpath(original);
    let base = normpath(base);
    let ((base_drive, base), (drive, target)) =
        (path::splitdrive(&base), path::splitdrive(&original));
    if !base_drive.eq_ignore_ascii_case(drive) {
        return original;
    }
    // Windows ignores the case of the names.
    let same = |a: &str, b: &str| a == b || (cfg!(windows) && a.to_lowercase() == b.to_lowercase());
    let base_list: Vec<&str> = base.split('/').filter(|s| !s.is_empty()).collect();
    let target_list: Vec<&str> = target.split('/').filter(|s| !s.is_empty()).collect();
    let common = base_list
        .iter()
        .zip(&target_list)
        .take_while(|(a, b)| same(a, b))
        .count();
    let mut rel_list: Vec<&str> = vec![".."; base_list.len() - common];
    rel_list.extend(&target_list[common..]);
    if rel_list.is_empty() {
        // `os.path.join(*[])` raises in Python; the path is the base itself.
        return String::new();
    }
    join(&rel_list)
}

/// A media path names a `{VARIABLE}` that the environment does not set: the `KeyError` of Gramps' `expand_path`. The field is the name of the variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownVariable(pub String);

impl std::fmt::Display for UnknownVariable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unknown variable in a path: {}", self.0)
    }
}

impl std::error::Error for UnknownVariable {}

/// Python `str.format(**environment)` for the simple `{NAME}` fields `expand_path` documents. A doubled brace is a literal brace; an unknown name is a `KeyError` in Gramps, returned here as [`UnknownVariable`].
fn format_vars(path: &str, vars: &BTreeMap<String, String>) -> Result<String, UnknownVariable> {
    let mut out = String::new();
    let mut chars = path.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            '{' => {
                let mut name = String::new();
                for c in chars.by_ref() {
                    if c == '}' {
                        break;
                    }
                    name.push(c);
                }
                // A tree that comes from Gramps names Gramps' variables; Saga reads its own in their place.
                let name = match name.as_str() {
                    "GRAMPSHOME" => "SAGAHOME".to_owned(),
                    "GRAMPS_RESOURCES" => "SAGA_RESOURCES".to_owned(),
                    _ => name,
                };
                match vars.get(&name) {
                    Some(value) => out.push_str(value),
                    None => return Err(UnknownVariable(name)),
                }
            }
            _ => out.push(c),
        }
    }
    Ok(out)
}

/// `expand_path`: expand `{NAME}` variables from the environment and Gramps' `ENV`, then, if asked, make the path absolute and normal.
pub fn expand_path(path: &str, normalize: bool, env: &FileEnv) -> Result<String, UnknownVariable> {
    let mut vars = env.vars.clone();
    vars.entry("SAGAHOME".to_owned())
        .or_insert_with(|| env.user_home.clone());
    let path = format_vars(path, &vars)?;
    Ok(if normalize { abspath(&path) } else { path })
}

/// The media folder of a tree that is on another computer (a Saga addition, `port/notes.md`, M9): this, then the folder where the files are copied, whatever their paths are over there ([`shared_media_file`]).
pub const SHARED_MEDIA: &str = "saga-shared:";
/// The extension of an empty file that says that the other computer does not have the media file of that name.
pub const ABSENT: &str = "absent";

/// The name under which a guest keeps the file of a media path of another computer, with its extension.
pub fn shared_media_file(filename: &str) -> String {
    let name = filename.rsplit(['/', '\\']).next().unwrap_or_default();
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    let extension = extension
        .filter(|e| (1..=8).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_alphanumeric()));
    // Never the one of a copy in progress, nor of a missing file.
    let extension = extension.filter(|e| !matches!(*e, "part" | ABSENT));
    let stem = md5_hex(filename.as_bytes());
    extension.map_or_else(|| stem.clone(), |extension| format!("{stem}.{extension}"))
}

/// The media folder of a tree without a media path: this one, beside its `.saga` file. Its name does not follow the language, so that it is found again after a change.
pub const MEDIA_FOLDER: &str = "Saga Media";

/// `media_path`: the database's media directory, expanded (`save_path` is `db.get_save_path()`).
pub fn media_path(
    db: &DbGeneric,
    save_path: Option<&str>,
    env: &FileEnv,
) -> Result<String, UnknownVariable> {
    expand_media_path(db.get_mediapath().as_deref(), save_path, env)
}

/// `expand_media_path`: a relative media path is relative to the database directory (`save_path`), else to `USER_HOME`; variables are expanded and the result is absolute and normal. `None` is `USER_PICTURES`.
pub fn expand_media_path(
    mpath: Option<&str>,
    save_path: Option<&str>,
    env: &FileEnv,
) -> Result<String, UnknownVariable> {
    if let Some(dir) = mpath.and_then(|m| m.strip_prefix(SHARED_MEDIA)) {
        return Ok(dir.to_owned());
    }
    let mpath = match mpath {
        Some(m) => m.to_owned(),
        None => abspath(&env.user_pictures),
    };
    let mut mpath = expand_path(&mpath, false, env)?;
    if !isabs(&mpath) {
        let basepath = match save_path {
            Some(p) if !p.is_empty() => p.to_owned(),
            _ => env.user_home.clone(),
        };
        mpath = join(&[&abspath(&basepath), &mpath]);
    }
    Ok(abspath(&mpath))
}

/// `media_path_full`: the full name of a media file, `filename` unchanged when it is a URL or absolute.
pub fn media_path_full(
    db: &DbGeneric,
    filename: &str,
    save_path: Option<&str>,
    env: &FileEnv,
) -> Result<String, UnknownVariable> {
    expand_media_path_full(db.get_mediapath().as_deref(), filename, save_path, env)
}

/// [`media_path_full`] for a database that is not a `DbGeneric`, with its `get_mediapath`.
///
/// A deviation: Saga first kept the files of a tree without a media path in the `USER_DATA` of Gramps ([`FileEnv::former_data`]), then in the pictures directory, where Gramps looks for them, before it had a folder beside the tree ([`MEDIA_FOLDER`]). A file missing from the media folder, but in one of these, is read there, whatever the tree's media path is now.
pub fn expand_media_path_full(
    mpath: Option<&str>,
    filename: &str,
    save_path: Option<&str>,
    env: &FileEnv,
) -> Result<String, UnknownVariable> {
    let url = filename.starts_with("http://") || filename.starts_with("https://");
    if let Some(dir) = mpath
        .and_then(|m| m.strip_prefix(SHARED_MEDIA))
        .filter(|_| !url)
    {
        return Ok(join(&[dir, &shared_media_file(filename)]));
    }
    if url || isabs(filename) {
        return Ok(filename.to_owned());
    }
    let full = join(&[&expand_media_path(mpath, save_path, env)?, filename]);
    if Path::new(&full).exists() {
        return Ok(full);
    }
    let mut former = env.former_media().map(|dir| join(&[&dir, filename]));
    Ok(former.find(|f| Path::new(f).is_file()).unwrap_or(full))
}

fn is_executable(path: &str) -> bool {
    let p = Path::new(path);
    if p.is_dir() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        p.metadata()
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        p.is_file()
    }
}

/// `search_for`: whether the program of a command line (first word, or the quoted first part) is an executable in `PATH`.
pub fn search_for(name: &str) -> bool {
    let name = if let Some(rest) = name.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else {
        name.split_whitespace().next().unwrap_or("")
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|dir| is_executable(&join(&[&path::text(&dir), name])))
}

/// `where_is`: the first executable of that name in `PATH` and the usual binary directories, or "". Gramps scans a set, in no fixed order; this scans `PATH` first.
pub fn where_is(name: &str) -> String {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<String> = Vec::new();
    for dir in std::env::split_paths(&path)
        .map(|dir| path::text(&dir))
        .chain(
            [
                "/bin",
                "/usr/bin",
                "/usr/local/bin",
                "/opt/local/bin",
                "/opt/bin",
            ]
            .map(String::from),
        )
    {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs.iter()
        .map(|dir| join(&[dir, name]))
        .find(|f| is_executable(f))
        .unwrap_or_default()
}

/// `create_checksum`: the MD5 of a file, in hexadecimal, or "" when it cannot be read.
pub fn create_checksum(full_path: &str) -> String {
    let full_path = normpath(full_path);
    let mut data = Vec::new();
    match File::open(&full_path).and_then(|mut f| f.read_to_end(&mut data)) {
        Ok(_) => md5_hex(&data),
        Err(_) => String::new(),
    }
}

/// MD5 (RFC 1321), as `hashlib.md5(...).hexdigest()`.
pub fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let k: Vec<u32> = (0..64)
        .map(|i: u32| ((f64::from(i) + 1.0).sin().abs() * 4_294_967_296.0) as u32)
        .collect();
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());
    let (mut a0, mut b0, mut c0, mut d0) = (
        0x6745_2301u32,
        0xefcd_ab89u32,
        0x98ba_dcfeu32,
        0x1032_5476u32,
    );
    for chunk in msg.chunks(64) {
        let m: Vec<u32> = chunk
            .chunks(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
            .collect();
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    [a0, b0, c0, d0]
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_matches_rfc_1321() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(
                b"12345678901234567890123456789012345678901234567890123456789012345678901234567890"
            ),
            "57edf4a22be3c955ac49da2e2107b67a"
        );
    }

    #[test]
    fn create_checksum_reads_the_example_media() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../upstream/example/gramps/1897_expeditionsmannschaft_rio_a.jpg"
        );
        // The checksum example.gramps records for this file.
        assert_eq!(create_checksum(path), "352c7ae13b8b642471ecae6fa78ce206");
        assert_eq!(create_checksum("/no/such/file"), "");
    }

    /// Windows sets `USERPROFILE`, `APPDATA` and `LOCALAPPDATA`; a Unix shell there may add `HOME`.
    #[test]
    fn the_directories_of_windows() {
        let vars: BTreeMap<String, String> = [
            ("USERPROFILE", "C:/Users/me"),
            ("APPDATA", "C:/Users/me/AppData/Roaming"),
            ("LOCALAPPDATA", "D:/Local"),
            ("HOME", "/c/Users/me"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        let dirs = AppDirs::from_vars(&vars);
        assert_eq!(dirs.user_home, "C:/Users/me");
        assert_eq!(dirs.user_data, "C:/Users/me/AppData/Roaming/saga");
        assert_eq!(dirs.user_config, dirs.user_data);
        assert_eq!(dirs.user_cache, "D:/Local/saga/cache");
        let pictures = |value: &str| expand_percent(value, &vars);
        assert_eq!(
            pictures(r"%UserProfile%\OneDrive\Images").as_deref(),
            Some(r"C:/Users/me\OneDrive\Images")
        );
        assert_eq!(pictures(r"E:\Photos").as_deref(), Some(r"E:\Photos"));
        assert_eq!(pictures(r"%NOPE%\Images"), None);
    }

    #[test]
    fn expand_path_formats_variables() {
        let mut env = FileEnv {
            user_home: "/home/u".to_owned(),
            ..FileEnv::default()
        };
        env.vars
            .insert("SAGA_RESOURCES".to_owned(), "/res".to_owned());
        assert_eq!(
            expand_path("{GRAMPS_RESOURCES}/example/gramps", false, &env),
            Ok("/res/example/gramps".to_owned())
        );
        assert_eq!(
            expand_path("{GRAMPSHOME}/x", true, &env),
            Ok("/home/u/x".to_owned())
        );
        assert_eq!(
            expand_path("{NOPE}", false, &env),
            Err(UnknownVariable("NOPE".to_owned()))
        );
        assert_eq!(
            expand_media_path(Some("media"), Some("/db/tree"), &env),
            Ok("/db/tree/media".to_owned())
        );
        assert_eq!(
            expand_media_path(Some("media"), None, &env),
            Ok("/home/u/media".to_owned())
        );
    }

    #[test]
    fn only_sagahome_moves_the_home() {
        let home = |pairs: &[(&str, &str)]| {
            home_var(
                &pairs
                    .iter()
                    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                    .collect(),
            )
        };
        assert_eq!(home(&[("HOME", "/home/u")]), None);
        assert_eq!(home(&[("GRAMPSHOME", "/g")]), None);
        assert_eq!(home(&[("SAGAHOME", "")]), None);
        assert_eq!(
            home(&[("SAGAHOME", "/s"), ("GRAMPSHOME", "/g")]).as_deref(),
            Some("/s")
        );
    }

    #[test]
    fn the_pictures_directory_is_the_users() {
        let vars = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect()
        };
        let env = FileEnv::from_vars(vars(&[("HOME", "/home/u")]));
        assert_eq!(
            expand_media_path(None, Some("/db/tree"), &env),
            Ok("/home/u/Pictures".to_owned())
        );
        // `SAGAHOME` moves Saga's own directories, not the user's pictures.
        let env = FileEnv::from_vars(vars(&[("HOME", "/home/u"), ("SAGAHOME", "/g")]));
        assert_eq!(env.user_pictures, "/home/u/Pictures");
        for (dirs, expected) in [
            (
                "# comment\nXDG_MUSIC_DIR=\"$HOME/M\"\nXDG_PICTURES_DIR=\"$HOME/Images\"\n",
                Some("/home/u/Images"),
            ),
            ("XDG_PICTURES_DIR=\"/data/photos\"", Some("/data/photos")),
            ("XDG_PICTURES_DIR=\"photos\"", None),
            ("XDG_MUSIC_DIR=\"$HOME/M\"", None),
        ] {
            assert_eq!(xdg_pictures(dirs, "/home/u").as_deref(), expected);
        }
    }

    /// The files kept in `USER_DATA` before the pictures directory was read are still found there, with or without a media path; a file at its place comes first, and one that is nowhere is expected at its place.
    #[test]
    fn media_of_the_former_default_directory_are_found() {
        let dir = std::env::temp_dir().join(format!("saga-former-media-{}", std::process::id()));
        let at = |rest: &str| path::text(&dir.join(rest));
        let write = |rest: &str| {
            let file = dir.join(rest);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, b"x").unwrap();
        };
        write(".local/share/gramps/Archives/old.jpg");
        let mut env = FileEnv::from_vars([("HOME".to_owned(), at(""))].into());
        // Never one on Windows; what follows is the same with one.
        let former_data = at(".local/share/gramps");
        assert_eq!(
            env.former_data,
            (!cfg!(windows)).then(|| former_data.clone())
        );
        env.former_data = Some(former_data);
        let full = |mpath: Option<&str>, name: &str| {
            expand_media_path_full(mpath, name, None, &env).unwrap()
        };
        let media = at("media");
        let former = at(".local/share/gramps/Archives/old.jpg");
        assert_eq!(full(None, "Archives/old.jpg"), former);
        assert_eq!(full(Some(&media), "Archives/old.jpg"), former);
        assert_eq!(
            full(None, "Archives/new.jpg"),
            at("Pictures/Archives/new.jpg")
        );
        write("media/Archives/old.jpg");
        assert_eq!(
            full(Some(&media), "Archives/old.jpg"),
            at("media/Archives/old.jpg")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Port of gramps/gen/utils/test/file_test.py, `FileTest.test_mediapath`; the database directory is a fixed path (`save_path`), not a temporary one.
    mod file_test {
        use super::super::*;

        #[test]
        fn test_mediapath() {
            let tmpdirname = "/tmp/saga-file-test";
            let save = join(&[tmpdirname, "utils_file_test"]);
            let save_path = Some(save.as_str());
            let mut vars = BTreeMap::new();
            vars.insert("HOME".to_owned(), "/home/u".to_owned());
            let env = FileEnv::from_vars(vars.clone());
            let user_home = env.user_home.clone();
            let user_plugins = env.vars["USER_PLUGINS"].clone();
            let mut db = DbGeneric::new();
            let media = |db: &DbGeneric, env: &FileEnv| media_path(db, save_path, env).unwrap();

            // Test without db.mediapath set
            assert_eq!(media(&db, &env), normpath(&abspath(&env.user_pictures)));
            // Test with absolute db.mediapath
            db.set_mediapath(Some(&format!("{}/test_abs", abspath(&user_home))));
            assert_eq!(
                media(&db, &env),
                normpath(&abspath(&format!("{user_home}/test_abs")))
            );
            // Test with relative db.mediapath
            db.set_mediapath(Some("test_rel"));
            assert_eq!(
                media(&db, &env),
                normpath(&abspath(&format!("{tmpdirname}/utils_file_test/test_rel")))
            );
            // Test with environment variable
            db.set_mediapath(Some("/test/{VERSION}/test_var"));
            assert_eq!(media(&db, &env), "/test/6.0.8/test_var");
            db.set_mediapath(Some("{USER_PLUGINS}/test_var"));
            assert_eq!(
                media(&db, &env),
                normpath(&abspath(&format!("{user_plugins}/test_var")))
            );
            let version = concat!(
                "saga",
                env!("CARGO_PKG_VERSION_MAJOR"),
                env!("CARGO_PKG_VERSION_MINOR")
            );
            assert_eq!(
                user_plugins,
                format!("/home/u/.local/share/saga/{version}/plugins")
            );
            db.set_mediapath(Some("{VERSION}/test_var"));
            assert_eq!(
                media(&db, &env),
                normpath(&abspath(&format!(
                    "{tmpdirname}/utils_file_test/6.0.8/test_var"
                )))
            );
            // Test with $SAGAHOME environment variable not set
            db.set_mediapath(Some("{GRAMPSHOME}/test_var"));
            assert_eq!(
                media(&db, &env),
                normpath(&abspath(&format!("{user_home}/test_var")))
            );
            // Test with $SAGAHOME environment variable set (USER_HOME keeps its value, as const.py read it at startup)
            let mut env2 = env.clone();
            env2.vars
                .insert("SAGAHOME".to_owned(), "/this/is/a/test".to_owned());
            assert_eq!(media(&db, &env2), "/this/is/a/test/test_var");
        }
    }
}
