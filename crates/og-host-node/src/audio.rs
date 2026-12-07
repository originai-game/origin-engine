//! Audio output of the native host (`crates/og-audio/src/lib.rs`). An
//! engine's audio link (published by the runtime at engine
//! creation) is consumed by one sink per engine:
//!
//! - `null`: drains the command stream every pump and renders nothing, so a
//!   headless run keeps its queue empty and its stream deterministic;
//! - `capture`: renders the stream with a driven mixer up to the world's
//!   tick into memory; `og_node_audio_wav` returns it as a 16-bit WAV;
//! - `device` (feature `native-audio`): the default output device through
//!   cpal; the device callback drains the link and pulls the mixer itself,
//!   and measures the device's latency (its playback instant less its
//!   callback instant), which every pump reports to og.Audio.outputLatency
//!   with the mixer's own buffer. The null and capture sinks are driven to
//!   the tick: their latency is 0.
//!
//! Every member answers an OGWire Result
//! except `og_node_audio_wav` (a Buffer, empty when nothing was captured)
//! and `og_node_audio_close` (whether a sink was open).

// napi registers the exports outside `cfg(test)` only.
#![cfg_attr(test, allow(dead_code))]

use crate::wire::EnvScope;
use napi::Env;
use napi::bindgen_prelude::Buffer;
use napi_derive::napi;
use og_api::wire::{HostAudioStats, encode_result};
use og_audio::{HeadlessMode, HeadlessSink, SinkStats};
use og_runtime::host_impl::no_audio;
use std::cell::RefCell;
use std::collections::BTreeMap;

enum Sink {
    Headless(Box<HeadlessSink>),
    #[cfg(feature = "native-audio")]
    Device(og_audio::device::DeviceSink),
}

thread_local! {
    static SINKS: RefCell<BTreeMap<u32, Sink>> = const { RefCell::new(BTreeMap::new()) };
}

fn stats(engine: u32, mode: &str, s: &SinkStats, sample_rate: u32, dropped: u64) -> HostAudioStats {
    let decode = og_audio::link(engine)
        .map(|l| l.bank().decode_stats())
        .unwrap_or_default();
    HostAudioStats {
        mode: Some(mode.into()),
        sample_rate,
        packets: Some(s.packets as f64),
        commands: s.commands as f64,
        plays: Some(s.plays as f64),
        resyncs: Some(s.resyncs as f64),
        received_hash: Some(format!("{:016x}", s.received_hash)),
        frames: s.mix.frames as f64,
        voices: s.mix.voices as f64,
        voices_peak: s.mix.voices_peak as f64,
        late: s.mix.late as f64,
        limited: s.mix.limited as f64,
        dropped: dropped as f64,
        decoded_ahead: decode.ahead as f64,
        decode_misses: decode.misses as f64,
        decode_queued: decode.queued as f64,
        ..Default::default()
    }
}

/// Open engine `engine`'s audio sink: `mode` is `null`, `capture` or
/// `device`; `sample_rate` (capture; default 48000). Replaces an open sink.
/// A Result of the mode actually opened.
#[napi(js_name = "og_node_audio_open")]
pub fn og_node_audio_open(engine: u32, mode: String, sample_rate: Option<u32>) -> Buffer {
    let Some(link) = og_audio::link(engine) else {
        return no_audio(engine).into();
    };
    og_node_audio_close(engine);
    let sink = match mode.as_str() {
        "null" => Sink::Headless(Box::new(HeadlessSink::new(&link, HeadlessMode::Null))),
        "capture" => Sink::Headless(Box::new(HeadlessSink::new(
            &link,
            HeadlessMode::Capture {
                sample_rate: sample_rate.unwrap_or(48_000).clamp(8_000, 192_000),
            },
        ))),
        #[cfg(feature = "native-audio")]
        "device" => match og_audio::device::DeviceSink::open(&link) {
            Ok(d) => Sink::Device(d),
            Err(e) => return encode_result::<()>(Err(e)).into(),
        },
        #[cfg(not(feature = "native-audio"))]
        "device" => {
            return encode_result::<()>(Err(
                "this addon was built without the `native-audio` feature (cpal); use null or capture".into(),
            )).into();
        }
        other => {
            return encode_result::<()>(Err(format!(
                "unknown audio mode '{other}': null, capture or device"
            )))
            .into();
        }
    };
    SINKS.with(|s| s.borrow_mut().insert(engine, sink));
    encode_result(Ok(mode)).into()
}

