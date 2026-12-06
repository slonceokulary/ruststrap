use std::collections::HashMap;
use std::sync::mpsc;
use std::sync::{LazyLock, Mutex, RwLock};
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use serde::Deserialize;

use crate::common::app::SETTINGS;
use crate::{common::http, roblox::distribution};

pub const DEFAULT_ROBLOX_DOMAIN: &str = "roblox.com";
pub const DEFAULT_CHANNEL: &str = "production";

const VERSION_STUDIO_HASH: &str = "version-012732894899482c";

const BAD_CHANNEL_CODES: [u16; 3] = [401, 403, 404];

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ClientVersion {
    #[serde(rename = "version")]
    pub version: String,
    #[serde(rename = "clientVersionUpload")]
    pub version_guid: String,
    #[serde(skip)]
    pub is_behind_default_channel: bool,
}

#[derive(Debug)]
pub struct InvalidChannelError(pub u16);

impl std::fmt::Display for InvalidChannelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "channel request failed with HTTP {}", self.0)
    }
}

impl std::error::Error for InvalidChannelError {}

pub struct Deployment {
    pub binary_type: RwLock<String>,
    pub channel_token: RwLock<String>,
    cdn_url: RwLock<Option<String>>,
    cache: Mutex<HashMap<String, ClientVersion>>,
}

pub static DEPLOYMENT: LazyLock<Deployment> = LazyLock::new(|| Deployment {
    binary_type: RwLock::new("WindowsPlayer".into()),
    channel_token: RwLock::new(String::new()),
    cdn_url: RwLock::new(None),
    cache: Mutex::new(HashMap::new()),
});

pub fn channel() -> String {
    SETTINGS.get().channel.clone()
}

pub fn set_channel(channel: &str) {
    SETTINGS.write().channel = channel.to_string();
    SETTINGS.save();
}

pub fn roblox_domain() -> String {
    SETTINGS.get().roblox_domain.clone()
}

pub fn is_default_channel_name(channel: &str) -> bool {
    channel.eq_ignore_ascii_case(DEFAULT_CHANNEL) || channel.eq_ignore_ascii_case("live")
}

pub fn is_default_channel() -> bool {
    is_default_channel_name(&channel())
}

pub fn is_default_roblox_domain() -> bool {
    roblox_domain().eq_ignore_ascii_case(DEFAULT_ROBLOX_DOMAIN)
}

pub fn build_api_url(service: &str, path: &str) -> String {
    format!("https://{service}.{}/{path}", roblox_domain())
}

impl Deployment {
    pub fn cdn_url(&self) -> Option<String> {
        self.cdn_url.read().unwrap().clone()
    }

