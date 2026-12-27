//! The default output device through cpal (feature `device`), the sink every
//! native host opens.
//!
//! Strictly RT-safe: the audio hardware callback owns the [`Mixer`] directly
//! (0 mutex locks), drains packets through the lock-free [`AudioRtBus`] SPSC
//! ring, renders into a pre-allocated fixed scratch buffer in `RT_MAX_BLOCK`
//! chunks (0 heap allocations), and offloads any chunk/codec decode misses to
//! [`AudioDecodeWorker`] (0 blocking I/O).

use crate::mixer::RT_MAX_BLOCK;
use crate::rt::{AudioDecodeWorker, AudioRtBus, AudioRtTelemetry};
use crate::{AudioLink, Clock, MixStats, Mixer};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::io::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub struct DeviceSink {
    _stream: cpal::Stream,
    _decode_worker: AudioDecodeWorker,
    telemetry: Arc<AudioRtTelemetry>,
    link: AudioLink,
    sample_rate: u32,
    name: String,
    /// The device's own latency in seconds (f64 bits), measured each callback.
    device_latency: Arc<AtomicU64>,
    /// The free mixer's buffer in front of the device, in frames.
    buffer_frames: u32,
}

/// The seconds a callback's samples wait before they play: its playback
/// instant less its callback instant (0 when the host cannot tell).
fn callback_latency(info: &cpal::OutputCallbackInfo) -> f64 {
    let t = info.timestamp();
    t.playback
        .duration_since(&t.callback)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// Strictly 0-lock, 0-allocation RT hardware callback body.
fn fill<T: cpal::SizedSample + cpal::FromSample<f32>>(
    out: &mut [T],
    channels: usize,
    mixer: &mut Mixer,
    scratch: &mut [f32],
) {
    let channels = channels.max(1);
    mixer.pump_rt();
    let max_frames = (scratch.len() / 2).max(1);
    for chunk in out.chunks_mut(max_frames * channels) {
        let frames = chunk.len() / channels;
        let stereo = &mut scratch[..frames * 2];
        mixer.render(stereo);
        for (f, frame) in chunk.chunks_exact_mut(channels).enumerate() {
            let (l, r) = (stereo[f * 2], stereo[f * 2 + 1]);
            for (c, s) in frame.iter_mut().enumerate() {
                let v = match (channels, c) {
                    (1, _) => 0.5 * (l + r),
                    (_, 0) => l,
                    (_, 1) => r,
                    _ => 0.0,
                };
                *s = T::from_sample(v);
            }
        }
    }
}

impl DeviceSink {
    pub fn open(link: &AudioLink) -> Result<DeviceSink, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or("no default audio output device")?;
        let name = device
            .description()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|_| "default".into());
        let supported = device
            .default_output_config()
            .map_err(|e| format!("output config: {e}"))?;
        let config = supported.config();
        let channels = usize::from(config.channels);
        let sample_rate = config.sample_rate;
        // 40 ms of latency absorbs the engine thread's frame jitter.
        let buffer_frames = sample_rate / 25;
        let (sim_tx, rt_ep, decode_ep, telemetry) = AudioRtBus::split(link.atomic_stats());
        let decode_worker = AudioDecodeWorker::spawn(decode_ep);
        let mut mixer = Mixer::for_rt(
            link,
            sample_rate,
            Clock::Free {
                latency_frames: buffer_frames,
            },
            rt_ep,
        );
        let device_latency = Arc::new(AtomicU64::new(0f64.to_bits()));
        // A full stderr loses the line; `eprintln!` would panic.
        let err = |e: cpal::StreamError| {
            let _ = writeln!(std::io::stderr(), "og-audio: output stream error: {e}");
        };
        let mut scratch = vec![0.0f32; RT_MAX_BLOCK * 2].into_boxed_slice();
        macro_rules! build_stream {
            ($ty:ty) => {{
                let lat = device_latency.clone();
                device.build_output_stream::<$ty, _, _>(
                    &config,
                    move |out, info| {
                        lat.store(callback_latency(info).to_bits(), Ordering::Relaxed);
                        fill(out, channels, &mut mixer, &mut scratch)
                    },
                    err,
                    None,
                )
            }};
        }
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => build_stream!(f32),
            cpal::SampleFormat::F64 => build_stream!(f64),
            cpal::SampleFormat::I8 => build_stream!(i8),
            cpal::SampleFormat::I16 => build_stream!(i16),
            cpal::SampleFormat::I24 => build_stream!(cpal::I24),
            cpal::SampleFormat::I32 => build_stream!(i32),
            cpal::SampleFormat::U8 => build_stream!(u8),
            cpal::SampleFormat::U16 => build_stream!(u16),
            cpal::SampleFormat::U32 => build_stream!(u32),
            other => return Err(format!("unsupported device sample format {other:?}")),
        }
        .map_err(|e| format!("output stream: {e}"))?;
        stream.play().map_err(|e| format!("play: {e}"))?;
        // Attach the simulation side only after the hardware stream is playing
        // so failed opens never leave the link wired to a dead RT bus.
        link.attach_rt(sim_tx);
        Ok(DeviceSink {
            _stream: stream,
            _decode_worker: decode_worker,
            telemetry,
            link: link.clone(),
            sample_rate,
            name,
            device_latency,
            buffer_frames,
        })
    }

    /// Seconds from a sample's tick to the speaker: the mixer's buffer and the device's latency.
    pub fn latency(&self) -> f64 {
        f64::from(self.buffer_frames) / f64::from(self.sample_rate.max(1))
            + f64::from_bits(self.device_latency.load(Ordering::Relaxed))
    }

    /// The mixer's counters (lock-free atomic read).
    pub fn stats(&self) -> MixStats {
        self.telemetry.stats.load().unwrap_or_default()
    }

    /// The device's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// The link it plays.
    pub fn link(&self) -> &AudioLink {
        &self.link
    }
}

