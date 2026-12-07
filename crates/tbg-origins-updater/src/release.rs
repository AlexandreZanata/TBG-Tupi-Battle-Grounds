//! The official release channel, verified platform assets and bounded streaming downloads.

use super::{Error, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fmt,
    fs::File,
    io::{Read, Write},
    str::FromStr,
    time::Duration,
};

const REPO: &str = "AlexandreZanata/TBG-Tupi-Battle-Grounds";
const MAX_DOWNLOAD: u64 = 2 * 1024 * 1024 * 1024;
type Http = ureq::http::Response<ureq::Body>;

#[derive(Clone, Copy, Debug)]
pub struct Version {
    segments: [u32; 5],
    count: u8,
    text: [u8; 32],
    text_len: u8,
}
impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        (self.segments, self.count) == (other.segments, other.count)
    }
}
impl Eq for Version {}
impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.segments, self.count).cmp(&(other.segments, other.count))
    }
}
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let raw = std::str::from_utf8(&self.text[..usize::from(self.text_len)]).unwrap_or("");
        f.write_str(raw)
    }
}
impl FromStr for Version {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        let bytes = s.as_bytes();
        if bytes.is_empty() || bytes.len() > 32 {
            return Err(Error::InvalidPackage);
        }
        let mut segments = [0u32; 5];
        let mut count = 0usize;
        for raw in s.split('.') {
            if count >= 5 || raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
                return Err(Error::InvalidPackage);
            }
            let value: u32 = raw.parse().map_err(|_| Error::InvalidPackage)?;
            if count < 3 && value.to_string() != raw {
                return Err(Error::InvalidPackage);
            }
            segments[count] = value;
            count += 1;
        }
        if count < 3 {
            return Err(Error::InvalidPackage);
        }
        let mut text = [0u8; 32];
        text[..bytes.len()].copy_from_slice(bytes);
        Ok(Self {
            segments,
            count: count as u8,
            text,
            text_len: bytes.len() as u8,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Platform {
    Linux,
    Windows,
}
impl Platform {
    pub(crate) fn native() -> Result<Self> {
        if !cfg!(target_arch = "x86_64") {
            return Err(Error::Unsupported);
        }
        if cfg!(target_os = "windows") {
            Ok(Self::Windows)
        } else if cfg!(target_os = "linux") {
            Ok(Self::Linux)
        } else {
            Err(Error::Unsupported)
        }
    }
    pub(crate) fn exe(self) -> &'static str {
        match self {
            Self::Linux => "tbg-world-client",
            Self::Windows => "tbg-world-client.exe",
        }
    }
    fn package(self, v: Version) -> String {
        format!(
            "tbg-origins-{v}-{}",
            match self {
                Self::Linux => "linux-x86_64.tar.gz",
                Self::Windows => "windows-x86_64.zip",
            }
        )
    }
}
#[derive(Deserialize)]
struct Entry {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
    state: String,
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: Version,
    pub size: u64,
    pub(crate) digest: String,
    url: String,
    pub(crate) platform: Platform,
}
fn hexdigest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}
fn source(agent: &ureq::Agent, url: &str, kind: &str) -> Result<Http> {
    let mut next = url.to_owned();
    for _ in 0..5 {
        let uri = next
            .parse::<ureq::http::Uri>()
            .map_err(|_| Error::InvalidPackage)?;
        if uri.scheme_str() != Some("https")
            || !matches!(
                uri.authority().map(|a| a.as_str()),
                Some(
                    "api.github.com"
                        | "github.com"
                        | "release-assets.githubusercontent.com"
                        | "objects.githubusercontent.com"
                        | "github-releases.githubusercontent.com"
                )
            )
        {
            return Err(Error::InvalidPackage);
        }
        let response = agent
            .get(&next)
            .header("User-Agent", "TBG-Origins-Desktop-Updater")
            .header("Accept", kind)
            .call()
            .map_err(|_| Error::Offline)?;
        match response.status().as_u16() {
            200 => return Ok(response),
            301 | 302 | 303 | 307 | 308 => {
                next = response
                    .headers()
                    .get("location")
                    .and_then(|h| h.to_str().ok())
                    .ok_or(Error::InvalidPackage)?
                    .to_owned();
            }
            403 | 429 => return Err(Error::RateLimited),
            _ => return Err(Error::Offline),
        }
    }
    Err(Error::InvalidPackage)
}
fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(12)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        .timeout_recv_body(Some(Duration::from_secs(seconds)))
        .timeout_global(Some(Duration::from_secs(900)))
        .build()
        .into()
}
fn identity<'a>(assets: &'a [Asset], name: &str, version: Version) -> Result<&'a Asset> {
    let mut named = assets.iter().filter(|a| a.name == name);
    let a = named.next().ok_or(Error::InvalidPackage)?;
    if named.next().is_some()
        || a.state != "uploaded"
        || a.browser_download_url
            != format!("https://github.com/{REPO}/releases/download/origins-v{version}/{name}")
    {
        return Err(Error::InvalidPackage);
    }
    Ok(a)
}
pub fn latest() -> Result<Release> {
    let http = agent(25);
    read_channel(Platform::native()?, |url, kind| source(&http, url, kind))
}

