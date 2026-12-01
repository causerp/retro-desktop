//! cpal audio stream setup, sinc resampling, and pitch-preserving
//! time-stretch.
//!
//! Normal playback (tempo == 1.0) is resampled by rubato 5.x's
//! `Async::new_sinc` resampler, with a proportional dynamic-rate-control
//! (DRC) loop that nudges the ratio by at most +/-0.5 % per frame to
//! keep the ring buffer at 50 % fill. This is what compensates for the
//! clock drift between the emulated console's crystal and the host's
//! audio device; it is the same architecture RetroArch uses.
//!
//! `AudioSettings::hq_resampler` (Settings -> Audio) selects between
//! this sinc path and linear interpolation. It is togglable mid-game
//! through `AudioSink::set_hq_resampler`; on toggle, both resampler
//! pipelines are reset so the switch is glitch-free.
//!
//! Fast-forward (tempo != 1.0) and rewind always use linear
//! resampling, independent of the setting.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::SampleFormat;
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;
use rubato::audioadapter_buffers::direct::SequentialSliceOfVecs;
use rubato::{
    Adjustable, Async, FixedAsync, Resampler, SincInterpolationParameters, SincInterpolationType,
    WindowFunction,
};
use std::num::{NonZeroU16, NonZeroU32};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Input chunk size for the sinc resampler. ~2.9 ms of buffering at
/// 44.1 kHz, plus the sinc filter's group delay, on top of the 21 ms
/// cpal buffer. Total added latency for normal playback is well inside
/// what gameplay tolerates.
const RESAMPLER_CHUNK: usize = 128;

/// Relative headroom declared to the resampler. Multiplier >= 1.0:
/// 1.01 means the ratio can move by +/-1 %. The DRC controller clamps
/// its own correction to `DRC_MAX_CORRECTION`, well inside this bound.
const RESAMPLER_MAX_RELATIVE: f64 = 1.01;

/// DRC proportional gain and clamp. The controller writes at most
/// +/-0.5 % of the base ratio per frame; that is below the ~1 %
/// threshold of audible pitch shift. Gain is deliberately low: the
/// fill measurement lags the ratio update by 2-3 frames, and a higher
/// gain overshoots at 60 Hz, producing a subtle frame-rate tremolo on
/// bright transients (ring sounds, cymbal hits).
const DRC_MAX_CORRECTION: f64 = 0.005;
const DRC_GAIN: f64 = 0.02;

/// Startup prefill: ~30 ms of silence into the ring buffer before the
/// device starts draining it. Prevents the crackle that otherwise
/// occurs while the pipeline warms up (empty buffer, sinc group delay,
/// and DRC catching up from fill=0). Capped so it never exceeds half
/// the ring buffer, regardless of configured latency.
const PREFILL_SECONDS: f64 = 0.03;

/// Linear gain ramp applied on pause/resume and stream startup. A
/// hard mute/unmute produces a click; 10 ms is short enough to feel
/// immediate but long enough to avoid a discontinuity.
const FADE_SECONDS: f64 = 0.010;

fn resampler_params() -> SincInterpolationParameters {
    SincInterpolationParameters {
        sinc_len: 128,
        f_cutoff: Some(0.95),
        oversampling_factor: 32,
        interpolation: SincInterpolationType::Cubic,
        window: WindowFunction::BlackmanHarris2,
    }
}

fn build_resampler(ratio: f64) -> Async<f32> {
    Async::<f32>::new_sinc(
        ratio,
        RESAMPLER_MAX_RELATIVE,
        &resampler_params(),
        RESAMPLER_CHUNK,
        2,
        FixedAsync::Input,
    )
    .expect(
        "Async::new_sinc with validated ratio, constant params, \
         constant chunk_size, and 2 channels must succeed",
    )
}

/// Allocate planar stereo output buffers sized to the resampler's
/// maximum per-call output. Sized once per resampler build.
fn allocate_out_buffer(resampler: &Async<f32>) -> Vec<Vec<f32>> {
    let frames = resampler.output_frames_max();
    vec![vec![0.0f32; frames], vec![0.0f32; frames]]
}