impl Drop for DeviceSink {
    fn drop(&mut self) {
        self.link.detach();
    }
}

/// Optional real-time microphone capture (`cpal` default input device -> lock-free
/// `rtrb` mono `f32` ring + energy-based VAD). Zero locks and zero allocations in the
/// input callback.
pub struct DeviceInput {
    _stream: cpal::Stream,
    consumer: rtrb::Consumer<f32>,
    sample_rate: u32,
    voice_active: Arc<AtomicBool>,
}

const VAD_RMS_THRESHOLD: f32 = 0.015;

fn push_mono<T: cpal::SizedSample>(
    data: &[T],
    channels: usize,
    prod: &mut rtrb::Producer<f32>,
    vad: &AtomicBool,
) where
    f32: cpal::FromSample<T>,
{
    let ch = channels.max(1);
    let mut sum_sq = 0.0f32;
    let mut count = 0usize;
    for frame in data.chunks_exact(ch) {
        let mut mono = 0.0f32;
        for &s in frame {
            mono += <f32 as cpal::FromSample<T>>::from_sample_(s);
        }
        mono /= ch as f32;
        sum_sq += mono * mono;
        count += 1;
        let _ = prod.push(mono);
    }
    if count > 0 {
        let rms = (sum_sq / count as f32).sqrt();
        vad.store(rms >= VAD_RMS_THRESHOLD, Ordering::Relaxed);
    }
}

impl DeviceInput {
    /// Opens the host's default audio input device and begins streaming mono `f32` PCM.
    pub fn open() -> Result<DeviceInput, String> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or("no default audio input device")?;
        let supported = device
            .default_input_config()
            .map_err(|e| format!("input config: {e}"))?;
        let config = supported.config();
        let channels = usize::from(config.channels);
        let sample_rate = config.sample_rate;
        let (mut prod, cons) = rtrb::RingBuffer::<f32>::new((sample_rate as usize * 2).max(4096));
        let voice_active = Arc::new(AtomicBool::new(false));
        let vad = voice_active.clone();
        let err = |e: cpal::StreamError| {
            let _ = writeln!(std::io::stderr(), "og-audio: input stream error: {e}");
        };
        macro_rules! build_in {
            ($ty:ty) => {{
                let vad = vad.clone();
                device.build_input_stream::<$ty, _, _>(
                    &config,
                    move |data: &[$ty], _| push_mono(data, channels, &mut prod, &vad),
                    err,
                    None,
                )
            }};
        }
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => build_in!(f32),
            cpal::SampleFormat::I16 => build_in!(i16),
            cpal::SampleFormat::U16 => build_in!(u16),
            cpal::SampleFormat::I32 => build_in!(i32),
            other => return Err(format!("unsupported input sample format {other:?}")),
        }
        .map_err(|e| format!("input stream: {e}"))?;
        stream.play().map_err(|e| format!("input play: {e}"))?;
        Ok(DeviceInput {
            _stream: stream,
            consumer: cons,
            sample_rate,
            voice_active,
        })
    }

    /// Reads up to `max_samples` captured mono `f32` samples without blocking,
    /// returning `(samples, sample_rate, voice_active)`.
    pub fn read(&mut self, max_samples: usize) -> (Vec<f32>, u32, bool) {
        let cap = max_samples.min(self.consumer.slots());
        let mut out = Vec::with_capacity(cap);
        for _ in 0..cap {
            if let Ok(s) = self.consumer.pop() {
                out.push(s);
            } else {
                break;
            }
        }
        (
            out,
            self.sample_rate,
            self.voice_active.load(Ordering::Relaxed),
        )
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn voice_active(&self) -> bool {
        self.voice_active.load(Ordering::Relaxed)
    }
}
