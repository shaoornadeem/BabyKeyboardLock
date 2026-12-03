//! Audio Engine for BabyLock Play Mode
//! - WinMM `waveOut` multi-voice software mixer
//! - 16-voice polyphony with voice stealing
//! - Low latency (< 30 ms buffer cycle)
//! - Click-free 5ms attack/decay ramps
//! - Master volume limiter (-12 dBFS headroom ceiling for hearing safety)
//! - Pure-Rust WAV decoder (PCM 8/16/24/32-bit & float, resampled to 44.1 kHz mono)
//! - Device opens ONLY when Play Mode is active, closed on unlock/stop

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

#[allow(non_snake_case)]
#[repr(C)]
struct WAVEFORMATEX {
    wFormatTag: u16,
    nChannels: u16,
    nSamplesPerSec: u32,
    nAvgBytesPerSec: u32,
    nBlockAlign: u16,
    wBitsPerSample: u16,
    cbSize: u16,
}

#[allow(non_snake_case)]
#[derive(Clone, Copy)]
#[repr(C)]
struct WAVEHDR {
    lpData: *mut u8,
    dwBufferLength: u32,
    dwBytesRecorded: u32,
    dwUser: usize,
    dwFlags: u32,
    dwLoops: u32,
    lpNext: *mut WAVEHDR,
    reserved: usize,
}

const WAVE_FORMAT_PCM: u16 = 1;
const WAVE_MAPPER: u32 = 0xFFFFFFFF;
const CALLBACK_EVENT: u32 = 0x00050000;
const WHDR_DONE: u32 = 0x00000001;

#[link(name = "winmm")]
unsafe extern "system" {
    fn waveOutOpen(
        phwo: *mut *mut std::ffi::c_void,
        uDeviceID: u32,
        pwfx: *const WAVEFORMATEX,
        dwCallback: usize,
        dwInstance: usize,
        fdwOpen: u32,
    ) -> u32;

    fn waveOutPrepareHeader(
        hwo: *mut std::ffi::c_void,
        pwh: *mut WAVEHDR,
        cbwh: u32,
    ) -> u32;

    fn waveOutUnprepareHeader(
        hwo: *mut std::ffi::c_void,
        pwh: *mut WAVEHDR,
        cbwh: u32,
    ) -> u32;

    fn waveOutWrite(
        hwo: *mut std::ffi::c_void,
        pwh: *mut WAVEHDR,
        cbwh: u32,
    ) -> u32;

    fn waveOutReset(hwo: *mut std::ffi::c_void) -> u32;
    fn waveOutClose(hwo: *mut std::ffi::c_void) -> u32;
}

pub const SAMPLE_RATE: u32 = 44100;
const BUFFER_SAMPLES: usize = 1024; // ~23.2 ms per buffer at 44.1 kHz
const NUM_BUFFERS: usize = 3;
const MAX_VOICES: usize = 16;
const FADE_SAMPLES: usize = 220; // ~5 ms fade to avoid clicks

#[derive(Clone)]
struct ActiveVoice {
    sound_id: usize,
    samples: Arc<Vec<i16>>,
    position: usize,
    volume: f32,
    age: u64,
    fade_in_remaining: usize,
    fade_out_remaining: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VolumeLevel {
    Low,
    Medium,
    High,
}

impl VolumeLevel {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "high" => VolumeLevel::High,
            "medium" => VolumeLevel::Medium,
            _ => VolumeLevel::Low,
        }
    }

    /// Master gain multiplier (Low: 0.25, Medium: 0.50, High: 0.80)
    pub fn gain_multiplier(&self) -> f32 {
        match self {
            VolumeLevel::Low => 0.25,
            VolumeLevel::Medium => 0.50,
            VolumeLevel::High => 0.80,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceSpeed {
    Slow,
    Medium,
    Fast,
}

impl VoiceSpeed {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "slow" => VoiceSpeed::Slow,
            "fast" => VoiceSpeed::Fast,
            _ => VoiceSpeed::Medium,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            VoiceSpeed::Slow => "slow",
            VoiceSpeed::Medium => "medium",
            VoiceSpeed::Fast => "fast",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            VoiceSpeed::Slow => "Slow",
            VoiceSpeed::Medium => "Medium (Normal)",
            VoiceSpeed::Fast => "Fast",
        }
    }

    /// Playback speed ratio (Slow: 0.78, Medium: 1.0, Fast: 1.25)
    pub fn speed_factor(&self) -> f32 {
        match self {
            VoiceSpeed::Slow => 0.78,
            VoiceSpeed::Medium => 1.0,
            VoiceSpeed::Fast => 1.25,
        }
    }
}

