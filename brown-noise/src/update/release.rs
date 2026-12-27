use std::fmt;

use serde::Deserialize;

const TAG_PREFIX: &str = "brown-noise-v";
const HASH_PREFIX: &str = "sha256:";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub url: String,
    pub sha256: [u8; 32],
}

#[derive(Deserialize)]
struct Published {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|part| part.parse().ok());
        let version = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some(Self(version))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

impl Release {
    fn of(published: Published) -> Option<Self> {
        if published.draft || published.prerelease {
            return None;
        }
        let version = Version::parse(published.tag_name.strip_prefix(TAG_PREFIX)?)?;
        let name = package_name(version);
        let package = published.assets.into_iter().find(|asset| asset.name == name)?;
        let sha256 = bytes_from_hex(package.digest?.strip_prefix(HASH_PREFIX)?)?;
        Some(Self { version, url: package.browser_download_url, sha256 })
    }

    pub fn package_name(&self) -> String {
        package_name(self.version)
    }
}

pub fn newest(answer: &[u8]) -> serde_json::Result<Option<Release>> {
    let published: Vec<Published> = serde_json::from_slice(answer)?;
    Ok(published.into_iter().filter_map(Release::of).max_by_key(|release| release.version))
}

pub fn package_name(version: Version) -> String {
    if cfg!(windows) {
        format!("brown-noise-{version}-installer.exe")
    } else {
        format!("brown-noise-{version}-linux.tar.gz")
    }
}

fn bytes_from_hex(text: &str) -> Option<[u8; 32]> {
    let mut bytes = [0; 32];
    if text.len() != 2 * bytes.len() || !text.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * index..2 * index + 2], 16).ok()?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn published(tag: &str, package: &str, digest: &str, is_draft: bool) -> String {
        format!(
            r#"{{"tag_name": "{tag}", "draft": {is_draft}, "prerelease": false, "assets": [
                {{"name": "notes.txt", "browser_download_url": "x", "digest": null}},
                {{"name": "{package}", "browser_download_url": "http://{tag}", "digest": {digest}}}
            ]}}"#
        )
    }

    fn digest() -> String {
        format!("\"sha256:{}\"", "0f".repeat(32))
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(version("0.10.0") > version("0.9.9"));
        assert!(version("1.0.0") > version("0.99.99"));
        assert_eq!(version("0.3.1").to_string(), "0.3.1");
        for wrong in ["", "1", "1.2", "1.2.3.4", "1.2.3-beta", "v1.2.3", "1..3"] {
            assert_eq!(Version::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn picks_the_newest_release_of_this_widget() {
        let release = |tag: &str, number: &str, is_draft| {
            published(tag, &package_name(version(number)), &digest(), is_draft)
        };
        let answer = [
            release("clock-v9.0.0", "9.0.0", false),
            release("brown-noise-v0.9.0", "0.9.0", false),
            release("brown-noise-v0.10.0", "0.10.0", false),
            release("brown-noise-v0.11.0", "0.11.0", true),
        ];
        let newest = newest(format!("[{}]", answer.join(",")).as_bytes()).unwrap().unwrap();
        assert_eq!(newest.version, version("0.10.0"));
        assert_eq!(newest.url, "http://brown-noise-v0.10.0");
        assert_eq!(newest.sha256, [0x0f; 32]);
    }

    #[test]
    fn a_release_without_a_checkable_package_is_skipped() {
        let package = package_name(version("0.3.0"));
        for (name, digest) in [
            ("brown-noise-0.3.0-portable.zip", &*digest()),
            (&package, "null"),
            (&package, "\"sha256:0f\""),
            (&package, "\"md5:0f\""),
        ] {
            let answer = format!("[{}]", published("brown-noise-v0.3.0", name, digest, false));
            assert_eq!(newest(answer.as_bytes()).unwrap(), None, "{answer}");
        }
        assert_eq!(newest(b"[]").unwrap(), None);
        assert!(newest(b"<html>").is_err());
    }
}
