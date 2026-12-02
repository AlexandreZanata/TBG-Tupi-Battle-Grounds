//! Windows multimedia (`winmm.dll`) stereo PCM16 audio output backend with zero external crates.

use std::{
    mem, ptr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use bevy::prelude::*;

use super::mixer::{SAMPLE_RATE, SharedMixer};

const WAVE_MAPPER: u32 = u32::MAX;
const WAVE_FORMAT_PCM: u16 = 1;
const WHDR_DONE: u32 = 0x0000_0001;
const CALLBACK_NULL: u32 = 0;
const FRAMES_PER_BUFFER: usize = 1024;
const NUM_BUFFERS: usize = 3;

#[repr(C)]
struct WaveFormatEx {
    w_format_tag: u16,
    n_channels: u16,
    n_samples_per_sec: u32,
    n_avg_bytes_per_sec: u32,
    n_block_align: u16,
    w_bits_per_sample: u16,
    cb_size: u16,
}

#[repr(C)]
struct WaveHdr {
    lp_data: *mut u8,
    dw_buffer_length: u32,
    dw_bytes_recorded: u32,
    dw_user: usize,
    dw_flags: u32,
    dw_loops: u32,
    lp_next: *mut WaveHdr,
    reserved: usize,
}

#[link(name = "winmm")]
unsafe extern "system" {
    fn waveOutOpen(
        phwo: *mut isize,
        u_device_id: u32,
        pwfx: *const WaveFormatEx,
        dw_callback: usize,
        dw_instance: usize,
        fdw_open: u32,
    ) -> u32;
    fn waveOutPrepareHeader(hwo: isize, pwh: *mut WaveHdr, cbwh: u32) -> u32;
    fn waveOutWrite(hwo: isize, pwh: *mut WaveHdr, cbwh: u32) -> u32;
    fn waveOutUnprepareHeader(hwo: isize, pwh: *mut WaveHdr, cbwh: u32) -> u32;
    fn waveOutReset(hwo: isize) -> u32;
    fn waveOutClose(hwo: isize) -> u32;
}

/// Owns the Windows `winmm` playback thread and terminates cleanly on drop.
#[derive(Resource)]
pub struct WindowsAudioOutput {
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl WindowsAudioOutput {
    pub fn start(mixer: SharedMixer) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_worker = stop.clone();
        let worker = thread::Builder::new()
            .name("tbg-audio-winmm".to_owned())
            .spawn(move || run_winmm_loop(mixer, stop_worker))
            .ok();
        Self { stop, worker }
    }
}

impl Drop for WindowsAudioOutput {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn run_winmm_loop(mixer: SharedMixer, stop: Arc<AtomicBool>) {
    let format = WaveFormatEx {
        w_format_tag: WAVE_FORMAT_PCM,
        n_channels: 2,
        n_samples_per_sec: SAMPLE_RATE,
        n_avg_bytes_per_sec: SAMPLE_RATE * 4,
        n_block_align: 4,
        w_bits_per_sample: 16,
        cb_size: 0,
    };
    let mut hwo: isize = 0;
    // SAFETY: Stack-allocated `WaveFormatEx` valid during synchronous `waveOutOpen`.
    let rc = unsafe { waveOutOpen(&mut hwo, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
    if rc != 0 || hwo == 0 {
        info!("Windows waveOut unavailable (code {rc}); running silent");
        return;
    }

    let sample_count = FRAMES_PER_BUFFER * 2;
    let byte_len = (sample_count * mem::size_of::<i16>()) as u32;
    let mut pcm_buffers: Vec<Vec<i16>> =
        (0..NUM_BUFFERS).map(|_| vec![0i16; sample_count]).collect();
    let mut headers: Vec<WaveHdr> = pcm_buffers
        .iter_mut()
        .map(|buf| WaveHdr {
            lp_data: buf.as_mut_ptr().cast::<u8>(),
            dw_buffer_length: byte_len,
            dw_bytes_recorded: 0,
            dw_user: 0,
            dw_flags: WHDR_DONE,
            dw_loops: 0,
            lp_next: ptr::null_mut(),
            reserved: 0,
        })
        .collect();

    let mut mix_buf = vec![0.0_f32; sample_count];
    while !stop.load(Ordering::Acquire) {
        let mut submitted = false;
        for (idx, hdr) in headers.iter_mut().enumerate() {
            if (hdr.dw_flags & WHDR_DONE) == 0 {
                continue;
            }
            // SAFETY: Unprepare only if already prepared; `waveOutUnprepareHeader` tolerates initial headers gracefully.
            unsafe {
                let _ = waveOutUnprepareHeader(hwo, hdr, mem::size_of::<WaveHdr>() as u32);
            }
            if let Ok(mut guard) = mixer.0.lock() {
                guard.render_interleaved(&mut mix_buf);
            } else {
                mix_buf.fill(0.0);
            }
            for (dst, src) in pcm_buffers[idx].iter_mut().zip(mix_buf.iter()) {
                *dst = (*src * 32767.0).clamp(-32768.0, 32767.0) as i16;
            }
            hdr.dw_flags = 0;
            // SAFETY: `pcm_buffers[idx]` stays pinned on heap while owned by `headers[idx]` in `run_winmm_loop`.
            unsafe {
                if waveOutPrepareHeader(hwo, hdr, mem::size_of::<WaveHdr>() as u32) == 0 {
                    let _ = waveOutWrite(hwo, hdr, mem::size_of::<WaveHdr>() as u32);
                }
            }
            submitted = true;
        }
        if !submitted {
            thread::sleep(Duration::from_millis(5));
        }
    }

    // SAFETY: Resets queued buffers and unprepares all headers before closing `hwo`.
    unsafe {
        let _ = waveOutReset(hwo);
        for hdr in &mut headers {
            let _ = waveOutUnprepareHeader(hwo, hdr, mem::size_of::<WaveHdr>() as u32);
        }
        let _ = waveOutClose(hwo);
    }
}