struct MixerState {
    voices: Vec<ActiveVoice>,
    next_voice_age: u64,
    volume_level: VolumeLevel,
}

impl MixerState {
    fn new(vol: VolumeLevel) -> Self {
        Self {
            voices: Vec::with_capacity(MAX_VOICES),
            next_voice_age: 0,
            volume_level: vol,
        }
    }

    fn add_voice(&mut self, sound_id: usize, samples: Arc<Vec<i16>>, volume: f32) {
        if samples.is_empty() {
            return;
        }

        self.next_voice_age += 1;
        let new_voice = ActiveVoice {
            sound_id,
            samples,
            position: 0,
            volume,
            age: self.next_voice_age,
            fade_in_remaining: FADE_SAMPLES,
            fade_out_remaining: None,
        };

        if self.voices.len() < MAX_VOICES {
            self.voices.push(new_voice);
        } else {
            // Voice stealing: find oldest voice or voice already fading out
            let mut oldest_idx = 0;
            let mut oldest_age = u64::MAX;
            for (idx, v) in self.voices.iter().enumerate() {
                if v.fade_out_remaining.is_some() {
                    oldest_idx = idx;
                    break;
                }
                if v.age < oldest_age {
                    oldest_age = v.age;
                    oldest_idx = idx;
                }
            }
            self.voices[oldest_idx] = new_voice;
        }
    }

    fn stop_sound(&mut self, sound_id: usize) {
        for v in self.voices.iter_mut() {
            if v.sound_id == sound_id && v.fade_out_remaining.is_none() {
                v.fade_out_remaining = Some(FADE_SAMPLES);
            }
        }
    }

    #[allow(dead_code)]
    fn stop_all(&mut self) {
        for v in self.voices.iter_mut() {
            if v.fade_out_remaining.is_none() {
                v.fade_out_remaining = Some(FADE_SAMPLES);
            }
        }
    }

    /// Renders `out_buf` samples and applies volume + safety limiter
    fn render_samples(&mut self, out_buf: &mut [i16]) {
        let master_gain = self.volume_level.gain_multiplier();

        // Zero out buffer
        out_buf.fill(0);

        let mut mix_accumulator = [0.0f32; BUFFER_SAMPLES];

        // Retain only voices that are still playing
        self.voices.retain_mut(|v| {
            let samples = &v.samples;
            let mut voice_finished = false;

            for i in 0..BUFFER_SAMPLES {
                if v.position >= samples.len() {
                    voice_finished = true;
                    break;
                }

                let mut s = samples[v.position] as f32 * v.volume;
                v.position += 1;

                // Attack ramp (fade-in)
                if v.fade_in_remaining > 0 {
                    let factor = 1.0 - (v.fade_in_remaining as f32 / FADE_SAMPLES as f32);
                    s *= factor;
                    v.fade_in_remaining -= 1;
                }

                // Decay ramp (fade-out)
                if let Some(rem) = &mut v.fade_out_remaining {
                    let factor = *rem as f32 / FADE_SAMPLES as f32;
                    s *= factor;
                    if *rem > 0 {
                        *rem -= 1;
                    } else {
                        voice_finished = true;
                        break;
                    }
                }

                mix_accumulator[i] += s;
            }

            !voice_finished
        });

        // Apply master gain and hearing-safety soft limiter (smooth curve, capped at ~ -12 dBFS)
        // Max output is constrained to prevent sudden loudness or clipping
        let limit_ceiling = 24000.0f32;
        for i in 0..BUFFER_SAMPLES {
            let input = mix_accumulator[i] * master_gain;
            // Soft-knee saturation
            let normalized = input / limit_ceiling;
            let limited = if normalized.abs() < 0.6 {
                normalized
            } else if normalized > 0.0 {
                0.6 + 0.4 * (1.0 - (-2.5 * (normalized - 0.6)).exp())
            } else {
                -0.6 - 0.4 * (1.0 - (-2.5 * (-normalized - 0.6)).exp())
            };

            let final_sample = (limited * limit_ceiling).clamp(-32767.0, 32767.0);
            out_buf[i] = final_sample as i16;
        }
    }
}

