use std::sync::LazyLock;
use std::time::Duration;

use serde::de::DeserializeOwned;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::common::app;

fn build(global_timeout: Option<Duration>) -> Agent {
    Agent::config_builder()
        .user_agent(app::user_agent())
        .timeout_global(global_timeout)
        .timeout_connect(Some(Duration::from_secs(15)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

pub static AGENT: LazyLock<Agent> = LazyLock::new(|| build(Some(Duration::from_secs(30))));

pub static DOWNLOAD_AGENT: LazyLock<Agent> = LazyLock::new(|| build(None));

pub type HttpResult<T> = Result<T, ureq::Error>;

pub fn get_string(url: &str) -> HttpResult<String> {
    AGENT
        .get(url)
        .call()?
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_string()
}

pub fn get_json<T: DeserializeOwned>(url: &str) -> HttpResult<T> {
    AGENT.get(url).call()?.body_mut().read_json()
}

pub fn get_json_with_headers<T: DeserializeOwned>(
    url: &str,
    headers: &[(&str, &str)],
) -> HttpResult<T> {
    let mut req = AGENT.get(url);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    req.call()?.body_mut().read_json()
}

pub fn status_of(err: &ureq::Error) -> Option<u16> {
    match err {
        ureq::Error::StatusCode(code) => Some(*code),
        _ => None,
    }
}
