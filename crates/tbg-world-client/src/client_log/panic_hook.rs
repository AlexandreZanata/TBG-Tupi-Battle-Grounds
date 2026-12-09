//! Copies a panic, with its thread and backtrace, into the session log before the default hook
//! prints it: the console that would show it closes with the process on Windows.

use std::{backtrace::Backtrace, panic, thread};

use super::session::SessionLog;

pub(super) fn install(log: SessionLog) {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        log.write_report(report(info, &Backtrace::force_capture()).as_bytes());
        previous(info);
    }));
}

fn report(info: &panic::PanicHookInfo<'_>, backtrace: &Backtrace) -> String {
    let current = thread::current();
    let name = current.name().unwrap_or("<unnamed>");
    format!("PANIC in thread '{name}': {info}\nbacktrace:\n{backtrace}\n")
}