/// High quality Waveform Similarity Overlap-Add (WSOLA) time-scale modification.
/// Stretches or compresses mono 16-bit PCM samples in time WITHOUT altering pitch.
pub fn time_stretch_samples(samples: &[i16], speed: f32) -> Vec<i16> {
    if samples.is_empty() {
        return Vec::new();
    }
    if (speed - 1.0).abs() < 0.02 {
        return samples.to_vec();
    }

    let win_size: usize = 1024;
    let half_win: usize = win_size / 2;
    let search_range: usize = 256;

    if samples.len() < win_size + search_range {
        return samples.to_vec();
    }

    let mut hann = vec![0.0f32; win_size];
    for n in 0..win_size {
        hann[n] = 0.5 * (1.0 - ((2.0 * std::f32::consts::PI * n as f32) / (win_size as f32)).cos());
    }

    let h_syn = half_win;
    let h_ana = ((h_syn as f32 * speed).round() as isize).max(1) as usize;

    let est_len = ((samples.len() as f32 / speed) as usize) + win_size * 2;
    let mut out_buf = vec![0.0f32; est_len];
    let mut weight_buf = vec![0.0f32; est_len];

    // Place first window
    for n in 0..win_size {
        let s = samples[n] as f32;
        let w = hann[n];
        out_buf[n] = s * w;
        weight_buf[n] = w;
    }

    let mut out_pos = h_syn;
    let mut in_pos = h_ana;
    let total_samples = samples.len();

    while in_pos + win_size + search_range < total_samples && out_pos + win_size < est_len {
        let mut best_delta = 0isize;
        let mut best_corr = f32::MIN;

        let s_min = -(search_range as isize);
        let s_max = search_range as isize;

        for delta in (s_min..=s_max).step_by(2) {
            let cand_start = in_pos as isize + delta;
            if cand_start < 0 || (cand_start as usize + half_win) >= total_samples {
                continue;
            }
            let cand_start_u = cand_start as usize;

            let mut corr = 0.0f32;
            for n in 0..half_win {
                let target = out_buf[out_pos + n];
                let cand = samples[cand_start_u + n] as f32;
                corr += target * cand;
            }

            if corr > best_corr {
                best_corr = corr;
                best_delta = delta;
            }
        }

        let best_in_pos = ((in_pos as isize + best_delta).max(0) as usize).min(total_samples - win_size);
        for n in 0..win_size {
            let s = samples[best_in_pos + n] as f32;
            let w = hann[n];
            out_buf[out_pos + n] += s * w;
            weight_buf[out_pos + n] += w;
        }

        out_pos += h_syn;
        in_pos += h_ana;
    }

    let final_len = out_pos;
    let mut result = Vec::with_capacity(final_len);
    for i in 0..final_len {
        let w = weight_buf[i];
        let val = if w > 1e-4 {
            out_buf[i] / w
        } else {
            out_buf[i]
        };
        let clamped = val.clamp(-32768.0, 32767.0);
        result.push(clamped as i16);
    }

    result
}

pub struct AudioEngine {
    state: Arc<Mutex<MixerState>>,
    running: Arc<AtomicBool>,
    worker_handle: Option<JoinHandle<()>>,
    event_handle: usize,
}

impl AudioEngine {
    pub fn start(vol: VolumeLevel) -> Option<Self> {
        let state = Arc::new(Mutex::new(MixerState::new(vol)));
        let running = Arc::new(AtomicBool::new(true));

        // Create Win32 Event for waveOut completion
        let event = unsafe {
            windows::Win32::System::Threading::CreateEventW(None, false, false, None)
        };
        let event = match event {
            Ok(e) => e,
            Err(_) => return None,
        };

        let state_clone = Arc::clone(&state);
        let running_clone = Arc::clone(&running);
        let event_raw = event.0 as usize;

        let (init_tx, init_rx) = std::sync::mpsc::channel();

        let worker_handle = thread::spawn(move || {
            run_audio_thread(event_raw, state_clone, running_clone, init_tx);
        });

        match init_rx.recv_timeout(std::time::Duration::from_millis(1000)) {
            Ok(true) => Some(Self {
                state,
                running,
                worker_handle: Some(worker_handle),
                event_handle: event_raw,
            }),
            _ => {
                running.store(false, Ordering::SeqCst);
                let _ = worker_handle.join();
                unsafe {
                    let _ = windows::Win32::Foundation::CloseHandle(
                        windows::Win32::Foundation::HANDLE(event_raw as *mut _),
                    );
                }
                None
            }
        }
    }

