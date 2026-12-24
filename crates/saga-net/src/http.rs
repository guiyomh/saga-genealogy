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

/// The body at `url`, `limit` bytes at most.
pub(crate) fn get(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|e| e.to_string())
}

/// The body at `url`, `limit` bytes at most, telling a refusal (401, 403) and a request to slow down (429, 503, with the seconds of `Retry-After`) from the other failures.
pub(crate) fn get_image(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>, ImageError> {
    let network = |e: ureq::Error| ImageError::Network(e.to_string());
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