pub struct AudioStream {
    _stream: cpal::Stream,
}

#[derive(Clone)]
pub struct AudioSink {
    producer: Arc<Mutex<ringbuf::HeapProd<f32>>>,
    source_rate: Arc<Mutex<f64>>,
    target_rate: f64,
    /// Accumulator used only by the WSOLA resampler (`feed_resampler`).
    accum: Arc<Mutex<f64>>,
    muted: Arc<AtomicBool>,
    tempo: Arc<Mutex<f32>>,
    pitch_preserved: Arc<AtomicBool>,
    timestretch: Arc<Mutex<Option<wsola::TimeStretch>>>,
    ts_out: Arc<Mutex<Vec<f32>>>,
    /// Normal-playback resampler (tempo == 1.0). Only invoked when
    /// `hq_resampler` is true.
    resampler: Arc<Mutex<Async<f32>>>,
    /// Pre-allocated output buffers for the resampler, planar stereo,
    /// each `output_frames_max()` long. Rebuilt when the resampler is.
    out_buffer: Arc<Mutex<Vec<Vec<f32>>>>,
    /// Interleaved input awaiting a full `RESAMPLER_CHUNK`. Buffered
    /// between `push_samples` calls until the chunk is ready.
    input_buffer: Arc<Mutex<Vec<[f32; 2]>>>,
    /// Ring buffer capacity, for the DRC fill target (50 %).
    ring_capacity: usize,
    /// Live selection between the sinc path and linear interpolation.
    /// Shared with the IPC toggle handler; read on every `push_samples`
    /// call so mid-game changes take effect immediately.
    hq_resampler: Arc<AtomicBool>,
    /// Previous input frame for the linear-interpolation resampler.
    /// `None` on stream start or after a source-rate change.
    prev_input: Arc<Mutex<Option<[f32; 2]>>>,
    /// Next output position, in absolute input frames.
    output_pos: Arc<Mutex<f64>>,
    /// Monotonic count of input frames seen since the last reset.
    input_index: Arc<AtomicU64>,
}