/// Drain the engine's command stream into its sink and (capture) render up
/// to the world's tick. Call after every advance/frame. A Result of the
/// sink's stats.
#[napi(js_name = "og_node_audio_pump")]
pub fn og_node_audio_pump(env: Env, engine: u32) -> Buffer {
    let _env = EnvScope::enter(&env);
    encode_result(SINKS.with(|s| match s.borrow_mut().get_mut(&engine) {
        Some(Sink::Headless(h)) => {
            h.pump();
            Ok(headless_stats(engine, h))
        }
        #[cfg(feature = "native-audio")]
        Some(Sink::Device(d)) => {
            // The device's latency reaches og.Audio.outputLatency between ticks, as host input.
            let _ = og_runtime::set_audio_latency(engine, d.latency());
            Ok(device_stats(d))
        }
        None => Err(format!(
            "engine {engine} has no open audio sink (og_node_audio_open)"
        )),
    }))
    .into()
}

fn headless_stats(engine: u32, h: &HeadlessSink) -> HostAudioStats {
    let dropped = og_audio::link(engine).map_or(0, |l| l.dropped());
    match h.sample_rate() {
        Some(rate) => stats(engine, "capture", &h.stats(), rate, dropped),
        None => stats(engine, "null", &h.stats(), 0, dropped),
    }
}

/// The sink's counters (packets, commands, frames, voices, the hash of
/// what it received). A Result.
#[napi(js_name = "og_node_audio_stats")]
pub fn og_node_audio_stats(engine: u32) -> Buffer {
    encode_result(SINKS.with(|s| match s.borrow().get(&engine) {
        Some(Sink::Headless(h)) => Ok(headless_stats(engine, h)),
        #[cfg(feature = "native-audio")]
        Some(Sink::Device(d)) => Ok(device_stats(d)),
        None => Err(format!("engine {engine} has no open audio sink")),
    }))
    .into()
}

/// The captured PCM as a 16-bit stereo WAV (empty unless the sink is `capture`).
#[napi(js_name = "og_node_audio_wav")]
pub fn og_node_audio_wav(engine: u32) -> Buffer {
    SINKS.with(|s| match s.borrow().get(&engine) {
        Some(Sink::Headless(h)) => match h.sample_rate() {
            Some(rate) => og_audio::wav(h.pcm(), 2, rate).into(),
            None => Vec::new().into(),
        },
        _ => Vec::new().into(),
    })
}

/// Close the engine's sink (the link stops queueing). Whether one was open.
#[napi(js_name = "og_node_audio_close")]
pub fn og_node_audio_close(engine: u32) -> bool {
    SINKS.with(|s| s.borrow_mut().remove(&engine)).is_some()
}

/// Add a sound (a QOA file: a cooked sound's `qoa` section) to the engine's
/// bank. A Result of its handle, the number `AudioSource.sound` takes.
#[napi(js_name = "og_node_audio_insert_qoa")]
pub fn og_node_audio_insert_qoa(engine: u32, id: String, qoa: Buffer) -> Buffer {
    let Some(link) = og_audio::link(engine) else {
        return no_audio(engine).into();
    };
    encode_result(
        link.bank()
            .insert_qoa(&id, &qoa)
            .map_err(|e| e.reason().to_string()),
    )
    .into()
}

/// The device sink's generated wire stats.
#[cfg(feature = "native-audio")]
fn device_stats(d: &og_audio::device::DeviceSink) -> HostAudioStats {
    let s = d.stats();
    let decode = d.link().bank().decode_stats();
    HostAudioStats {
        mode: Some("device".into()),
        device: Some(d.name().into()),
        sample_rate: d.sample_rate(),
        frames: s.frames as f64,
        commands: s.commands as f64,
        voices: s.voices as f64,
        voices_peak: s.voices_peak as f64,
        late: s.late as f64,
        reanchors: Some(s.reanchors as f64),
        limited: s.limited as f64,
        dropped: d.link().dropped() as f64,
        decoded_ahead: decode.ahead as f64,
        decode_misses: decode.misses as f64,
        decode_queued: decode.queued as f64,
        ..Default::default()
    }
}
