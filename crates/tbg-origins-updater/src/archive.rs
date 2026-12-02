//! Extract only regular client files into a private directory and reproduce the trusted inner manifest.

use super::{Error, Result, Version, release::Platform};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};

const EXPANDED: u64 = 4 * 1024 * 1024 * 1024;
pub(crate) fn safe(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 1024
        && name.split('/').all(|part| {
            let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
            let reserved = matches!(
                stem.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            ) || (stem
                .strip_prefix("COM")
                .or_else(|| stem.strip_prefix("LPT"))
                .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit()));
            !part.is_empty()
                && part.len() <= 200
                && part != "."
                && part != ".."
                && !part.ends_with([' ', '.'])
                && !reserved
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b" ._-()".contains(&c))
        })
}
pub(crate) fn selected(p: Platform, name: &str) -> bool {
    name.starts_with("assets/")
        || matches!(name, "VERSION" | "RELEASE")
        || match p {
            Platform::Linux => matches!(
                name,
                "bin/tbg-world-client"
                    | "SHA256SUMS"
                    | "install.sh"
                    | "share/tbg-origins.desktop"
                    | "share/tbg-origins.png"
                    | "share/tbg-origins-credential"
                    | "share/retire-version.py"
            ),
            Platform::Windows => matches!(
                name,
                "bin/tbg-world-client.exe"
                    | "SHA256SUMS.txt"
                    | "README.txt"
                    | "Play TBG Origins.bat"
            ),
        }
}
struct Sink<'a> {
    out: &'a Path,
    platform: Platform,
    version: Version,
    root: Option<String>,
    names: BTreeSet<String>,
    hashes: BTreeMap<String, String>,
    bytes: u64,
}
impl Sink<'_> {
    fn entry(&mut self, raw: &str, dir: bool, size: u64, r: &mut impl Read) -> Result<()> {
        let raw = raw
            .trim_end_matches('/')
            .strip_prefix("./")
            .unwrap_or(raw.trim_end_matches('/'));
        if !safe(raw) || self.names.len() >= 32768 || !self.names.insert(raw.to_ascii_lowercase()) {
            return Err(Error::InvalidPackage);
        }
        let (root, name) = raw.split_once('/').unwrap_or((raw, ""));
        if self
            .root
            .as_deref()
            .is_some_and(|previous| previous != root)
        {
            return Err(Error::InvalidPackage);
        }
        self.root.get_or_insert_with(|| root.into());
        self.bytes = self
            .bytes
            .checked_add(size)
            .filter(|n| *n <= EXPANDED)
            .ok_or(Error::InvalidPackage)?;
        if dir {
            return Ok(());
        }
        if name.is_empty() || size > 512 << 20 {
            return Err(Error::InvalidPackage);
        }
        if !selected(self.platform, name) {
            return Ok(());
        }
        if matches!(name, "SHA256SUMS" | "SHA256SUMS.txt") && size > 8 << 20 {
            return Err(Error::InvalidPackage);
        }
        if matches!(name, "VERSION" | "RELEASE") && size > 1024 {
            return Err(Error::InvalidPackage);
        }
        let dest = self.out.join(name);
        fs::create_dir_all(dest.parent().ok_or(Error::InvalidPackage)?)?;
        let mut file = File::options().write(true).create_new(true).open(dest)?;
        let mut sha = Sha256::new();
        let mut buf = [0u8; 65536];
        let mut total = 0;
        loop {
            let n = r.read(&mut buf).map_err(|_| Error::InvalidPackage)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > size {
                return Err(Error::InvalidPackage);
            }
            file.write_all(&buf[..n])?;
            sha.update(&buf[..n]);
        }
        file.sync_all()?;
        if total != size {
            return Err(Error::InvalidPackage);
        }
        if name != "SHA256SUMS" && name != "SHA256SUMS.txt" {
            self.hashes
                .insert(name.into(), format!("{:x}", sha.finalize()));
        }
        #[cfg(unix)]
        if matches!(
            name,
            "bin/tbg-world-client" | "install.sh" | "share/tbg-origins-credential"
        ) {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o755))?;
        }
        Ok(())
    }
    fn finish(mut self) -> Result<(String, bool)> {
        let names = match self.platform {
            Platform::Linux => "SHA256SUMS",
            Platform::Windows => "SHA256SUMS.txt",
        };
        let text = fs::read_to_string(self.out.join(names)).map_err(|_| Error::InvalidPackage)?;
        let mut verified = BTreeMap::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let (hash, name) = line.split_once("  ").ok_or(Error::InvalidPackage)?;
            let name = name.strip_prefix("./").unwrap_or(name);
            if !safe(name) || hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err(Error::InvalidPackage);
            }
            if selected(self.platform, name)
                && verified
                    .insert(name.to_string(), hash.to_ascii_lowercase())
                    .is_some()
            {
                return Err(Error::InvalidPackage);
            }
        }
        if verified != self.hashes
            || !verified.contains_key("assets/registry.json")
            || !verified.contains_key(&format!("bin/{}", self.platform.exe()))
        {
            return Err(Error::InvalidPackage);
        }
        let version =
            fs::read_to_string(self.out.join("VERSION")).map_err(|_| Error::InvalidPackage)?;
        let version = version.trim_start_matches('\u{feff}');
        let id = version
            .lines()
            .find_map(|l| l.strip_prefix("version "))
            .ok_or(Error::InvalidPackage)?;
        let source = version
            .lines()
            .find_map(|l| l.strip_prefix("source "))
            .ok_or(Error::InvalidPackage)?;
        if !matches!(source.len(), 40 | 64) || !source.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(Error::InvalidPackage);
        }
        let expected = match self.platform {
            Platform::Windows if id == self.version.to_string() => {
                format!("tbg-origins-{id}-windows-x86_64")
            }
            Platform::Linux
                if id.len() >= 7 && id.len() <= source.len() && source.starts_with(id) =>
            {
                format!("tbg-origins-linux-beta-{id}")
            }
            _ => return Err(Error::InvalidPackage),
        };
        if self.root.as_deref() != Some(&expected) {
            return Err(Error::InvalidPackage);
        }
        let marker = self.out.join("RELEASE");
        let supports_receipt = marker.exists();
        if supports_receipt {
            if fs::read_to_string(marker)?.trim() != self.version.to_string() {
                return Err(Error::InvalidPackage);
            }
        } else {
            let value = format!("{}\n", self.version);
            fs::write(marker, &value)?;
            self.hashes
                .insert("RELEASE".into(), format!("{:x}", Sha256::digest(value)));
        }
        // Previously published complete packages may include development servers and launchers.
        // The installed manifest describes exactly the online payload which was extracted.
        let prefix = if self.platform == Platform::Linux {
            "./"
        } else {
            ""
        };
        let mut manifest = File::create(self.out.join(names))?;
        for (name, hash) in self.hashes {
            writeln!(manifest, "{hash}  {prefix}{name}")?;
        }
        manifest.sync_all()?;
        Ok((id.to_owned(), supports_receipt))
    }
}
pub(crate) fn unpack(
    file: File,
    out: &Path,
    platform: Platform,
    version: Version,
) -> Result<(String, bool)> {
    let mut sink = Sink {
        out,
        platform,
        version,
        root: None,
        names: Default::default(),
        hashes: Default::default(),
        bytes: 0,
    };
    match platform {
        Platform::Linux => {
            let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
            for entry in tar.entries().map_err(|_| Error::InvalidPackage)? {
                let mut entry = entry.map_err(|_| Error::InvalidPackage)?;
                let k = entry.header().entry_type();
                if !k.is_dir() && !k.is_file() {
                    return Err(Error::InvalidPackage);
                }
                let raw = String::from_utf8(entry.path_bytes().into_owned())
                    .map_err(|_| Error::InvalidPackage)?;
                sink.entry(&raw, k.is_dir(), entry.size(), &mut entry)?;
            }
        }
        Platform::Windows => {
            let mut zip = zip::ZipArchive::new(file).map_err(|_| Error::InvalidPackage)?;
            if zip.len() > 32768 {
                return Err(Error::InvalidPackage);
            }
            for i in 0..zip.len() {
                let mut e = zip.by_index(i).map_err(|_| Error::InvalidPackage)?;
                if e.is_symlink()
                    || e.unix_mode()
                        .is_some_and(|m| !matches!(m & 0o170000, 0 | 0o040000 | 0o100000))
                {
                    return Err(Error::InvalidPackage);
                }
                let name = e
                    .name()
                    .map_err(|_| Error::InvalidPackage)?
                    .replace('\\', "/");
                sink.entry(&name, e.is_dir(), e.size(), &mut e)?;
            }
        }
    }
    sink.finish()
}