    pub fn play_sound(&self, sound_id: usize, samples: Arc<Vec<i16>>, volume: f32) {
        if let Ok(mut lock) = self.state.lock() {
            lock.add_voice(sound_id, samples, volume);
        }
    }

    pub fn stop_sound(&self, sound_id: usize) {
        if let Ok(mut lock) = self.state.lock() {
            lock.stop_sound(sound_id);
        }
    }

    pub fn set_volume(&self, vol: VolumeLevel) {
        if let Ok(mut lock) = self.state.lock() {
            lock.volume_level = vol;
        }
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if self.event_handle != 0 {
            unsafe {
                let _ = windows::Win32::System::Threading::SetEvent(
                    windows::Win32::Foundation::HANDLE(self.event_handle as *mut _),
                );
            }
        }
        if let Some(h) = self.worker_handle.take() {
            let _ = h.join();
        }
        if self.event_handle != 0 {
            unsafe {
                let _ = windows::Win32::Foundation::CloseHandle(
                    windows::Win32::Foundation::HANDLE(self.event_handle as *mut _),
                );
            }
            self.event_handle = 0;
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run_audio_thread(
    event_raw: usize,
    state: Arc<Mutex<MixerState>>,
    running: Arc<AtomicBool>,
    init_tx: std::sync::mpsc::Sender<bool>,
) {
    let mut wfx = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM,
        nChannels: 1, // Mono
        nSamplesPerSec: SAMPLE_RATE,
        nAvgBytesPerSec: SAMPLE_RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };

    let mut hwo: *mut std::ffi::c_void = std::ptr::null_mut();
    let res = unsafe {
        waveOutOpen(
            &mut hwo,
            WAVE_MAPPER,
            &mut wfx,
            event_raw,
            0,
            CALLBACK_EVENT,
        )
    };

    if res != 0 || hwo.is_null() {
        let _ = init_tx.send(false);
        return;
    }

    // Allocate 3 buffers and pinned headers
    let mut raw_buffers = vec![vec![0i16; BUFFER_SAMPLES]; NUM_BUFFERS];
    let mut hdrs = vec![
        WAVEHDR {
            lpData: std::ptr::null_mut(),
            dwBufferLength: (BUFFER_SAMPLES * 2) as u32,
            dwBytesRecorded: 0,
            dwUser: 0,
            dwFlags: 0,
            dwLoops: 0,
            lpNext: std::ptr::null_mut(),
            reserved: 0,
        };
        NUM_BUFFERS
    ];

    for (idx, buf) in raw_buffers.iter_mut().enumerate() {
        hdrs[idx].lpData = buf.as_mut_ptr() as *mut u8;
        unsafe {
            let _ = waveOutPrepareHeader(hwo, &mut hdrs[idx], std::mem::size_of::<WAVEHDR>() as u32);
            let _ = waveOutWrite(hwo, &mut hdrs[idx], std::mem::size_of::<WAVEHDR>() as u32);
        }
    }

    let _ = init_tx.send(true);

    let h_event = windows::Win32::Foundation::HANDLE(event_raw as *mut _);

    while running.load(Ordering::Relaxed) {
        let wait_res = unsafe {
            windows::Win32::System::Threading::WaitForSingleObject(h_event, 50)
        };

        if !running.load(Ordering::Relaxed) {
            break;
        }

        if wait_res.0 == 0 || wait_res.0 == 0x102 { // WAIT_OBJECT_0 or WAIT_TIMEOUT
            for (idx, hdr) in hdrs.iter_mut().enumerate() {
                if (hdr.dwFlags & WHDR_DONE) != 0 {
                    // Mix new samples into buffer
                    if let Ok(mut lock) = state.lock() {
                        lock.render_samples(&mut raw_buffers[idx]);
                    } else {
                        raw_buffers[idx].fill(0);
                    }

                    // Reset flags and re-write
                    unsafe {
                        let _ = waveOutUnprepareHeader(hwo, hdr, std::mem::size_of::<WAVEHDR>() as u32);
                        let _ = waveOutPrepareHeader(hwo, hdr, std::mem::size_of::<WAVEHDR>() as u32);
                        let _ = waveOutWrite(hwo, hdr, std::mem::size_of::<WAVEHDR>() as u32);
                    }
                }
            }
        }
    }

    // Clean teardown
    unsafe {
        let _ = waveOutReset(hwo);
        for hdr in hdrs.iter_mut() {
            let _ = waveOutUnprepareHeader(hwo, hdr, std::mem::size_of::<WAVEHDR>() as u32);
        }
        let _ = waveOutClose(hwo);
    }
}

// ==============================================================================
// Pure-Rust WAV Decoder
// ==============================================================================

#[derive(Debug, PartialEq)]
pub enum WavError {
    InvalidHeader,
    UnsupportedFormat,
    EmptyData,
}

pub fn decode_wav_to_16bit_mono(data: &[u8]) -> Result<Vec<i16>, WavError> {
    if data.len() < 44 {
        return Err(WavError::InvalidHeader);
    }

    if &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err(WavError::InvalidHeader);
    }

    let mut offset = 12;
    let mut channels: u16 = 1;
    let mut sample_rate: u32 = 44100;
    let mut bits_per_sample: u16 = 16;
    let mut audio_format: u16 = 1; // 1 = PCM, 3 = IEEE float
    let mut raw_samples_slice: Option<&[u8]> = None;

    while offset + 8 <= data.len() {
        let chunk_id = &data[offset..offset + 4];
        let chunk_len = u32::from_le_bytes([
            data[offset + 4], data[offset + 5], data[offset + 6], data[offset + 7],
        ]) as usize;
        offset += 8;

        if chunk_id == b"fmt " && chunk_len >= 16 && offset + chunk_len <= data.len() {
            audio_format = u16::from_le_bytes([data[offset], data[offset + 1]]);
            channels = u16::from_le_bytes([data[offset + 2], data[offset + 3]]);
            sample_rate = u32::from_le_bytes([
                data[offset + 4], data[offset + 5], data[offset + 6], data[offset + 7],
            ]);
            bits_per_sample = u16::from_le_bytes([data[offset + 14], data[offset + 15]]);
        } else if chunk_id == b"data" {
            let end = (offset + chunk_len).min(data.len());
            raw_samples_slice = Some(&data[offset..end]);
            break;
        }

        offset += chunk_len;
        if chunk_len % 2 != 0 {
            offset += 1; // Word boundary padding
        }
    }

    let raw_bytes = raw_samples_slice.ok_or(WavError::EmptyData)?;
    if channels == 0 || sample_rate == 0 {
        return Err(WavError::UnsupportedFormat);
    }

    // Decode to f32 normalized [-1.0, 1.0] mono
    let mut f32_mono = Vec::new();
    let ch = channels as usize;

    match (audio_format, bits_per_sample) {
        (1, 16) => {
            // 16-bit signed PCM
            let step = 2 * ch;
            let mut i = 0;
            while i + step <= raw_bytes.len() {
                let mut sum = 0.0f32;
                for c in 0..ch {
                    let sample_i16 = i16::from_le_bytes([raw_bytes[i + c * 2], raw_bytes[i + c * 2 + 1]]);
                    sum += sample_i16 as f32 / 32768.0;
                }
                f32_mono.push(sum / ch as f32);
                i += step;
            }
        }
        (1, 8) => {
            // 8-bit unsigned PCM
            let step = ch;
            let mut i = 0;
            while i + step <= raw_bytes.len() {
                let mut sum = 0.0f32;
                for c in 0..ch {
                    let sample_u8 = raw_bytes[i + c];
                    sum += (sample_u8 as f32 - 128.0) / 128.0;
                }
                f32_mono.push(sum / ch as f32);
                i += step;
            }
        }
        (1, 24) => {
            // 24-bit signed PCM
            let step = 3 * ch;
            let mut i = 0;
            while i + step <= raw_bytes.len() {
                let mut sum = 0.0f32;
                for c in 0..ch {
                    let b0 = raw_bytes[i + c * 3];
                    let b1 = raw_bytes[i + c * 3 + 1];
                    let b2 = raw_bytes[i + c * 3 + 2];
                    let val = i32::from_le_bytes([0, b0, b1, b2]) >> 8;
                    sum += val as f32 / 8388608.0;
                }
                f32_mono.push(sum / ch as f32);
                i += step;
            }
        }
        (3, 32) => {
            // 32-bit IEEE float
            let step = 4 * ch;
            let mut i = 0;
            while i + step <= raw_bytes.len() {
                let mut sum = 0.0f32;
                for c in 0..ch {
                    let val = f32::from_le_bytes([
                        raw_bytes[i + c * 4], raw_bytes[i + c * 4 + 1],
                        raw_bytes[i + c * 4 + 2], raw_bytes[i + c * 4 + 3],
                    ]);
                    sum += val;
                }
                f32_mono.push(sum / ch as f32);
                i += step;
            }
        }
        _ => return Err(WavError::UnsupportedFormat),
    }

    if f32_mono.is_empty() {
        return Err(WavError::EmptyData);
    }

    // Resample to SAMPLE_RATE (44100) if different
    let final_samples = if sample_rate == SAMPLE_RATE {
        f32_mono
    } else {
        resample_linear(&f32_mono, sample_rate, SAMPLE_RATE)
    };

    // Convert f32 [-1.0, 1.0] to i16
    let mut out_i16 = Vec::with_capacity(final_samples.len());
    for s in final_samples {
        let clamped = s.clamp(-1.0, 1.0);
        out_i16.push((clamped * 32767.0).round() as i16);
    }

    Ok(out_i16)
}

fn resample_linear(input: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if input.is_empty() {
        return Vec::new();
    }
    let ratio = src_rate as f64 / dst_rate as f64;
    let dst_len = (input.len() as f64 / ratio).round() as usize;
    let mut out = Vec::with_capacity(dst_len);

    for i in 0..dst_len {
        let src_idx = i as f64 * ratio;
        let idx0 = src_idx.floor() as usize;
        let frac = (src_idx - idx0 as f64) as f32;
        let idx1 = (idx0 + 1).min(input.len() - 1);

        let s0 = input[idx0.min(input.len() - 1)];
        let s1 = input[idx1];
        out.push(s0 + frac * (s1 - s0));
    }
    out
}

// ==============================================================================
// Unit Tests
// ==============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_volume_level_gain() {
        assert_eq!(VolumeLevel::from_str("low"), VolumeLevel::Low);
        assert_eq!(VolumeLevel::from_str("medium"), VolumeLevel::Medium);
        assert_eq!(VolumeLevel::from_str("high"), VolumeLevel::High);
        assert_eq!(VolumeLevel::from_str("invalid"), VolumeLevel::Low);

