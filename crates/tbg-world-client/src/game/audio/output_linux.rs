//! Zero-`-dev`-deps Linux PulseAudio (`libpulse-simple.so.0`) playback backend via `dlopen`.

use std::{
    ffi::CStr,
    mem, ptr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

use bevy::prelude::*;
use libc::{RTLD_LAZY, RTLD_LOCAL, c_char, c_int, c_uint, c_void, dlclose, dlopen, dlsym};

use super::mixer::{SAMPLE_RATE, SharedMixer};

const PA_SAMPLE_FLOAT32LE: c_int = 5;
const PA_STREAM_PLAYBACK: c_int = 1;
const FRAMES_PER_CHUNK: usize = 512;

#[repr(C)]
struct PaSampleSpec {
    format: c_int,
    rate: c_uint,
    channels: u8,
}

type PaSimpleNewFn = unsafe extern "C" fn(
    server: *const c_char,
    name: *const c_char,
    dir: c_int,
    dev: *const c_char,
    stream_name: *const c_char,
    ss: *const PaSampleSpec,
    map: *const c_void,
    attr: *const c_void,
    error: *mut c_int,
) -> *mut c_void;

type PaSimpleWriteFn = unsafe extern "C" fn(
    s: *mut c_void,
    data: *const c_void,
    bytes: usize,
    error: *mut c_int,
) -> c_int;

type PaSimpleFreeFn = unsafe extern "C" fn(s: *mut c_void);

struct PulseLib {
    handle: *mut c_void,
    pa_simple_new: PaSimpleNewFn,
    pa_simple_write: PaSimpleWriteFn,
    pa_simple_free: PaSimpleFreeFn,
}

// SAFETY: Resolved symbols from `libpulse-simple.so.0` are process-global function pointers;
// the underlying library handle stays open until `PulseLib` drops after thread termination.
unsafe impl Send for PulseLib {}

impl PulseLib {
    unsafe fn load() -> Option<Self> {
        const SONAMES: [&CStr; 2] = [c"libpulse-simple.so.0", c"libpulse-simple.so"];
        let mut handle = ptr::null_mut();
        for soname in SONAMES {
            // SAFETY: Static NUL-terminated library names passed to `dlopen`.
            handle = unsafe { dlopen(soname.as_ptr(), RTLD_LAZY | RTLD_LOCAL) };
            if !handle.is_null() {
                break;
            }
        }
        if handle.is_null() {
            return None;
        }
        let new_ptr = unsafe { dlsym(handle, c"pa_simple_new".as_ptr()) };
        let write_ptr = unsafe { dlsym(handle, c"pa_simple_write".as_ptr()) };
        let free_ptr = unsafe { dlsym(handle, c"pa_simple_free".as_ptr()) };
        if new_ptr.is_null() || write_ptr.is_null() || free_ptr.is_null() {
            unsafe { dlclose(handle) };
            return None;
        }
        Some(Self {
            handle,
            // SAFETY: Validated non-null `dlsym` addresses match PulseAudio simple C ABI.
            pa_simple_new: unsafe { mem::transmute::<*mut c_void, PaSimpleNewFn>(new_ptr) },
            pa_simple_write: unsafe { mem::transmute::<*mut c_void, PaSimpleWriteFn>(write_ptr) },
            pa_simple_free: unsafe { mem::transmute::<*mut c_void, PaSimpleFreeFn>(free_ptr) },
        })
    }
}

impl Drop for PulseLib {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            // SAFETY: Valid handle opened by `PulseLib::load`, closed after worker exits.
            unsafe { dlclose(self.handle) };
        }
    }
}

/// Owns the background PulseAudio streaming thread and stops it cleanly on drop.
#[derive(Resource)]
pub struct LinuxAudioOutput {
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl LinuxAudioOutput {
    pub fn start(mixer: SharedMixer) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_worker = stop.clone();
        let worker = thread::Builder::new()
            .name("tbg-audio-pulse".to_owned())
            .spawn(move || run_pulse_loop(mixer, stop_worker))
            .ok();
        Self { stop, worker }
    }
}

impl Drop for LinuxAudioOutput {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn run_pulse_loop(mixer: SharedMixer, stop: Arc<AtomicBool>) {
    // SAFETY: Loads system PulseAudio runtime shared library dynamically without build headers.
    let Some(lib) = (unsafe { PulseLib::load() }) else {
        info!("libpulse-simple.so.0 unavailable; running with silent audio output");
        return;
    };

    let spec = PaSampleSpec {
        format: PA_SAMPLE_FLOAT32LE,
        rate: SAMPLE_RATE,
        channels: 2,
    };
    let mut pa_err: c_int = 0;
    // SAFETY: `spec` lives for the duration of `pa_simple_new` and static C strings are valid.
    let stream = unsafe {
        (lib.pa_simple_new)(
            ptr::null(),
            c"TBG Origins".as_ptr(),
            PA_STREAM_PLAYBACK,
            ptr::null(),
            c"Game Audio".as_ptr(),
            &spec,
            ptr::null(),
            ptr::null(),
            &mut pa_err,
        )
    };
    if stream.is_null() {
        info!("PulseAudio stream unavailable (error {pa_err}); running silent");
        return;
    }

    let mut buffer = vec![0.0_f32; FRAMES_PER_CHUNK * 2];
    while !stop.load(Ordering::Acquire) {
        if let Ok(mut guard) = mixer.0.lock() {
            guard.render_interleaved(&mut buffer);
        } else {
            buffer.fill(0.0);
        }
        let bytes = buffer.len() * mem::size_of::<f32>();
        // SAFETY: Valid PulseAudio stream pointer and initialized `f32` stereo buffer.
        let rc = unsafe {
            (lib.pa_simple_write)(stream, buffer.as_ptr().cast::<c_void>(), bytes, &mut pa_err)
        };
        if rc < 0 {
            warn!("PulseAudio write stopped (error {pa_err})");
            break;
        }
    }

    // SAFETY: Frees valid non-null stream created above before closing `libpulse-simple`.
    unsafe { (lib.pa_simple_free)(stream) };
}
