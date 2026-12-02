//! A detached copy of the old process watches the verified new program reach Bevy Startup.
use super::*;
use std::{
    process::Child,
    time::{Duration, Instant},
};

pub(super) const WATCH: &str = "--watch-origins-update";
pub(super) const BOOT: &str = "TBG_ORIGINS_UPDATE_BOOT";
pub(super) const PENDING: &str = ".origins-starting";
pub(super) const READY: &str = ".origins-started";
pub(super) fn spawn(slot: &str, digest: &str, receipt: bool, args: &[String]) -> Result<()> {
    Command::new(env::current_exe()?)
        .args([WATCH, slot, digest, if receipt { "1" } else { "0" }])
        .args(args)
        .env_remove(BOOT)
        .spawn()?;
    Ok(())
}
pub(super) fn run(args: &[String]) -> Result<()> {
    let [_, slot, digest, capability, rest @ ..] = args else {
        return Err(Error::Unsupported);
    };
    let install = Installation::detect()?;
    if !match install.managed {
        true => short_sha(slot),
        false => slot.parse::<Version>().is_ok(),
    } || digest.len() != 64
        || !digest.bytes().all(|b| b.is_ascii_hexdigit())
        || !matches!(capability.as_str(), "0" | "1")
    {
        return Err(Error::Unsupported);
    }
    // Wait for the outgoing UI and link to close before attempting another admission.
    let lock = install.locking()?;
    lock.lock()?;
    let dest = install.slots().join(slot);
    if install.active()? != dest || dest == install.dir || dest.canonicalize()? != dest {
        return Err(Error::Changed);
    }
    let accepted = || -> Result<bool> {
        let exe = dest.join("bin").join(install.platform.exe());
        if super::digest(&exe)? != *digest {
            return Err(Error::InvalidPackage);
        }
        fs::write(dest.join(PENDING), digest)?;
        let ready = dest.join(READY);
        if ready.exists() {
            fs::remove_file(&ready)?
        }
        let mut new = Command::new(exe)
            .current_dir(&dest)
            .args(rest)
            .env(BOOT, digest)
            .env_remove("TBG_ASSET_ROOT")
            .spawn()?;
        Ok(started(
            &mut new,
            &ready,
            digest,
            capability == "1",
            Duration::from_secs(90),
        ))
    };
    let started = accepted().unwrap_or(false);
    let _ = fs::remove_file(dest.join(PENDING));
    if !started {
        install.point(&install.dir)?;
        // Cold-start failure returns the player to the trusted original account launcher.
        Command::new(install.dir.join("bin").join(install.platform.exe()))
            .current_dir(&install.dir)
            .arg("--launcher")
            .env_remove(BOOT)
            .env_remove("TBG_ASSET_ROOT")
            .spawn()?;
        return Ok(());
    }
    let _ = fs::remove_file(dest.join(READY));
    if install.dir != install.base && retire(&install.dir, install.platform).is_ok() {
        let _ = fs::remove_file(dest.join(".origins-previous"));
    }
    Ok(())
}
pub(super) fn started(
    child: &mut Child,
    ready: &Path,
    id: &str,
    receipt: bool,
    timeout: Duration,
) -> bool {
    let start = Instant::now();
    loop {
        if small(ready).ok().as_deref() == Some(id) {
            return true;
        }
        if !matches!(child.try_wait(), Ok(None)) {
            return false;
        }
        // Published pre-updater builds have no readiness hook.
        if !receipt && start.elapsed() >= Duration::from_secs(3) {
            return true;
        }
        if start.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        std::thread::sleep(Duration::from_millis(125));
    }
}
