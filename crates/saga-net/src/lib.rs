//! Everything Saga asks of the network: the only crate that makes requests, and that answers those of another Saga (`docs/architecture.md`).
//!
//! All of it is Saga's own: Gramps fetches none of this. Each module serves one feature, with its address, User-Agent, delays and limits; reading the answers is the work of `saga-calc`, and keeping the files that of the caller, except for [`wikidata`], which keeps its answers in its cache. Every function blocks: call it on a background thread, and only for what the user asked to see or do. No test reaches a server other than its own, on the loopback address.

// Outside tests, what cannot fail says why with `expect`, and what can fail returns its error.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![forbid(unsafe_code)]

pub mod assistant;
pub mod browser;
pub mod history;
mod http;
pub use http::HttpError;
pub mod large_file;
pub mod osm_tiles;
pub mod recordimage;
pub mod releases;
pub mod remote_media;
pub mod secret_file;
pub mod share;
pub mod wikidata;
