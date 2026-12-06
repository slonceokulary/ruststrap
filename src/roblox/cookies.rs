use std::sync::RwLock;

use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;
use serde::Deserialize;

use crate::common::app::SETTINGS;
use crate::{common::http, common::paths, roblox::deployment};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CookieState {
    Unknown,
    NotAllowed,
    NotFound,
    Invalid,
    Failed,
    Success,
}

static COOKIE: RwLock<Option<String>> = RwLock::new(None);
static STATE: RwLock<CookieState> = RwLock::new(CookieState::Unknown);

#[derive(Deserialize)]
struct CookieFile {
    #[serde(rename = "CookiesVersion", default)]
    version: String,
    #[serde(rename = "CookiesData")]
    data: String,
}

#[derive(Deserialize, Debug, Clone)]
pub struct UserChannel {
    #[serde(rename = "channelName", default)]
    pub channel: String,
    #[serde(rename = "channelAssignmentType", default)]
    pub assignment_type: Option<i32>,
    #[serde(default)]
    pub token: Option<String>,
}

pub fn state() -> CookieState {
    *STATE.read().unwrap()
}

pub fn loaded() -> bool {
    state() == CookieState::Success
}

fn cookie_path() -> std::path::PathBuf {
    let name = if deployment::is_default_roblox_domain() {
        "RobloxCookies.dat".to_string()
    } else {
        format!("{}_RobloxCookies.dat", deployment::roblox_domain())
    };
    paths::roblox().join("LocalStorage").join(name)
}

#[cfg(windows)]
fn dpapi_unprotect(data: &[u8]) -> Result<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CryptUnprotectData};

    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    unsafe {
        let ok = CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            &mut output,
        );
        if ok == 0 || output.pbData.is_null() {
            bail!("DPAPI couldn't decrypt the cookie file");
        }
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData as _);
        Ok(bytes)
    }
}

#[cfg(not(windows))]
fn dpapi_unprotect(_data: &[u8]) -> Result<Vec<u8>> {
    bail!("DPAPI is Windows-only")
}

pub fn extract_auth_cookie(raw: &str) -> Option<String> {
    regex::Regex::new(r"\t\.ROBLOSECURITY\t(.+?)(;|$)")
        .unwrap()
        .captures(raw)
        .map(|c| c[1].to_string())
}

pub fn load() {
    const IDENT: &str = "CookiesManager::LoadCookies";
    if !SETTINGS.get().allow_cookie_access {
        *STATE.write().unwrap() = CookieState::NotAllowed;
        return;
    }
    if COOKIE.read().unwrap().is_some() {
        return;
    }
    let result = (|| -> Result<CookieState> {
        let path = cookie_path();
        if !path.exists() {
            return Ok(CookieState::NotFound);
        }
        let file: CookieFile = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
        if file.version != "1" {
            log::info!("[{IDENT}] Unknown cookie version: {}", file.version);
        }
        let encrypted = base64::engine::general_purpose::STANDARD.decode(file.data.trim())?;
        let raw = String::from_utf8_lossy(&dpapi_unprotect(&encrypted)?).into_owned();
        let Some(cookie) = extract_auth_cookie(&raw) else {
            return Ok(CookieState::Invalid);
        };
        *COOKIE.write().unwrap() = Some(cookie);

        #[derive(Deserialize)]
        struct Me {
            #[serde(default)]
            id: i64,
        }
        let me: Me = auth_get_json(&deployment::build_api_url(
            "users",
            "v1/users/authenticated",
        ))?;
        Ok(if me.id != 0 {
            CookieState::Success
        } else {
            CookieState::Invalid
        })
    })();

    let state = match result {
        Ok(s) => s,
        Err(e) => {
            log::warn!("[{IDENT}] Failed to load cookie: {e:#}");
            CookieState::Failed
        }
    };
    if state != CookieState::Success {
        *COOKIE.write().unwrap() = None;
    }
    log::info!("[{IDENT}] Cookie state: {state:?}");
    *STATE.write().unwrap() = state;
}

fn auth_get_json<T: serde::de::DeserializeOwned>(url: &str) -> Result<T> {
    let domain = deployment::roblox_domain().to_ascii_lowercase();
    let host = url
        .split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if host != domain && !host.ends_with(&format!(".{domain}")) {
        bail!("refusing to send the Roblox cookie to {host}");
    }
    let cookie = COOKIE
        .read()
        .unwrap()
        .clone()
        .ok_or_else(|| anyhow!("no cookie loaded"))?;
    let value = format!(".ROBLOSECURITY={cookie}");
    http::get_json_with_headers(url, &[("Cookie", value.as_str())])
        .context("authenticated request failed")
}

pub fn user_channel(binary_type: &str) -> Option<UserChannel> {
    if !loaded() {
        return None;
    }
    let url = deployment::build_api_url(
        "clientsettings",
        &format!("v2/user-channel?binaryType={binary_type}"),
    );
    match auth_get_json::<UserChannel>(&url) {
        Ok(c) => Some(c),
        Err(e) => {
            log::warn!("[Deployment::GetUserChannel] Failed to get user channel: {e:#}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::extract_auth_cookie;

    #[test]
    fn finds_auth_cookie() {
        let raw = "#HttpOnly_.roblox.com\tTRUE\t/\tTRUE\t0\t.ROBLOSECURITY\t_|WARNING:abc|_XYZ;\n.roblox.com\tTRUE\t/\tFALSE\t0\tRBXID\tother;";
        assert_eq!(
            extract_auth_cookie(raw).as_deref(),
            Some("_|WARNING:abc|_XYZ")
        );
        assert_eq!(extract_auth_cookie("nothing here"), None);
    }
}