pub(crate) fn read_channel(
    platform: Platform,
    mut get: impl FnMut(&str, &str) -> Result<Http>,
) -> Result<Release> {
    let mut response = get(
        &format!("https://api.github.com/repos/{REPO}/releases?per_page=100"),
        "application/vnd.github+json",
    )?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(8 << 20)
        .read_to_vec()
        .map_err(|_| Error::Offline)?;
    let entries: Vec<Entry> = serde_json::from_slice(&bytes).map_err(|_| Error::InvalidPackage)?;
    let (version, entry) = entries
        .iter()
        .filter(|e| !e.draft && !e.prerelease)
        .filter_map(|e| {
            Some((
                e.tag_name
                    .strip_prefix("origins-v")?
                    .parse::<Version>()
                    .ok()?,
                e,
            ))
        })
        .max_by_key(|(v, _)| *v)
        .ok_or(Error::InvalidPackage)?;
    let name = platform.package(version);
    let archive = identity(&entry.assets, &name, version)?;
    if archive.size == 0 || archive.size > MAX_DOWNLOAD {
        return Err(Error::InvalidPackage);
    }
    let checksum = identity(&entry.assets, &format!("{name}.sha256"), version)?;
    if checksum.size == 0 || checksum.size > 512 {
        return Err(Error::InvalidPackage);
    }
    let mut sum = get(&checksum.browser_download_url, "application/octet-stream")?;
    let body = sum
        .body_mut()
        .with_config()
        .limit(512)
        .read_to_vec()
        .map_err(|_| Error::InvalidPackage)?;
    if body.len() as u64 != checksum.size {
        return Err(Error::InvalidPackage);
    }
    let (digest, file) = std::str::from_utf8(&body)
        .map_err(|_| Error::InvalidPackage)?
        .trim_end_matches(['\r', '\n'])
        .split_once("  ")
        .ok_or(Error::InvalidPackage)?;
    if !hexdigest(digest)
        || file != name
        || archive
            .digest
            .as_ref()
            .is_some_and(|s| s != &format!("sha256:{digest}"))
    {
        return Err(Error::InvalidPackage);
    }
    Ok(Release {
        version,
        size: archive.size,
        digest: digest.into(),
        url: archive.browser_download_url.clone(),
        platform,
    })
}
impl Release {
    pub(crate) fn fetch(&self, out: &mut File, progress: impl Fn(u64)) -> Result<()> {
        let mut response = source(&agent(900), &self.url, "application/octet-stream")?;
        verify_stream(
            &mut response.body_mut().as_reader(),
            out,
            self.size,
            &self.digest,
            progress,
        )
    }
}
pub(crate) fn verify_stream(
    r: &mut impl Read,
    w: &mut impl Write,
    size: u64,
    digest: &str,
    progress: impl Fn(u64),
) -> Result<()> {
    let mut sha = Sha256::new();
    let mut buf = [0u8; 65536];
    let mut count = 0;
    loop {
        let n = r.read(&mut buf).map_err(|_| Error::Offline)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        if count > size {
            return Err(Error::InvalidPackage);
        }
        w.write_all(&buf[..n])?;
        sha.update(&buf[..n]);
        progress(count);
    }
    if count != size || format!("{:x}", sha.finalize()) != digest {
        return Err(Error::InvalidPackage);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn fixture_release(platform: Platform, version: Version, data: &[u8]) -> Release {
    Release {
        version,
        size: data.len() as u64,
        digest: format!("{:x}", Sha256::digest(data)),
        url: String::new(),
        platform,
    }
}

#[cfg(test)]
mod version_tests {
    use super::Version;

    #[test]
    fn parses_three_to_five_part_versions_in_order() {
        let v093: Version = "0.9.3".parse().unwrap();
        let v0931: Version = "0.9.3.1".parse().unwrap();
        let v093101: Version = "0.9.3.1.01".parse().unwrap();
        let v0932: Version = "0.9.3.2".parse().unwrap();
        let v094: Version = "0.9.4".parse().unwrap();
        assert_eq!(v093.to_string(), "0.9.3");
        assert_eq!(v0931.to_string(), "0.9.3.1");
        assert_eq!(v093101.to_string(), "0.9.3.1.01");
        assert!(v093 < v0931 && v0931 < v093101 && v093101 < v0932 && v0932 < v094);
        assert!("0.9".parse::<Version>().is_err());
        assert!("0.9.3.1.2.3".parse::<Version>().is_err());
    }
}
