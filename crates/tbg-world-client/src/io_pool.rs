//! Native IO task pool whose threads have room for nested asset loads.
//!
//! Bevy's glTF loader waits for its textures inside an IO-pool scope, and a waiting thread runs
//! other queued loads on its own stack. A machine with 4 or 5 hardware threads gets a single IO
//! thread, so entering the world nested every queued model on it and overflowed the default
//! 2 MiB stack (Windows 11 and Linux on 4 cores, client 0.8.1). With one IO thread Linux needs
//! between 2 and 4 MiB; Windows frames are larger.

use bevy::tasks::{IoTaskPool, TaskPoolBuilder, available_parallelism};

/// Reserved address space: the operating system commits pages only as the stack grows.
const IO_STACK_BYTES: usize = 32 << 20;

/// Create the IO pool before `DefaultPlugins`; `TaskPoolPlugin` keeps a pool that exists.
pub fn install() {
    IoTaskPool::get_or_init(|| {
        TaskPoolBuilder::new()
            .num_threads(io_threads(available_parallelism()))
            .thread_name("IO Task Pool".to_owned())
            .stack_size(IO_STACK_BYTES)
            .build()
    });
}

/// Bevy's default IO share: a quarter of the hardware threads, between 1 and 4.
fn io_threads(total: usize) -> usize {
    ((total as f32 * 0.25).round() as usize)
        .min(total)
        .clamp(1, 4)
}

#[cfg(test)]
mod tests {
    use super::io_threads;

    #[test]
    fn keeps_bevy_default_io_thread_counts() {
        let counts = [1, 2, 4, 5, 6, 8, 16, 32].map(io_threads);
        assert_eq!(counts, [1, 1, 1, 1, 2, 2, 4, 4]);
    }
}