    pub fn initialize_connectivity(&self) -> Result<()> {
        if self.cdn_url().is_some() {
            return Ok(());
        }

        log::info!("[Deployment::InitializeConnectivity] Testing connectivity...");

        let mirrors = distribution::current().cdn_urls();
        let (tx, rx) = mpsc::channel::<Result<String>>();
        let cancelled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));

        for &(url, priority) in mirrors {
            let tx = tx.clone();
            let cancelled = cancelled.clone();
            std::thread::spawn(move || {
                for _ in 0..(priority * 10) {
                    if cancelled.load(std::sync::atomic::Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                log::info!("[Deployment::TestConnection<{url}>] Connecting...");
                let result = http::get_string(&format!("{url}/versionStudio"))
                    .map_err(anyhow::Error::from)
                    .and_then(|body| {
                        if body == VERSION_STUDIO_HASH {
                            Ok(url.to_string())
                        } else {
                            Err(anyhow!(
                                "versionStudio response does not match (expected \"{VERSION_STUDIO_HASH}\", got \"{body}\")"
                            ))
                        }
                    });
                let _ = tx.send(result);
            });
        }
        drop(tx);

        let mut first_error = None;
        for result in rx.iter().take(mirrors.len()) {
            match result {
                Ok(url) => {
                    cancelled.store(true, std::sync::atomic::Ordering::Relaxed);
                    log::info!(
                        "[Deployment::InitializeConnectivity] Got {url} as the optimal base URL"
                    );
                    *self.cdn_url.write().unwrap() = Some(url);
                    return Ok(());
                }
                Err(e) => {
                    log::warn!("[Deployment::InitializeConnectivity] {e:#}");
                    first_error.get_or_insert(e);
                }
            }
        }

        Err(first_error.unwrap_or_else(|| anyhow!("All connection attempts timed out.")))
    }

    pub fn get_location(&self, resource: &str) -> String {
        let mut location = self
            .cdn_url()
            .unwrap_or_else(|| "https://setup.rbxcdn.com".into());
        if !is_default_channel() {
            location.push_str("/channel/common");
        }
        location.push_str(resource);
        location
    }

    pub fn get_info(
        &self,
        channel: Option<&str>,
        behind_production_check: bool,
    ) -> Result<ClientVersion> {
        let channel = channel.map(str::to_string).unwrap_or_else(self::channel);
        let is_default = channel.eq_ignore_ascii_case(DEFAULT_CHANNEL);
        let binary_type = self.binary_type.read().unwrap().clone();
        let cache_key = format!("{channel}-{binary_type}");

        log::info!("[Deployment::GetInfo] Getting deploy info for channel {channel}");

        if let Some(cached) = self.cache.lock().unwrap().get(&cache_key) {
            log::info!("[Deployment::GetInfo] Deploy information is cached");
            return Ok(cached.clone());
        }

        let mut path = format!("v2/client-version/{binary_type}");
        if !is_default {
            path.push_str(&format!("/channel/{channel}"));
        }

        let token = self.channel_token.read().unwrap().clone();
        let headers: Vec<(&str, &str)> = if token.is_empty() {
            vec![]
        } else {
            vec![("Roblox-Channel-Token", token.as_str())]
        };

        let fetch = |service: &str| -> Result<ClientVersion> {
            match http::get_json_with_headers::<ClientVersion>(
                &build_api_url(service, &path),
                &headers,
            ) {
                Ok(v) => Ok(v),
                Err(e) => match http::status_of(&e) {
                    Some(code) if !is_default && BAD_CHANNEL_CODES.contains(&code) => {
                        Err(InvalidChannelError(code).into())
                    }
                    _ => Err(e.into()),
                },
            }
        };

        let mut client_version = match fetch("clientsettingscdn") {
            Ok(v) => v,
            Err(e) if e.is::<InvalidChannelError>() => return Err(e),
            Err(e) => {
                log::warn!(
                    "[Deployment::GetInfo] clientsettingscdn failed ({e:#}), falling back to clientsettings"
                );
                fetch("clientsettings")?
            }
        };

        if !is_default && behind_production_check {
            let default_version = self.get_info(Some(DEFAULT_CHANNEL), false)?;
            client_version.is_behind_default_channel = crate::common::utilities::compare_versions(
                &client_version.version,
                &default_version.version,
            ) == std::cmp::Ordering::Less;
        }

        self.cache
            .lock()
            .unwrap()
            .insert(cache_key, client_version.clone());
        Ok(client_version)
    }

    pub fn get_package_manifest(&self, cdn_extension: &str, version_guid: &str) -> Result<String> {
        let url = self.get_location(&format!(
            "{cdn_extension}/{version_guid}-rbxPkgManifest.txt"
        ));
        http::get_string(&url).with_context(|| format!("fetching {url}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn live_deployment_and_manifest() {
        DEPLOYMENT.initialize_connectivity().expect("connectivity");
        let info = DEPLOYMENT
            .get_info(Some(DEFAULT_CHANNEL), false)
            .expect("client version");
        assert!(
            info.version_guid.starts_with("version-"),
            "{}",
            info.version_guid
        );
        let manifest = DEPLOYMENT
            .get_package_manifest("", &info.version_guid)
            .expect("manifest");
        let packages = crate::roblox::manifest::parse_package_manifest(&manifest).expect("parse");
        assert!(packages.iter().any(|p| p.name == "RobloxApp.zip"));
        let maps = crate::roblox::remote_data::PackageMaps::default().for_binary(false);
        let unmapped: Vec<_> = packages
            .iter()
            .filter(|p| !maps.contains_key(&p.name))
            .map(|p| p.name.clone())
            .collect();
        println!(
            "version {} ({}), {} packages, unmapped: {unmapped:?}",
            info.version,
            info.version_guid,
            packages.len()
        );
    }
}
