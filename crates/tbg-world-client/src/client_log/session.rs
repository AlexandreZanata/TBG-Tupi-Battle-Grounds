//! One session's log file: the previous session's file is kept as `<role>.previous.log`, and the
//! current one stops growing at a fixed size so a repeating warning cannot fill the disk.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
    sync::{Arc, Mutex},
};

use bevy::log::tracing_subscriber::fmt::MakeWriter;

/// Lines past this size are dropped; a panic report is still written.
pub(super) const CAP_BYTES: u64 = 16 << 20;
const TRUNCATED: &[u8] = b"[log size limit reached: later lines are dropped]\n";

#[derive(Clone)]
pub(super) struct SessionLog(Arc<Mutex<Bounded>>);

struct Bounded {
    file: File,
    written: u64,
    cap: u64,
    full: bool,
}

impl SessionLog {
    pub(super) fn open(dir: &Path, stem: &str) -> io::Result<Self> {
        Self::open_with_cap(dir, stem, CAP_BYTES)
    }

    pub(super) fn open_with_cap(dir: &Path, stem: &str, cap: u64) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let current = dir.join(format!("{stem}.log"));
        if current.is_file() {
            // A crash report survives one restart: the player may relaunch before sending it.
            fs::rename(&current, dir.join(format!("{stem}.previous.log")))?;
        }
        Ok(Self(Arc::new(Mutex::new(Bounded {
            file: File::create(current)?,
            written: 0,
            cap,
            full: false,
        }))))
    }

    /// Writes past the size limit: the panic report must not be lost to a noisy session.
    pub(super) fn write_report(&self, report: &[u8]) {
        if let Ok(mut log) = self.0.lock() {
            let _ = log.file.write_all(report);
            let _ = log.file.flush();
        }
    }
}

impl Bounded {
    fn append(&mut self, line: &[u8]) -> io::Result<()> {
        if self.full {
            return Ok(());
        }
        if self.written + line.len() as u64 > self.cap {
            self.full = true;
            return self.file.write_all(TRUNCATED);
        }
        self.written += line.len() as u64;
        self.file.write_all(line)
    }
}

impl Write for SessionLog {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut log = self
            .0
            .lock()
            .map_err(|_| io::Error::other("log lock poisoned"))?;
        log.append(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut log = self
            .0
            .lock()
            .map_err(|_| io::Error::other("log lock poisoned"))?;
        log.file.flush()
    }
}

impl<'a> MakeWriter<'a> for SessionLog {
    type Writer = SessionLog;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A directory of its own under the system temporary directory, removed afterwards.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(tag: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos());
            let name = format!("tbg-session-log-{tag}-{}-{nanos}", std::process::id());
            Self(std::env::temp_dir().join(name))
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn the_previous_session_is_kept_and_the_new_one_starts_empty() {
        let dir = Scratch::new("rotate");
        let mut first = SessionLog::open(dir.path(), "game").unwrap();
        first.write_all(b"first session\n").unwrap();
        drop(first);
        let mut second = SessionLog::open(dir.path(), "game").unwrap();
        second.write_all(b"second session\n").unwrap();
        assert_eq!(
            read(&dir.path().join("game.previous.log")),
            "first session\n"
        );
        assert_eq!(read(&dir.path().join("game.log")), "second session\n");
    }

    #[test]
    fn the_file_stops_at_its_cap_but_a_panic_report_still_lands() {
        let dir = Scratch::new("cap");
        let mut log = SessionLog::open_with_cap(dir.path(), "launcher", 12).unwrap();
        log.write_all(b"0123456789\n").unwrap();
        log.write_all(b"too long\n").unwrap();
        log.write_all(b"dropped\n").unwrap();
        log.write_report(b"PANIC report\n");
        let text = read(&dir.path().join("launcher.log"));
        assert_eq!(
            text,
            format!(
                "0123456789\n{}PANIC report\n",
                String::from_utf8_lossy(TRUNCATED)
            )
        );
    }
}