impl AudioSink {
    pub fn set_source_rate(&self, rate: f64) {
        if rate <= 0.0 {
            return;
        }
        let mut sr = self.source_rate.lock().unwrap();
        let old = *sr;
        let changed = (old - rate).abs() > 1.0;
        *sr = rate;
        drop(sr);

        log::info!(
            "audio: source_rate={} (was {}, target={}, changed={}, hq_resampler={})",
            rate,
            old,
            self.target_rate,
            changed,
            self.hq_resampler.load(Ordering::Relaxed)
        );

        if changed {
            let ratio = self.target_rate / rate;
            *self.input_buffer.lock().unwrap() = Vec::new();
            *self.accum.lock().unwrap() = 0.0;
            *self.prev_input.lock().unwrap() = None;
            *self.output_pos.lock().unwrap() = 0.0;
            self.input_index.store(0, Ordering::Relaxed);
            let new_resampler = build_resampler(ratio);
            let new_out = allocate_out_buffer(&new_resampler);
            *self.out_buffer.lock().unwrap() = new_out;
            *self.resampler.lock().unwrap() = new_resampler;
        }

        if self.pitch_preserved.load(Ordering::Relaxed) {
            self.rebuild_timestretch();
        }
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    pub fn set_tempo(&self, tempo: f32) {
        if tempo <= 0.0 || !tempo.is_finite() {
            return;
        }
        *self.tempo.lock().unwrap() = tempo;
        if let Some(ts) = self.timestretch.lock().unwrap().as_mut() {
            ts.set_tempo(tempo);
        }
    }

    pub fn set_pitch_preserved(&self, preserved: bool) {
        let was = self.pitch_preserved.swap(preserved, Ordering::Relaxed);
        if was == preserved {
            return;
        }
        *self.timestretch.lock().unwrap() = None;
        if preserved {
            self.rebuild_timestretch();
        }
    }

    /// Switch between the sinc resampler and linear interpolation
    /// mid-stream. Both pipelines are reset so the first samples on
    /// the new path do not carry stale interpolation state.
    pub fn set_hq_resampler(&self, hq: bool) {
        let was = self.hq_resampler.swap(hq, Ordering::Relaxed);
        if was == hq {
            return;
        }
        log::info!("audio: hq_resampler -> {}", hq);
        *self.input_buffer.lock().unwrap() = Vec::new();
        *self.prev_input.lock().unwrap() = None;
        *self.output_pos.lock().unwrap() = 0.0;
        self.input_index.store(0, Ordering::Relaxed);
    }

    fn rebuild_timestretch(&self) {
        let sr = *self.source_rate.lock().unwrap();
        let sr_nz = NonZeroU32::new(sr as u32)
            .or_else(|| NonZeroU32::new(44100))
            .unwrap();
        let ch = NonZeroU16::new(2).unwrap();
        match wsola::TimeStretch::new(sr_nz, ch) {
            Ok(mut ts) => {
                ts.set_tempo(*self.tempo.lock().unwrap());
                *self.timestretch.lock().unwrap() = Some(ts);
                *self.ts_out.lock().unwrap() = Vec::new();
            }
            Err(_) => {
                log::warn!("WSOLA init failed for rate {}", sr);
                *self.timestretch.lock().unwrap() = None;
            }
        }
    }

    pub fn push_samples(&self, samples: &[i16]) {
        if samples.len() < 2 || self.muted.load(Ordering::Relaxed) {
            return;
        }
        let tempo = *self.tempo.lock().unwrap();
        let source_rate = *self.source_rate.lock().unwrap();

        if (tempo - 1.0).abs() < 0.001 {
            if self.hq_resampler.load(Ordering::Relaxed) {
                self.push_normal(samples);
            } else {
                self.push_linear(samples, self.target_rate / source_rate);
            }
        } else if self.pitch_preserved.load(Ordering::Relaxed) {
            self.push_wsola(samples, source_rate);
        } else {
            let ratio = self.target_rate / (source_rate * tempo as f64);
            self.push_linear(samples, ratio);
        }
    }

    /// Normal-playback path: sinc resampling with DRC feedback. Only
    /// reached at tempo == 1.0 with `hq_resampler == true`.
    fn push_normal(&self, samples: &[i16]) {
        let mut buf = self.input_buffer.lock().unwrap();
        let mut resampler = self.resampler.lock().unwrap();
        let mut prod = self.producer.lock().unwrap();
        let mut out_buf = self.out_buffer.lock().unwrap();

        buf.reserve(samples.len() / 2);
        for chunk in samples.as_chunks::<2>().0 {
            buf.push([chunk[0] as f32 / 32768.0, chunk[1] as f32 / 32768.0]);
        }

        while buf.len() >= RESAMPLER_CHUNK {
            let chunk: Vec<[f32; 2]> = buf.drain(..RESAMPLER_CHUNK).collect();
            let in_l: Vec<f32> = chunk.iter().map(|s| s[0]).collect();
            let in_r: Vec<f32> = chunk.iter().map(|s| s[1]).collect();
            let in_vecs = vec![in_l, in_r];

            let input = match SequentialSliceOfVecs::new(&in_vecs, 2, RESAMPLER_CHUNK) {
                Ok(a) => a,
                Err(e) => {
                    log::error!("rubato input adapter failed: {e}");
                    return;
                }
            };

            let out_frames = resampler.output_frames_next();
            let written = {
                let mut output = match SequentialSliceOfVecs::new_mut(&mut out_buf, 2, out_frames) {
                    Ok(a) => a,
                    Err(e) => {
                        log::error!("rubato output adapter failed: {e}");
                        return;
                    }
                };
                match resampler.process_into_buffer(&input, &mut output, None) {
                    Ok((_read, written)) => written,
                    Err(e) => {
                        log::error!("rubato.process_into_buffer failed: {e}");
                        return;
                    }
                }
            };

            for i in 0..written {
                let _ = prod.try_push(out_buf[0][i]);
                let _ = prod.try_push(out_buf[1][i]);
            }
        }

        let fill = prod.occupied_len() as f64;
        let target = self.ring_capacity as f64 * 0.5;
        if target > 0.0 {
            let correction = (-DRC_GAIN * (fill - target) / target)
                .clamp(-DRC_MAX_CORRECTION, DRC_MAX_CORRECTION);
            let base_ratio = self.target_rate / *self.source_rate.lock().unwrap();
            let desired_ratio = base_ratio * (1.0 + correction);
            if let Err(e) = resampler.set_resample_ratio(desired_ratio, true) {
                log::debug!("DRC ratio update failed: {e}");
            }
        }
    }

    /// Linear-interpolation resampler. Used for:
    /// - normal playback when `hq_resampler == false`
    /// - fast-forward when pitch preservation is off
    ///
    /// At `ratio == 1.0` the loop degenerates to a copy: each output
    /// frame equals the current input frame, no filtering.
    fn push_linear(&self, samples: &[i16], ratio: f64) {
        let mut prod = self.producer.lock().unwrap();
        if (ratio - 1.0).abs() < 0.001 {
            for chunk in samples.as_chunks::<2>().0 {
                let _ = prod.try_push(chunk[0] as f32 / 32768.0);
                let _ = prod.try_push(chunk[1] as f32 / 32768.0);
            }
            return;
        }

        let mut prev = self.prev_input.lock().unwrap();
        let mut pos = self.output_pos.lock().unwrap();
        let mut idx = self.input_index.load(Ordering::Relaxed);
        let increment = 1.0 / ratio;

        for chunk in samples.as_chunks::<2>().0 {
            let cur = [chunk[0] as f32 / 32768.0, chunk[1] as f32 / 32768.0];
            match *prev {
                None => {
                    if *pos <= 0.0 {
                        let _ = prod.try_push(cur[0]);
                        let _ = prod.try_push(cur[1]);
                        *pos += increment;
                    }
                }
                Some(p) => {
                    while *pos <= idx as f64 {
                        let frac = (*pos - (idx as f64 - 1.0)) as f32;
                        let l = p[0] * (1.0 - frac) + cur[0] * frac;
                        let r = p[1] * (1.0 - frac) + cur[1] * frac;
                        let _ = prod.try_push(l);
                        let _ = prod.try_push(r);
                        *pos += increment;
                    }
                }
            }
            *prev = Some(cur);
            idx += 1;
        }
        self.input_index.store(idx, Ordering::Relaxed);
    }

    fn push_wsola(&self, samples: &[i16], source_rate: f64) {
        let mut ts_guard = self.timestretch.lock().unwrap();
        let Some(ts) = ts_guard.as_mut() else {
            return;
        };

        let f32buf: Vec<f32> = samples.iter().map(|&s| s as f32 / 32768.0).collect();
        ts.push(&f32buf);

        let min_out = ts.min_output_buff_size();
        if min_out == 0 {
            return;
        }

        let mut out = self.ts_out.lock().unwrap();
        if out.len() != min_out {
            out.resize(min_out, 0.0);
        }

        let ratio = self.target_rate / source_rate;
        loop {
            match ts.pull(&mut out[..]) {
                Ok(n) if n > 0 => self.feed_resampler(&out[..n], ratio),
                _ => break,
            }
        }
    }

    /// Nearest-neighbour resample of WSOLA output. Fast-forward with
    /// pitch preserved; WSOLA already band-limits, so the extra
    /// quality of interpolation is inaudible on top of that.
    fn feed_resampler(&self, samples: &[f32], ratio: f64) {
        let mut prod = self.producer.lock().unwrap();
        if (ratio - 1.0).abs() < 0.001 {
            for &s in samples {
                let _ = prod.try_push(s);
            }
            return;
        }
        let mut accum = self.accum.lock().unwrap();
        for chunk in samples.as_chunks::<2>().0 {
            *accum += ratio;
            while *accum >= 1.0 {
                *accum -= 1.0;
                let _ = prod.try_push(chunk[0]);
                let _ = prod.try_push(chunk[1]);
            }
        }
    }

    pub fn push_samples_reversed(&self, samples: &[i16]) {
        if samples.len() < 2 || self.muted.load(Ordering::Relaxed) {
            return;
        }
        let source_rate = *self.source_rate.lock().unwrap();
        let tempo = *self.tempo.lock().unwrap();
        let ratio = self.target_rate / (source_rate * tempo as f64);

        let mut prod = self.producer.lock().unwrap();
        let mut accum = self.accum.lock().unwrap();

        for chunk in samples.as_chunks::<2>().0.iter().rev() {
            let l = chunk[0] as f32 / 32768.0;
            let r = chunk[1] as f32 / 32768.0;
            *accum += ratio;
            while *accum >= 1.0 {
                *accum -= 1.0;
                let _ = prod.try_push(l);
                let _ = prod.try_push(r);
            }
        }
    }
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "netbsd",
))]
fn build_host(app_name: &str, app_icon_name: &str, media_name: Option<&str>) -> cpal::Host {
    let application = cpal::ApplicationInfo {
        name: app_name.to_string(),
        icon_name: Some(app_icon_name.to_string()),
    };

    match cpal::platform::PipeWireHost::with_application(application.clone()) {
        Ok(mut host) => {
            if let Err(e) = host.set_stream_metadata(cpal::StreamMetadata {
                name: media_name.map(|s| s.to_string()),
                role: Some(cpal::StreamRole::Game),
            }) {
                log::warn!("cpal: set_stream_metadata on PipeWire failed: {e}");
            }
            return host.into();
        }
        Err(e) => {
            log::debug!("cpal: native PipeWire host unavailable ({e}); trying PulseAudio");
        }
    }

    match cpal::platform::PulseAudioHost::with_application(application) {
        Ok(mut host) => {
            if let Err(e) = host.set_stream_metadata(cpal::StreamMetadata {
                name: media_name.map(|s| s.to_string()),
                role: Some(cpal::StreamRole::Game),
            }) {
                log::warn!("cpal: set_stream_metadata on PulseAudio failed: {e}");
            }
            return host.into();
        }
        Err(e) => {
            log::debug!("cpal: PulseAudio host unavailable ({e}); falling back to default");
        }
    }

    cpal::default_host()
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "netbsd",
)))]
fn build_host(_app_name: &str, _app_icon_name: &str, _media_name: Option<&str>) -> cpal::Host {
    cpal::default_host()
}

