//! Audio output of the web host (`crates/og-audio/src/lib.rs`). The mixer
//! runs here, in the engine Worker, driven by the world's tick: after each
//! frame's ticks the Worker calls `og_web_audio_pump`, which renders the PCM
//! those ticks cover and returns it; `packages/engine/src/web/audio.ts`
//! writes it into the SharedArrayBuffer ring the AudioWorklet reads (or posts
//! it to the worklet's port without cross-origin isolation).
//!
//! While a loading screen holds the world's clock a pump renders the real
//! time since the last one instead: the music plays on (`AudioLink::hold`).
//!
//! The sounds' QOA frames are decoded beside the tick, off this Worker
//! (og-audio's `decode.rs`): `web/audio-decoder.ts` takes the bank's jobs
//! after each pump (`og_web_audio_decode_jobs`), decodes them on a decoder
//! Worker and answers each (`og_web_audio_put_decoded`). A frame the mixer
//! reaches before its answer is decoded here, to the same samples.
//!
//! Opus blocks are decoded here instead (the decoder Worker's decoder is
//! QOA's), but never in a tick: each pump, after the frame's ticks and
//! their PCM, decodes at most [`OPUS_PACKETS_PER_PUMP`] queued packets
//! (`SoundBank::decode_opus_step`), a block spread over several frames,
//! so a long track costs a fraction of a millisecond a frame and the
//! mixer finds its next block decoded.
//!
//! Structured results use OGWire except `og_web_audio_pump` (a
//! Float32Array of interleaved stereo frames, empty when nothing is due),
//! `og_web_audio_close` (whether a mixer was open) and `og_web_audio_put_decoded`
//! (whether the answer was taken).

use og_api::wire::{self, HostAudioStats, WebAudioDecodeJob};
use og_audio::{Clock, Mixer};
use og_core::IdMap;
use og_runtime::host_impl::no_audio;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

struct WebAudio {
    link: og_audio::AudioLink,
    mixer: Mixer,
    pcm: Vec<f32>,
    /// Frames dropped to catch up a mixer that fell behind the ticks.
    skipped: u64,
    /// When the last pump was (ms).
    pumped: f64,
}

thread_local! {
    static OUTPUTS: RefCell<IdMap<u32, WebAudio>> = const { RefCell::new(IdMap::new()) };
}

/// Opus packets (20 ms of a track each) a pump decodes ahead: 80 ms of
/// audio a frame, nearly five times real time at 60 frames a second.
const OPUS_PACKETS_PER_PUMP: usize = 4;

/// The most audio the mixer may lag the world before it skips ahead (250 ms).
const MAX_BACKLOG_MS: u64 = 250;

/// The output latency the page reports (the AudioContext's `baseLatency`
/// and `outputLatency` and the worklet ring's buffer, in seconds), written to
/// og.Audio.outputLatency before the next tick: host input. A Result.
#[wasm_bindgen]
pub fn og_web_audio_latency(engine: u32, seconds: f64) -> Vec<u8> {
    wire::encode_result(og_runtime::set_audio_latency(engine, seconds))
}

/// Open engine `engine`'s mixer at `sample_rate` (the AudioContext's) and
/// attach it to the engine's command stream; the next tick resyncs it, so
/// what is already playing is heard. Replaces an open mixer. A Result.
#[wasm_bindgen]
pub fn og_web_audio_open(engine: u32, sample_rate: u32) -> Vec<u8> {
    let Some(link) = og_audio::link(engine) else {
        return no_audio(engine);
    };
    let rate = sample_rate.clamp(8_000, 192_000);
    let mixer = Mixer::for_link(&link, rate, Clock::Driven);
    link.attach();
    OUTPUTS.with(|o| {
        o.borrow_mut().insert(
            engine,
            WebAudio {
                link,
                mixer,
                pcm: Vec::new(),
                skipped: 0,
                pumped: crate::hooks::clock_ms(),
            },
        )
    });
    wire::encode_result(Ok(rate))
}

