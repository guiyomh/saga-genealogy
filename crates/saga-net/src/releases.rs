//! The versions of Saga that are out, asked of GitHub: a Saga addition (`port/notes.md`, M9). Reading the answer is `saga_calc::releases`.
//!
//! The request says "Saga" and its version, nothing of the user or of a tree; GitHub sees the address of the computer, as for any page.

use saga_calc::releases::{self, ReadError, Release};

use crate::http::{self, HttpError};

/// The list, pre-releases included: `releases/latest` leaves them out, and Saga's versions are some.
const LIST: &str = "https://api.github.com/repos/guiyomh/saga-genealogy/releases?per_page=30";
/// The largest answer read, in bytes: thirty versions with their notes are far below.
const MAX_BYTES: u64 = 4_000_000;

/// Why the versions are not known.
#[derive(Debug)]
pub enum ReleasesError {
    /// GitHub did not answer, or refused.
    Http(HttpError),
    /// Its answer is not a list of versions.
    Unreadable(ReadError),
}

impl std::fmt::Display for ReleasesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Http(error) => error.fmt(f),
            Self::Unreadable(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ReleasesError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Http(error) => Some(error),
            Self::Unreadable(error) => Some(error),
        }
    }
}

impl From<HttpError> for ReleasesError {
    fn from(error: HttpError) -> Self {
        Self::Http(error)
    }
}

impl From<ReadError> for ReleasesError {
    fn from(error: ReadError) -> Self {
        Self::Unreadable(error)
    }
}

/// The versions that are out, the newest first. Blocking: run it on a background thread.
pub fn fetch() -> Result<Vec<Release>, ReleasesError> {
    fetch_from(LIST)
}

/// [`fetch`] from another address: a test's server.
pub fn fetch_from(url: &str) -> Result<Vec<Release>, ReleasesError> {
    let agent = http::config(10, 20, concat!("Saga/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent();
    Ok(releases::read(&http::get(&agent, url, MAX_BYTES)?)?)
}