pub fn create_audio(
    buffer_frames: usize,
    app_name: &str,
    app_icon_name: &str,
    media_name: Option<&str>,
    pitch_preserved: bool,
    hq_resampler: bool,
) -> Option<(AudioStream, AudioSink)> {
    let host = build_host(app_name, app_icon_name, media_name);
    let device = host.default_output_device()?;
    let default_config = device.default_output_config().ok()?;

    if default_config.sample_format() != SampleFormat::F32 {
        log::warn!(
            "Audio device reports unsupported sample format: {:?}. Audio disabled.",
            default_config.sample_format()
        );
        return None;
    }

    let target_rate = default_config.sample_rate() as f64;
    let channels = default_config.channels() as usize;
    let config: cpal::StreamConfig = default_config.into();

    let buffer_size = buffer_frames.max(2048);
    let muted = Arc::new(AtomicBool::new(false));

    let prefill_frames = ((target_rate * PREFILL_SECONDS) as usize).min(buffer_size / 2);

    // Preferred: explicit ~21 ms OS buffer, to absorb scheduling jitter.
    // This fork's cpal takes an `Option<Duration>` and consumes
    // `StreamConfig` by value, so the fallback rebuilds both.
    let preferred_duration = Duration::from_secs_f64(1024.0 / target_rate);
    let (stream, producer) = {
        let rb = HeapRb::<f32>::new(buffer_size);
        let (mut prod, mut cons) = rb.split();
        for _ in 0..(prefill_frames * 2) {
            let _ = prod.try_push(0.0);
        }
        let muted_cb = muted.clone();
        let fade_step = (1.0 / (target_rate * FADE_SECONDS)) as f32;
        let mut gain = 0.0f32;
        let attempt = device.build_output_stream(
            config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let target = if muted_cb.load(Ordering::Relaxed) {
                    0.0
                } else {
                    1.0
                };
                for sample in data.iter_mut() {
                    let v = cons.try_pop().unwrap_or(0.0);
                    if gain < target {
                        gain = (gain + fade_step).min(target);
                    } else if gain > target {
                        gain = (gain - fade_step).max(target);
                    }
                    *sample = v * gain;
                }
            },
            |err| log::error!("Audio stream error: {}", err),
            Some(preferred_duration),
        );
        match attempt {
            Ok(s) => (s, prod),
            Err(e) => {
                log::warn!(
                    "Audio: preferred buffer {:?} rejected ({}); retrying with default",
                    preferred_duration,
                    e
                );
                let rb = HeapRb::<f32>::new(buffer_size);
                let (mut prod, mut cons) = rb.split();
                for _ in 0..(prefill_frames * 2) {
                    let _ = prod.try_push(0.0);
                }
                let muted_cb = muted.clone();
                let fade_step = (1.0 / (target_rate * FADE_SECONDS)) as f32;
                let mut gain = 0.0f32;
                let s = device
                    .build_output_stream(
                        config,
                        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                            let target = if muted_cb.load(Ordering::Relaxed) {
                                0.0
                            } else {
                                1.0
                            };
                            for sample in data.iter_mut() {
                                let v = cons.try_pop().unwrap_or(0.0);
                                if gain < target {
                                    gain = (gain + fade_step).min(target);
                                } else if gain > target {
                                    gain = (gain - fade_step).max(target);
                                }
                                *sample = v * gain;
                            }
                        },
                        |err| log::error!("Audio stream error: {}", err),
                        None,
                    )
                    .ok()?;
                (s, prod)
            }
        }
    };

    stream.play().ok()?;

    // Initial resampler at ratio 1.0. `set_source_rate` rebuilds it
    // when the first game loads, before any samples reach this path.
    // Constructed even when `hq_resampler == false` so the field is
    // valid; it is simply never invoked in that mode.
    let initial_resampler = build_resampler(1.0);
    let initial_out = allocate_out_buffer(&initial_resampler);

    log::info!(
        "Audio initialized: {} Hz, {} channel(s), F32, {} frames buffer ({} prefill), \
         pitch_preserved={}, hq_resampler={}",
        target_rate,
        channels,
        buffer_size,
        prefill_frames,
        pitch_preserved,
        hq_resampler
    );

    Some((
        AudioStream { _stream: stream },
        AudioSink {
            producer: Arc::new(Mutex::new(producer)),
            source_rate: Arc::new(Mutex::new(target_rate)),
            target_rate,
            accum: Arc::new(Mutex::new(0.0)),
            muted,
            tempo: Arc::new(Mutex::new(1.0)),
            pitch_preserved: Arc::new(AtomicBool::new(pitch_preserved)),
            timestretch: Arc::new(Mutex::new(None)),
            ts_out: Arc::new(Mutex::new(Vec::new())),
            resampler: Arc::new(Mutex::new(initial_resampler)),
            out_buffer: Arc::new(Mutex::new(initial_out)),
            input_buffer: Arc::new(Mutex::new(Vec::new())),
            ring_capacity: buffer_size,
            hq_resampler: Arc::new(AtomicBool::new(hq_resampler)),
            prev_input: Arc::new(Mutex::new(None)),
            output_pos: Arc::new(Mutex::new(0.0)),
            input_index: Arc::new(AtomicU64::new(0)),
        },
    ))
}
