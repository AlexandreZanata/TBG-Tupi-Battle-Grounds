//! Service-private, bounded and atomically published hot handoff image.

use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const MAGIC: &[u8; 8] = b"TBGHOT02";
const MAX_WORLD: usize = 16 * 1024 * 1024;
const MAX_META: usize = 1024 * 1024;
const HEADER: usize = 48;

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid hot handoff image")
}

pub(super) fn parent(path: &Path) -> io::Result<&Path> {
    let dir = path
        .parent()
        .filter(|dir| {
            path.is_absolute() && path.file_name().is_some() && !dir.as_os_str().is_empty()
        })
        .ok_or_else(invalid)?;
    let info = fs::symlink_metadata(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if info.permissions().mode() & 0o022 != 0 {
            return Err(invalid());
        }
    }
    if !info.is_dir() {
        return Err(invalid());
    }
    Ok(dir)
}

pub(super) fn publish(path: &Path, meta: &[u8], world: &[u8]) -> io::Result<()> {
    let dir = parent(path)?;
    if meta.len() > MAX_META || world.len() > MAX_WORLD {
        return Err(invalid());
    }
    let nonce = getrandom::u64().map_err(|_| invalid())?;
    let tmp = dir.join(format!(".handoff-{:016x}.tmp", nonce));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&tmp)?;
    let result = (|| {
        let mut hasher = Sha256::new();
        hasher.update(meta);
        hasher.update(world);
        file.write_all(MAGIC)?;
        file.write_all(&(meta.len() as u32).to_be_bytes())?;
        file.write_all(&(world.len() as u32).to_be_bytes())?;
        file.write_all(&hasher.finalize())?;
        file.write_all(meta)?;
        file.write_all(world)?;
        file.sync_all()?;
        // A fresh export cannot overwrite a candidate or a rollback image another controller owns.
        fs::hard_link(&tmp, path)?;
        File::open(dir)?.sync_all()
    })();
    let _ = fs::remove_file(tmp);
    result
}

pub(super) fn read(path: &Path) -> io::Result<(Vec<u8>, Vec<u8>)> {
    parent(path)?;
    let info = fs::symlink_metadata(path)?;
    if !info.is_file() || info.len() > (HEADER + MAX_META + MAX_WORLD) as u64 {
        return Err(invalid());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if info.permissions().mode() & 0o077 != 0 {
            return Err(invalid());
        }
    }
    let mut file = File::open(path)?;
    let mut head = [0; HEADER];
    file.read_exact(&mut head)?;
    if &head[..8] != MAGIC || receipt_matches(path, &head[16..])? {
        return Err(invalid());
    }
    let n = u32::from_be_bytes(head[8..12].try_into().map_err(|_| invalid())?) as usize;
    let m = u32::from_be_bytes(head[12..16].try_into().map_err(|_| invalid())?) as usize;
    if n > MAX_META || m > MAX_WORLD || info.len() != (HEADER + n + m) as u64 {
        return Err(invalid());
    }
    let mut meta = vec![0; n];
    let mut world = vec![0; m];
    file.read_exact(&mut meta)?;
    file.read_exact(&mut world)?;
    let mut hasher = Sha256::new();
    hasher.update(&meta);
    hasher.update(&world);
    if hasher.finalize()[..] != head[16..] {
        return Err(invalid());
    }
    Ok((meta, world))
}

fn receipt_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".activated");
    PathBuf::from(name)
}

fn receipt_matches(path: &Path, digest: &[u8]) -> io::Result<bool> {
    match File::open(receipt_path(path)) {
        Ok(mut file) => {
            let mut mark = [0; 32];
            if file.metadata()?.len() != 32 {
                return Err(invalid());
            }
            file.read_exact(&mut mark)?;
            Ok(digest == mark)
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err),
    }
}

pub(super) fn consume(path: &Path) -> io::Result<()> {
    let dir = parent(path)?;
    // The marker is the irreversible activation decision. Its directory entry is durable
    // before any simulation tick or removal of the ticket-bearing file.
    let (meta, world) = read(path)?;
    let mut hasher = Sha256::new();
    hasher.update(&meta);
    hasher.update(&world);
    let digest = hasher.finalize();
    let tmp = dir.join(format!(
        ".activate-{:016x}.tmp",
        getrandom::u64().map_err(|_| invalid())?
    ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut mark = options.open(&tmp)?;
    let result = (|| {
        mark.write_all(&digest)?;
        mark.sync_all()?;
        fs::rename(&tmp, receipt_path(path))?;
        File::open(dir)?.sync_all()
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
        return result;
    }
    if fs::remove_file(path).is_ok() {
        let _ = File::open(dir).and_then(|dir| dir.sync_all());
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    #[test]
    fn sealed_bytes_are_private_verified_and_consumed_once() {
        let dir = std::env::temp_dir().join(format!(
            "tbg-checkpoint-store-{:016x}",
            getrandom::u64().unwrap()
        ));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let image = dir.join("world");
        publish(&image, b"meta", b"world").unwrap();
        assert!(publish(&image, b"changed", b"world").is_err());
        assert_eq!(
            fs::metadata(&image).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(read(&image).unwrap(), (b"meta".to_vec(), b"world".to_vec()));
        let original = fs::read(&image).unwrap();
        let mut bytes = original.clone();
        *bytes.last_mut().unwrap() ^= 1;
        fs::write(&image, bytes).unwrap();
        assert!(read(&image).is_err());
        assert!(consume(&image).is_err());
        fs::write(&image, &original).unwrap();
        consume(&image).unwrap();
        assert_eq!(fs::read(receipt_path(&image)).unwrap(), original[16..48]);
        fs::write(&image, &original).unwrap();
        assert!(read(&image).is_err());
        fs::remove_file(&image).unwrap();
        fs::remove_file(receipt_path(&image)).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
