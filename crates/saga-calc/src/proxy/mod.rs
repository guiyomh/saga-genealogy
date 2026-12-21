//! Port of gramps/gen/proxy/: the proxies, read-only databases that stand in for another and hide or change some of its objects.

pub mod cache;
pub mod filter;
pub mod living;
pub mod private;
pub mod proxybase;
pub mod referencedbyselection;

pub use cache::CacheProxyDb;
pub use filter::FilterProxyDb;
pub use living::LivingProxyDb;
pub use private::PrivateProxyDb;
pub use proxybase::{ProxyDbBase, basedb};
pub use referencedbyselection::ReferencedBySelectionProxyDb;