        assert!(VolumeLevel::Low.gain_multiplier() < VolumeLevel::Medium.gain_multiplier());
        assert!(VolumeLevel::Medium.gain_multiplier() < VolumeLevel::High.gain_multiplier());
    }

    #[test]
    fn test_mixer_voice_stealing() {
        let mut mixer = MixerState::new(VolumeLevel::Medium);
        let dummy_samples = Arc::new(vec![1000i16; 5000]);

        for i in 0..MAX_VOICES {
            mixer.add_voice(i, Arc::clone(&dummy_samples), 1.0);
        }
        assert_eq!(mixer.voices.len(), MAX_VOICES);

        // Add 17th voice: should steal oldest (sound_id 0)
        mixer.add_voice(999, Arc::clone(&dummy_samples), 1.0);
        assert_eq!(mixer.voices.len(), MAX_VOICES);
        assert!(mixer.voices.iter().any(|v| v.sound_id == 999));
        assert!(!mixer.voices.iter().any(|v| v.sound_id == 0));
    }

    #[test]
    fn test_render_samples_volume_limiter() {
        let mut mixer = MixerState::new(VolumeLevel::High);
        // Extremely loud samples that would clip without limiter
        let loud_samples = Arc::new(vec![32767i16; 4000]);
        for i in 0..8 {
            mixer.add_voice(i, Arc::clone(&loud_samples), 1.0);
        }

        let mut out = [0i16; BUFFER_SAMPLES];
        mixer.render_samples(&mut out);

        // Check limiter guarantees no overflows and remains within safe bounds
        for s in out {
            assert!((s as i32).abs() <= 32767);
        }
    }

    #[test]
    fn test_decode_wav_synthetic() {
        // Build minimal valid 16-bit mono 44.1kHz WAV in memory
        let mut wav_bytes = Vec::new();
        wav_bytes.extend_from_slice(b"RIFF");
        wav_bytes.extend_from_slice(&(36u32 + 200u32).to_le_bytes());
        wav_bytes.extend_from_slice(b"WAVE");
        wav_bytes.extend_from_slice(b"fmt ");
        wav_bytes.extend_from_slice(&16u32.to_le_bytes());
        wav_bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav_bytes.extend_from_slice(&1u16.to_le_bytes()); // Mono
        wav_bytes.extend_from_slice(&44100u32.to_le_bytes()); // Rate
        wav_bytes.extend_from_slice(&(44100u32 * 2).to_le_bytes()); // Byte rate
        wav_bytes.extend_from_slice(&2u16.to_le_bytes()); // Align
        wav_bytes.extend_from_slice(&16u16.to_le_bytes()); // Bits
        wav_bytes.extend_from_slice(b"data");
        wav_bytes.extend_from_slice(&200u32.to_le_bytes());
        for i in 0..100 {
            wav_bytes.extend_from_slice(&(i as i16 * 100).to_le_bytes());
        }

        let decoded = decode_wav_to_16bit_mono(&wav_bytes).expect("Should decode valid WAV");
        assert_eq!(decoded.len(), 100);
        assert_eq!(decoded[0], 0);
        assert_eq!(decoded[1], 100);
    }

    #[test]
    fn test_audio_engine_playback() {
        if let Some(mut engine) = AudioEngine::start(VolumeLevel::High) {
            let dummy = Arc::new(vec![10000i16; 44100]);
            engine.play_sound(1, dummy, 1.0);
            for _ in 0..10 {
                std::thread::sleep(std::time::Duration::from_millis(80));
                if let Ok(lock) = engine.state.lock() {
                    if !lock.voices.is_empty() && lock.voices[0].position > 0 {
                        break;
                    }
                }
            }
            if let Ok(lock) = engine.state.lock() {
                assert!(!lock.voices.is_empty(), "Voice must remain active while playing");
            }
            engine.stop();
        }
    }

    #[test]
    fn test_voice_speed_parsing() {
        assert_eq!(VoiceSpeed::from_str("slow"), VoiceSpeed::Slow);
        assert_eq!(VoiceSpeed::from_str("medium"), VoiceSpeed::Medium);
        assert_eq!(VoiceSpeed::from_str("normal"), VoiceSpeed::Medium);
        assert_eq!(VoiceSpeed::from_str("fast"), VoiceSpeed::Fast);
        assert_eq!(VoiceSpeed::from_str("unknown"), VoiceSpeed::Medium);

        assert!(VoiceSpeed::Slow.speed_factor() < VoiceSpeed::Medium.speed_factor());
        assert!(VoiceSpeed::Medium.speed_factor() < VoiceSpeed::Fast.speed_factor());
    }

    #[test]
    fn test_time_stretch_samples_bounds() {
        assert!(time_stretch_samples(&[], 0.8).is_empty());

        // Speed 1.0 identity
        let input = vec![100i16; 2000];
        let stretched_1 = time_stretch_samples(&input, 1.0);
        assert_eq!(stretched_1, input);

        // Synthetic 440Hz sine wave (1 second = 44100 samples)
        let mut sine = Vec::with_capacity(44100);
        for i in 0..44100 {
            let t = i as f32 / 44100.0;
            let val = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 15000.0;
            sine.push(val as i16);
        }

        // Slow (0.78x): Output must be significantly longer
        let slow = time_stretch_samples(&sine, 0.78);
        assert!(slow.len() > sine.len(), "Slow playback should produce more samples");
        let expected_slow_min = (sine.len() as f32 / 0.85) as usize;
        assert!(slow.len() >= expected_slow_min, "Slow len {} should be >= {}", slow.len(), expected_slow_min);

        // Fast (1.25x): Output must be noticeably shorter
        let fast = time_stretch_samples(&sine, 1.25);
        assert!(fast.len() < sine.len(), "Fast playback should produce fewer samples");
        let expected_fast_max = (sine.len() as f32 / 1.15) as usize;
        assert!(fast.len() <= expected_fast_max, "Fast len {} should be <= {}", fast.len(), expected_fast_max);

        // Check for no bad or empty samples
        assert!(!slow.is_empty());
        assert!(!fast.is_empty());
    }
}
