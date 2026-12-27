//! What the requests share: the TLS settings, and a download with a size limit.

use std::time::Duration;

use saga_calc::tool::recordimage::ImageError;
use ureq::config::ConfigBuilder;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::typestate::AgentScope;

/// The settings of an agent: the system's TLS and root certificates, the longest time to connect and for the whole request, in seconds, and the User-Agent.
pub(crate) fn config(connect: u64, global: u64, user_agent: &str) -> ConfigBuilder<AgentScope> {
    ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_connect(Some(Duration::from_secs(connect)))
        .timeout_global(Some(Duration::from_secs(global)))
        .user_agent(user_agent)
}

/// Why a download failed.
#[derive(Debug)]
pub enum HttpError {
    /// The address is not `http` nor `https`: nothing was asked.
    NotWeb(String),
    /// The request or the reading of its answer failed: no network, a refusal, an answer over the size limit.
    Request(ureq::Error),
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotWeb(url) => write!(f, "{url}: not an http or https address"),
            Self::Request(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for HttpError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NotWeb(_) => None,
            Self::Request(error) => Some(error),
        }
    }
}

impl From<ureq::Error> for HttpError {
    fn from(error: ureq::Error) -> Self {
        Self::Request(error)
    }
}

/// Refuse an address that is not of the web: the addresses come from trees and from answers of other sites, and only `http` and `https` are ever asked for, whatever the library would accept.
fn web_address(url: &str) -> Result<(), HttpError> {
    let scheme = url.split_once("://").map(|(scheme, _)| scheme);
    match scheme {
        Some(scheme)
            if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") =>
        {
            Ok(())
        }
        _ => Err(HttpError::NotWeb(url.to_owned())),
    }
}

/// The body at `url`, `limit` bytes at most.
pub(crate) fn get(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>, HttpError> {
    web_address(url)?;
    let mut response = agent.get(url).call()?;
    Ok(response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()?)
}

/// The body at `url`, `limit` bytes at most, telling a refusal (401, 403) and a request to slow down (429, 503, with the seconds of `Retry-After`) from the other failures.
pub(crate) fn get_image(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>, ImageError> {
    let network = |e: ureq::Error| ImageError::Network(e.to_string());
    web_address(url).map_err(|e| ImageError::Network(e.to_string()))?;
    let mut response = agent
        .get(url)
        .config()
        .http_status_as_error(false)
        .build()
        .call()
        .map_err(network)?;
    match response.status().as_u16() {
        status @ (401 | 403) => return Err(ImageError::Refused(status)),
        429 | 503 => {
            let after = response.headers().get("retry-after");
            return Err(ImageError::SlowDown(
                after.and_then(|v| v.to_str().ok()?.trim().parse().ok()),
            ));
        }
        status @ 400.. => return Err(ImageError::Network(format!("http status: {status}"))),
        _ => {}
    }
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(network)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only addresses of the web are asked for: a file of the computer, or anything else a tree may hold as an address, is refused before any request.
    #[test]
    fn only_web_addresses_are_asked_for() {
        assert!(web_address("https://example.org/a.jpg").is_ok());
        assert!(web_address("HTTP://example.org").is_ok());
        for other in [
            "file:///etc/passwd",
            "ftp://example.org/a",
            "example.org",
            "javascript:1",
            "",
        ] {
            assert!(web_address(other).is_err(), "{other}");
        }
        let agent: ureq::Agent = config(1, 1, "test").build().into();
        assert!(matches!(
            get(&agent, "file:///etc/passwd", 10),
            Err(HttpError::NotWeb(_))
        ));
    }
}