/// Render the audio of the ticks run since the last pump, at most
/// `max_frames` frames (the ring's free space): interleaved stereo f32. A
/// mixer more than 250 ms behind the world skips ahead first.
#[wasm_bindgen]
pub fn og_web_audio_pump(engine: u32, max_frames: u32) -> js_sys::Float32Array {
    OUTPUTS.with(|o| {
        let mut o = o.borrow_mut();
        let Some(out) = o.get_mut(&engine) else {
            return js_sys::Float32Array::new_with_length(0);
        };
        out.mixer.pump(&out.link);
        let tick = out.link.next_tick();
        let now = crate::hooks::clock_ms();
        let since =
            (now - std::mem::replace(&mut out.pumped, now)).clamp(0.0, MAX_BACKLOG_MS as f64);
        if out.link.held() {
            let frames = since * f64::from(out.mixer.desc().sample_rate) / 1000.0;
            out.pcm.clear();
            out.mixer.render_held(
                tick,
                (frames as usize).min(max_frames as usize),
                &mut out.pcm,
            );
            out.link.bank().decode_opus_step(OPUS_PACKETS_PER_PUMP);
            return js_sys::Float32Array::from(&out.pcm[..]);
        }
        let due = out.mixer.frames_until_tick(tick);
        let backlog = MAX_BACKLOG_MS * u64::from(out.mixer.desc().sample_rate) / 1000;
        if due > backlog {
            let skip = due - backlog;
            out.mixer.skip(skip as usize);
            out.skipped += skip;
        }
        out.pcm.clear();
        out.mixer
            .render_until_tick(tick, max_frames as usize, &mut out.pcm);
        out.link.bank().decode_opus_step(OPUS_PACKETS_PER_PUMP);
        js_sys::Float32Array::from(&out.pcm[..])
    })
}

/// The mixer's counters. A Result.
#[wasm_bindgen]
pub fn og_web_audio_stats(engine: u32) -> Vec<u8> {
    wire::encode_result(OUTPUTS.with(|o| match o.borrow().get(&engine) {
        Some(out) => {
            let s = out.mixer.stats();
            let d = out.link.bank().decode_stats();
            Ok(HostAudioStats {
                sample_rate: out.mixer.desc().sample_rate,
                frames: s.frames as f64,
                commands: s.commands as f64,
                voices: s.voices as f64,
                voices_peak: s.voices_peak as f64,
                late: s.late as f64,
                limited: s.limited as f64,
                skipped: Some(out.skipped as f64),
                dropped: out.link.dropped() as f64,
                behind: Some(out.mixer.frames_until_tick(out.link.next_tick()) as f64),
                decoded_ahead: d.ahead as f64,
                decode_misses: d.misses as f64,
                decode_queued: d.queued as f64,
                decode_in_flight: Some(d.in_flight as f64),
                ..Default::default()
            })
        }
        None => Err(format!(
            "engine {engine} has no open audio output (og_web_audio_open)"
        )),
    }))
}

/// Close the engine's mixer (the link stops queueing). Whether one was open.
#[wasm_bindgen]
pub fn og_web_audio_close(engine: u32) -> bool {
    OUTPUTS
        .with(|o| o.borrow_mut().remove(&engine))
        .is_some_and(|out| {
            out.link.detach();
            true
        })
}

/// Add a sound (a QOA file: a cooked sound's `qoa` section) to the engine's
/// bank. A Result of its handle, the number `AudioSource.sound` takes.
#[wasm_bindgen]
pub fn og_web_audio_insert_qoa(engine: u32, id: String, qoa: &[u8]) -> Vec<u8> {
    let Some(link) = og_audio::link(engine) else {
        return no_audio(engine);
    };
    wire::encode_result(
        link.bank()
            .insert_qoa(&id, qoa)
            .map_err(|e| e.reason().to_string()),
    )
}

/// Up to `max` of the engine's decode jobs (og-audio `decode.rs`: the
/// frames the decode-ahead and new sounds want), soonest needed first, for
/// the decoder Worker: OGWire List<WebAudioDecodeJob>, each containing a
/// one-frame QOA file. Empty for an engine without audio.
#[wasm_bindgen]
pub fn og_web_audio_decode_jobs(engine: u32, max: u32) -> Vec<u8> {
    let jobs: Vec<WebAudioDecodeJob> = og_audio::link(engine)
        .map(|link| {
            link.bank()
                .take_decode_jobs(max as usize)
                .into_iter()
                .map(|job| WebAudioDecodeJob {
                    key: job.key,
                    frame: job.frame,
                    qoa: job.qoa,
                })
                .collect()
        })
        .unwrap_or_default();
    wire::encode_value(&jobs)
}

/// The decoder Worker's answer to job `key`: the frame's interleaved
/// samples. Whether they were taken (false: a key not in flight, samples
/// of another length, an engine without audio).
#[wasm_bindgen]
pub fn og_web_audio_put_decoded(engine: u32, key: u32, samples: &[i16]) -> bool {
    og_audio::link(engine).is_some_and(|l| l.bank().put_decoded(key, samples))
}
