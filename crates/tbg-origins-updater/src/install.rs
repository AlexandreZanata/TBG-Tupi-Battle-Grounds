//! Install under the user's existing package root. The original Windows executable remains a stable entry point.

use super::{Error, Release, Result, Version, archive, release::Platform};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::{Builder, TempDir};

const SLOTS: &str = ".origins-versions";
const ACTIVE: &str = ".origins-active";
#[path = "restart.rs"]
mod restart;

#[derive(Clone)]
pub struct Installation {
    dir: PathBuf,
    base: PathBuf,
    managed: bool,
    platform: Platform,
    pub version: Version,
    pub candidate: bool,
}
pub struct Prepared {
    install: Installation,
    staging: TempDir,
    lock: File,
    slot: String,
    exe_digest: String,
    supports_receipt: bool,
    pub version: Version,
}
fn proper_file(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(m) => Ok(m.is_file() && !m.is_symlink()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
fn small(path: &Path) -> Result<String> {
    if !proper_file(path)? {
        return Err(Error::Unsupported);
    }
    let mut s = String::new();
    File::open(path)?.take(1025).read_to_string(&mut s)?;
    if s.len() > 1024 {
        return Err(Error::InvalidPackage);
    }
    Ok(s.trim_start_matches('\u{feff}').trim().into())
}
fn package_version(dir: &Path) -> Result<Version> {
    if proper_file(&dir.join("RELEASE"))? {
        return small(&dir.join("RELEASE"))?.parse();
    }
    small(&dir.join("VERSION"))?
        .lines()
        .find_map(|l| l.strip_prefix("version ").and_then(|v| v.parse().ok()))
        .ok_or(Error::Unsupported)
}
fn short_sha(s: &str) -> bool {
    (7..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn private_dir(dir: &Path) -> Result<()> {
    if !dir.exists() {
        fs::create_dir(dir)?
    }
    if dir.symlink_metadata()?.file_type().is_symlink() || !dir.is_dir() {
        return Err(Error::Storage);
    }
    Ok(())
}
fn discard_abandoned_staging(slots: &Path) -> Result<()> {
    for item in fs::read_dir(slots)? {
        let item = item?;
        if item.file_type()?.is_dir()
            && item
                .file_name()
                .to_string_lossy()
                .starts_with(".origins-update-")
            && small(&item.path().join(".stage-owner")).as_deref()
                == Ok("Origins updater staging v1")
        {
            fs::remove_dir_all(item.path())?;
        }
    }
    Ok(())
}
fn durable(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    let _ = dir;
    Ok(())
}
impl Installation {
    pub fn accepts(&self, stable: Version) -> bool {
        stable > self.version || (self.candidate && stable == self.version)
    }

    pub fn detect() -> Result<Self> {
        Self::from_exe(&env::current_exe()?, Platform::native()?)
    }
    fn from_exe(exe: &Path, platform: Platform) -> Result<Self> {
        let exe = exe.canonicalize()?;
        let bin = exe.parent().ok_or(Error::Unsupported)?;
        if exe.file_name().and_then(|s| s.to_str()) != Some(platform.exe())
            || bin.file_name().and_then(|s| s.to_str()) != Some("bin")
        {
            return Err(Error::Unsupported);
        }
        let dir = bin.parent().ok_or(Error::Unsupported)?.to_owned();
        let parent = dir.parent().ok_or(Error::Unsupported)?;
        let ancestor = parent.parent().ok_or(Error::Unsupported)?;
        if !proper_file(&dir.join("assets/registry.json"))? || !proper_file(&dir.join("VERSION"))? {
            return Err(Error::Unsupported);
        }
        let version = package_version(&dir)?;
        let candidate = small(&dir.join("VERSION"))?
            .lines()
            .any(|line| line == "channel candidate");
        let managed = platform == Platform::Linux
            && parent.file_name().and_then(|s| s.to_str()) == Some("versions")
            && ancestor.join("current").is_symlink();
        let base = if managed || parent.file_name().and_then(|s| s.to_str()) == Some(SLOTS) {
            ancestor.to_owned()
        } else {
            dir.clone()
        };
        Ok(Self {
            dir,
            base,
            managed,
            version,
            candidate,
            platform,
        })
    }
    fn slots(&self) -> PathBuf {
        self.base
            .join(if self.managed { "versions" } else { SLOTS })
    }
    fn active(&self) -> Result<PathBuf> {
        if self.managed {
            return self.base.join("current").canonicalize().map_err(Into::into);
        }
        let path = self.base.join(ACTIVE);
        if !path.exists() {
            return Ok(self.base.clone());
        }
        let v = small(&path)?.parse::<Version>()?;
        let dir = self.slots().join(v.to_string());
        if dir.canonicalize()? != dir
            || package_version(&dir)? != v
            || !proper_file(&dir.join("bin").join(self.platform.exe()))?
        {
            return Err(Error::Changed);
        }
        Ok(dir)
    }
    fn locking(&self) -> Result<File> {
        let path = self.base.join(if self.managed {
            "install.lock"
        } else {
            ".origins-update.lock"
        });
        if path.exists() && !proper_file(&path)? {
            return Err(Error::Storage);
        }
        Ok(File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .read(true)
            .open(path)?)
    }
    pub fn prepare(&self, r: &Release, progress: impl Fn(u64)) -> Result<Prepared> {
        self.stage(r, |f| r.fetch(f, progress))
    }
    fn stage(&self, r: &Release, fetch: impl FnOnce(&mut File) -> Result<()>) -> Result<Prepared> {
        if r.platform != self.platform || !self.accepts(r.version) {
            return Err(Error::InvalidPackage);
        }
        let lock = self.locking()?;
        lock.try_lock().map_err(|_| Error::Busy)?;
        if self.active()? != self.dir {
            return Err(Error::Changed);
        }
        let slots = self.slots();
        private_dir(&slots)?;
        discard_abandoned_staging(&slots)?;
        let staging = Builder::new()
            .prefix(".origins-update-")
            .tempdir_in(&slots)?;
        fs::write(
            staging.path().join(".stage-owner"),
            b"Origins updater staging v1",
        )?;
        let archive = staging.path().join("archive.part");
        let mut file = File::create_new(&archive)?;
        fetch(&mut file)?;
        file.sync_all()?;
        drop(file);
        let folder = staging.path().join("payload");
        fs::create_dir(&folder)?;
        let (id, supports_receipt) =
            archive::unpack(File::open(&archive)?, &folder, self.platform, r.version)?;
        let exe_digest = digest(&folder.join("bin").join(self.platform.exe()))?;
        fs::remove_file(archive)?;
        Ok(Prepared {
            install: self.clone(),
            staging,
            lock,
            exe_digest,
            supports_receipt,
            slot: if self.managed {
                id
            } else {
                r.version.to_string()
            },
            version: r.version,
        })
    }
    fn point(&self, target: &Path) -> Result<()> {
        if self.managed {
            #[cfg(unix)]
            {
                let t = Builder::new().prefix(".pointer-").tempdir_in(&self.base)?;
                let link = t.path().join("current");
                std::os::unix::fs::symlink(target, &link)?;
                fs::rename(link, self.base.join("current"))?;
                return durable(&self.base);
            }
            #[cfg(not(unix))]
            return Err(Error::Unsupported);
        }
        let active = self.base.join(ACTIVE);
        if target == self.base {
            if active.exists() {
                fs::remove_file(active)?
            }
        } else {
            let id = target
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or(Error::Changed)?
                .parse::<Version>()?;
            let mut f = tempfile::NamedTempFile::new_in(&self.base)?;
            writeln!(f, "{id}")?;
            f.as_file().sync_all()?;
            f.persist(active).map_err(|_| Error::Storage)?;
        }
        durable(&self.base)
    }
}
impl Prepared {
    /// Spawn the verified executable, then keep the install lock until the old Bevy application exits.
    pub fn restart(self, resume: bool) -> Result<File> {
        let args = resume_args(resume);
        let slot = self.slot.clone();
        let digest = self.exe_digest.clone();
        let receipt = self.supports_receipt;
        self.activate(|_, _| restart::spawn(&slot, &digest, receipt, &args))
    }
    fn activate(self, launch: impl FnOnce(&Path, &Path) -> Result<()>) -> Result<File> {
        let install = &self.install;
        if install.active()? != install.dir {
            return Err(Error::Changed);
        }
        let payload = self.staging.path().join("payload");
        if digest(&payload.join("bin").join(install.platform.exe()))? != self.exe_digest {
            return Err(Error::InvalidPackage);
        }
        let slots = install.slots();
        let dest = slots.join(&self.slot);
        if dest == install.dir {
            return Err(Error::InvalidPackage);
        }
        // Preserve an existing interrupted installation or personal files in that directory.
        if dest.symlink_metadata().is_ok() {
            let preserved = install.base.join("preserved");
            private_dir(&preserved)?;
            let keeper = Builder::new().prefix("update-").tempdir_in(&preserved)?;
            fs::rename(&dest, keeper.path().join(&self.slot))?;
            let _ = keeper.keep();
        }
        fs::rename(self.staging.path().join("payload"), &dest)?;
        durable(&slots)?;
        if install.dir != install.base {
            let old = install
                .dir
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or(Error::Changed)?;
            fs::write(dest.join(".origins-previous"), old)?;
        }
        if let Err(error) = install.point(&dest) {
            // A directory flush can fail after the atomic pointer rename has already happened.
            install.point(&install.dir)?;
            return Err(error);
        }
        if let Err(e) = launch(&dest.join("bin").join(install.platform.exe()), &dest) {
            install.point(&install.dir)?;
            return Err(e);
        }
        Ok(self.lock)
    }
}
fn resume_args(resume: bool) -> Vec<String> {
    let args: Vec<_> = env::args().skip(1).collect();
    if resume {
        let get = |key| args.windows(2).find(|v| v[0] == key).map(|v| v[1].clone());
        if let Some(path) = get("--token-file") {
            let Ok(path) = std::path::absolute(path) else {
                return vec!["--launcher".into()];
            };
            let mut keep = vec!["--token-file".into(), path.to_string_lossy().into_owned()];
            if let Some(endpoint) = get("--connect") {
                keep.extend(["--connect".into(), endpoint]);
            }
            if args.iter().any(|v| v == "--fullscreen") {
                keep.push("--fullscreen".into())
            }
            return keep;
        }
    }
    vec!["--launcher".into()]
}
/// A portable package's original shortcut/executable forwards to its activated immutable slot.
pub fn handoff(args: &[String]) -> Result<bool> {
    if args.first().is_some_and(|v| v == restart::WATCH) {
        restart::run(args)?;
        return Ok(true);
    }
    let Ok(install) = Installation::detect() else {
        return Ok(false);
    };
    if install.managed || install.dir != install.base {
        return Ok(false);
    }
    let active = install.active()?;
    if active == install.base {
        return Ok(false);
    }
    let mut cmd = Command::new(active.join("bin").join(install.platform.exe()));
    cmd.current_dir(active)
        .args(args)
        .env_remove(restart::BOOT)
        .env_remove("TBG_ASSET_ROOT");
    cmd.spawn()?;
    Ok(true)
}
/// Retire only prior manifest-matching package files after the new client starts successfully.
pub fn ready() {
    let Ok(install) = Installation::detect() else {
        return;
    };
    if let Ok(id) = env::var(restart::BOOT)
        && id.len() == 64
        && id.bytes().all(|b| b.is_ascii_hexdigit())
        && small(&install.dir.join(restart::PENDING)).ok().as_deref() == Some(&id)
    {
        let _ = fs::write(install.dir.join(restart::READY), id);
    }
    let receipt = install.dir.join(".origins-previous");
    let Ok(old) = small(&receipt) else { return };
    if !(if install.managed {
        short_sha(&old)
    } else {
        old.parse::<Version>().is_ok()
    }) {
        return;
    }
    std::thread::spawn(move || {
        let Ok(lock) = install.locking() else { return };
        if lock.try_lock().is_err() || install.active().ok().as_ref() != Some(&install.dir) {
            return;
        }
        let previous = install.slots().join(old);
        if previous != install.dir && previous.canonicalize().ok().as_ref() == Some(&previous) {
            if retire(&previous, install.platform).is_err() {
                return;
            }
        }
        let _ = fs::remove_file(receipt);
    });
}
fn retire(dir: &Path, platform: Platform) -> Result<()> {
    let sums = dir.join(if platform == Platform::Linux {
        "SHA256SUMS"
    } else {
        "SHA256SUMS.txt"
    });
    if !proper_file(&sums)? || sums.metadata()?.len() > 8 << 20 {
        return Err(Error::InvalidPackage);
    }
    let manifest = fs::read_to_string(&sums)?;
    let mut parents = std::collections::BTreeSet::new();
    for line in manifest.trim_start_matches('\u{feff}').lines() {
        let Some((digest, name)) = line.split_once("  ") else {
            return Err(Error::InvalidPackage);
        };
        let name = name.strip_prefix("./").unwrap_or(name);
        if !archive::safe(name) || !archive::selected(platform, name) {
            continue;
        }
        let path = dir.join(name);
        if path.canonicalize().ok().as_ref() != Some(&path) || !proper_file(&path)? {
            continue;
        }
        let mut sha = Sha256::new();
        std::io::copy(&mut File::open(&path)?, &mut sha)?;
        if format!("{:x}", sha.finalize()) == digest {
            fs::remove_file(&path)?;
            for parent in path.ancestors().skip(1).take_while(|p| *p != dir) {
                parents.insert(parent.to_owned());
            }
        }
    }
    fs::remove_file(sums)?;
    for parent in parents.into_iter().rev() {
        let _ = fs::remove_dir(parent);
    }
    let _ = fs::remove_dir(dir);
    Ok(())
}

fn digest(path: &Path) -> Result<String> {
    if !proper_file(path)? {
        return Err(Error::InvalidPackage);
    }
    let mut sha = Sha256::new();
    std::io::copy(&mut File::open(path)?, &mut sha)?;
    Ok(format!("{:x}", sha.finalize()))
}
#[cfg(test)]
#[path = "install_tests.rs"]
mod tests;
