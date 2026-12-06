use std::path::PathBuf;

use anyhow::{Result, bail};

use crate::common::paths;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub signature: String,
    pub packed_size: u64,
    pub size: u64,
}

impl Package {
    pub fn download_path(&self) -> PathBuf {
        paths::downloads().join(&self.signature)
    }
}

pub fn parse_package_manifest(data: &str) -> Result<Vec<Package>> {
    let mut lines = data.lines();

    let version = lines.next();
    if version != Some("v0") {
        bail!(
            "Unexpected package manifest version: {} (expected v0!)",
            version.unwrap_or("")
        );
    }

    let mut packages = Vec::new();
    while let (Some(name), Some(signature), Some(packed), Some(size)) =
        (lines.next(), lines.next(), lines.next(), lines.next())
    {
        if name.is_empty() || signature.is_empty() || packed.is_empty() || size.is_empty() {
            break;
        }
        if name == "RobloxPlayerLauncher.exe" {
            break;
        }
        packages.push(Package {
            name: name.to_string(),
            signature: signature.to_string(),
            packed_size: packed.trim().parse()?,
            size: size.trim().parse()?,
        });
    }
    Ok(packages)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "v0\nRobloxApp.zip\nabc123\n100\n200\nshaders.zip\ndef456\n10\n20\n";

    #[test]
    fn parses_entries() {
        let p = parse_package_manifest(SAMPLE).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].name, "RobloxApp.zip");
        assert_eq!(p[0].signature, "abc123");
        assert_eq!(p[0].packed_size, 100);
        assert_eq!(p[1].size, 20);
    }

    #[test]
    fn rejects_unknown_version() {
        assert!(parse_package_manifest("v1\n").is_err());
    }

    #[test]
    fn stops_at_launcher() {
        let data = "v0\nA.zip\na\n1\n2\nRobloxPlayerLauncher.exe\nb\n1\n2\nC.zip\nc\n1\n2\n";
        let p = parse_package_manifest(data).unwrap();
        assert_eq!(p.len(), 1);
    }

    #[test]
    fn handles_crlf() {
        let data = "v0\r\nA.zip\r\na\r\n1\r\n2\r\n";
        let p = parse_package_manifest(data).unwrap();
        assert_eq!(p[0].name, "A.zip");
        assert_eq!(p[0].size, 2);
    }
}
