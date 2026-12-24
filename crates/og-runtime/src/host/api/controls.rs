//! Transform, random, audio, input and camera binding calls.

use super::*;
use crate::host::wire::record;

// ── transform ───────────────────────────────────────────────────────────────

fn quat_json(q: glam::Quat) -> Value {
    json!({ "x": f64::from(q.x), "y": f64::from(q.y), "z": f64::from(q.z), "w": f64::from(q.w) })
}

pub fn og_transform_compose(position: &[u8], quaternion: &[u8], scale: &[u8]) -> glam::Mat4 {
    let p: glam::Vec3 = wire::decode(Some(position), "position").unwrap_or_default();
    let q: glam::Quat = wire::decode(Some(quaternion), "quaternion").unwrap_or_default();
    let s: glam::Vec3 = wire::decode(Some(scale), "scale").unwrap_or_default();
    glam::Mat4::from_scale_rotation_translation(s, q, p)
}

pub fn og_transform_decompose(matrix: &[u8]) -> record::Transform {
    let m: glam::Mat4 = wire::decode(Some(matrix), "matrix").unwrap_or_default();
    let (s, q, p) = m.to_scale_rotation_translation();
    record::Transform {
        position: p,
        quaternion: q,
        scale: s,
    }
}

/// The rotation that points -Z from `eye` towards `target`, +Y up by default.
pub fn og_transform_look_at(eye: &[u8], target: &[u8], up: Option<&[u8]>) -> glam::Quat {
    let eye: glam::Vec3 = wire::decode(Some(eye), "eye").unwrap_or_default();
    let target: glam::Vec3 = wire::decode(Some(target), "target").unwrap_or_default();
    let up: glam::Vec3 = wire::decode(up, "up").unwrap_or_default();
    og_core::facing::camera_look(eye, target, up)
}

/// The rotation that points an object's +Z from `position` towards `target`.
pub fn og_transform_face(position: &[u8], target: &[u8], up: Option<&[u8]>) -> glam::Quat {
    let position: glam::Vec3 = wire::decode(Some(position), "position").unwrap_or_default();
    let target: glam::Vec3 = wire::decode(Some(target), "target").unwrap_or_default();
    let up: glam::Vec3 = wire::decode(up, "up").unwrap_or_default();
    og_core::facing::look(position, target, up)
}

/// A rotation argument as a unit quaternion (one that is not a rotation:
/// the identity).
pub(crate) fn rotation_arg(quaternion: &[u8], name: &str) -> glam::Quat {
    let q: glam::Quat = wire::decode(Some(quaternion), name).unwrap_or_default();
    if q.is_finite() && q.length_squared() > 0.0 {
        q.normalize()
    } else {
        glam::Quat::IDENTITY
    }
}

pub fn og_transform_forward(quaternion: &[u8]) -> glam::Vec3 {
    og_core::facing::forward(rotation_arg(quaternion, "quaternion"))
}

pub fn og_transform_right(quaternion: &[u8]) -> glam::Vec3 {
    og_core::facing::right(rotation_arg(quaternion, "quaternion"))
}

pub fn og_transform_up(quaternion: &[u8]) -> glam::Vec3 {
    og_core::facing::up(rotation_arg(quaternion, "quaternion"))
}

pub fn og_transform_camera_forward(quaternion: &[u8]) -> glam::Vec3 {
    og_core::facing::camera_forward(rotation_arg(quaternion, "quaternion"))
}

pub fn og_transform_camera_right(quaternion: &[u8]) -> glam::Vec3 {
    og_core::facing::camera_right(rotation_arg(quaternion, "quaternion"))
}

pub fn og_transform_heading(quaternion: &[u8]) -> f64 {
    og_core::facing::heading(rotation_arg(quaternion, "quaternion")) as f64
}

pub fn og_transform_from_heading(heading: f64) -> glam::Quat {
    og_core::facing::from_heading(heading as f32)
}

/// The rotation about +Z that points a 2D thing's +X from `position`
/// towards `target` (their xy).
pub fn og_transform_face2d(position: &[u8], target: &[u8]) -> glam::Quat {
    let position: glam::Vec3 = wire::decode(Some(position), "position").unwrap_or_default();
    let target: glam::Vec3 = wire::decode(Some(target), "target").unwrap_or_default();
    og_core::facing::look_2d(position.truncate(), target.truncate())
}

pub fn og_transform_forward2d(quaternion: &[u8]) -> glam::Vec3 {
    og_core::facing::forward_2d(rotation_arg(quaternion, "quaternion"))
}

pub fn og_transform_heading2d(quaternion: &[u8]) -> f64 {
    let forward = og_core::facing::forward_2d(rotation_arg(quaternion, "quaternion"));
    og_core::facing::heading_2d(forward.truncate()) as f64
}

pub fn og_transform_from_heading2d(heading: f64) -> glam::Quat {
    og_core::facing::from_heading_2d(heading as f32)
}

pub fn og_transform_from_axis_angle(axis: &[u8], angle: f64) -> glam::Quat {
    let axis: glam::Vec3 = wire::decode(Some(axis), "axis").unwrap_or_default();
    og_core::math::quat_from_axis_angle(axis, angle as f32)
}

// ── rng ─────────────────────────────────────────────────────────────────────

/// Draws from the world's Rng resource. Inside a system the resource must
/// be among its writes (a draw moves its state); otherwise the draw is
/// refused, logged once (`undeclared`) and answers the refused value (NaN).
fn with_rng<T>(world: u32, refused: T, f: impl FnOnce(&mut Rng) -> T) -> T {
    if let Some(frame) = running(world) {
        // SAFETY: the frame is published while its system runs.
        let ctx = unsafe { frame.ctx() };
        return match ctx.resource_mut::<Rng>() {
            Ok(mut r) => f(&mut r),
            Err(_) => {
                if let Ok(eng) = engine(world) {
                    undeclared(&eng, frame.system, "write", Rng::NAME);
                }
                refused
            }
        };
    }
    match engine(world).and_then(|e| {
        let mut w = e.world()?;
        let r = w.resource_mut::<Rng>().map_err(err)?;
        Ok(f(r))
    }) {
        Ok(v) => v,
        Err(_) => refused,
    }
}

/// Reads the world's Rng resource without moving it: a fork derives a
/// stream from the seed alone, so a system with og.Rng among its reads may
/// fork (the parent is untouched and the child is the same on every host).
pub(crate) fn read_rng<T>(world: u32, f: impl FnOnce(&Rng) -> T) -> Option<T> {
    if let Some(frame) = running(world) {
        // SAFETY: the frame is published while its system runs.
        let ctx = unsafe { frame.ctx() };
        return match ctx.resource::<Rng>() {
            Ok(r) => Some(f(&r)),
            Err(_) => {
                if let Ok(eng) = engine(world) {
                    undeclared(&eng, frame.system, "read", Rng::NAME);
                }
                None
            }
        };
    }
    engine(world)
        .and_then(|e| {
            let w = e.world_ref()?;
            let r = w.resource::<Rng>().map_err(err)?;
            Ok(f(&r))
        })
        .ok()
}

fn with_stream<T>(stream: u32, refused: T, f: impl FnOnce(&mut Rng) -> T) -> T {
    HANDLES.with(|t| {
        let mut t = t.borrow_mut();
        match t.streams.get_mut(&stream) {
            Some((_, r)) => f(r),
            None => refused,
        }
    })
}

fn chance(r: &mut Rng, p: f64) -> bool {
    r.next_f64() < p
}

fn integer(r: &mut Rng, low: i32, high: i32) -> i32 {
    if high < low {
        return low;
    }
    r.integer(i64::from(low), i64::from(high)) as i32
}

fn new_stream(world: u32, rng: Rng) -> u32 {
    HANDLES.with(|t| {
        let mut t = t.borrow_mut();
        let mut id = t.next_stream.wrapping_add(1).max(1);
        while t.streams.contains_key(&id) {
            id = id.wrapping_add(1).max(1);
        }
        t.next_stream = id;
        t.streams.insert(id, (world, rng));
        id
    })
}

pub fn og_rng_stream_get_seed(stream: u32) -> u32 {
    with_stream(stream, 0, |r| r.seed())
}
pub fn og_rng_stream_next(stream: u32) -> f64 {
    with_stream(stream, f64::NAN, Rng::next_f64)
}
pub fn og_rng_stream_range(stream: u32, low: f64, high: f64) -> f64 {
    with_stream(stream, f64::NAN, |r| r.range(low, high))
}
pub fn og_rng_stream_integer(stream: u32, low: i32, high: i32) -> i32 {
    with_stream(stream, 0, |r| integer(r, low, high))
}
pub fn og_rng_stream_chance(stream: u32, p: f64) -> bool {
    with_stream(stream, false, |r| chance(r, p))
}
pub fn og_rng_stream_fork(stream: u32, label: String) -> u32 {
    let owner = HANDLES.with(|t| {
        let t = t.borrow();
        t.streams.get(&stream).map(|(w, r)| (*w, r.fork(&label)))
    });
    match owner {
        Some((w, r)) => new_stream(w, r),
        None => 0,
    }
}
/// The weights a `weighted` call passes; none on malformed wire bytes.
fn weights(bytes: &[u8]) -> Vec<f64> {
    wire::decode::<Vec<Option<f64>>>(Some(bytes), "weights")
        .map(|w| w.into_iter().map(|x| x.unwrap_or(f64::NAN)).collect())
        .unwrap_or_default()
}

fn weighted(r: &mut Rng, bytes: &[u8]) -> i32 {
    og_core::procgen::weighted(r, &weights(bytes)).map_or(-1, |i| i as i32)
}

fn permutation(r: &mut Rng, n: u32) -> Vec<u32> {
    og_core::procgen::permutation(r, n.min(1 << 24))
}

pub fn og_rng_stream_weighted(stream: u32, weights: &[u8]) -> i32 {
    with_stream(stream, -1, |r| weighted(r, weights))
}
pub fn og_rng_stream_permutation(stream: u32, n: u32) -> Vec<u32> {
    with_stream(stream, Vec::new(), |r| permutation(r, n))
}
pub fn og_rng_weighted(world: u32, weights: &[u8]) -> i32 {
    with_rng(world, -1, |r| weighted(r, weights))
}
pub fn og_rng_permutation(world: u32, n: u32) -> Vec<u32> {
    with_rng(world, Vec::new(), |r| permutation(r, n))
}
pub fn og_rng_next(world: u32) -> f64 {
    with_rng(world, f64::NAN, Rng::next_f64)
}
pub fn og_rng_range(world: u32, low: f64, high: f64) -> f64 {
    with_rng(world, f64::NAN, |r| r.range(low, high))
}
pub fn og_rng_integer(world: u32, low: i32, high: i32) -> i32 {
    with_rng(world, 0, |r| integer(r, low, high))
}
pub fn og_rng_chance(world: u32, p: f64) -> bool {
    with_rng(world, false, |r| chance(r, p))
}
pub fn og_rng_reset(world: u32) {
    with_rng(world, (), Rng::reset)
}
pub fn og_rng_fork(world: u32, label: String) -> u32 {
    match read_rng(world, |r| r.fork(&label)) {
        Some(r) => new_stream(world, r),
        None => 0,
    }
}

// ── audio ───────────────────────────────────────────────────────────────────

pub fn og_audio_play_feedback(world: u32, sound: f64, desc: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        assets::sound_index(&eng, sound).ok_or("feedback sound is not loaded")?;
        let tick = if let Some(frame) = running(world) {
            // SAFETY: the frame is published while its system runs.
            unsafe { frame.ctx() }.time().tick
        } else {
            eng.world_ref()?.time().tick
        };
        let desc: wire::AudioFeedbackDesc = wire::decode(desc, "desc")?;
        let link = og_audio::link(world).ok_or("world has no audio sink")?;
        link.play_feedback(
            tick,
            sound as u64,
            desc.volume,
            desc.playback_rate,
            0.0,
            0.0,
        )?;
        Ok(())
    })()
}

/// `og.audio.outputLatency`: presentation-only output latency reported by the
/// host sink into `AudioLink::output_latency_bits` (`set_audio_latency`).
/// Calling this during a simulation tick returns `ErrorCode::DeterminismViolation`.
pub fn og_audio_output_latency(world: u32) -> og_core::Result<f64> {
    if running(world).is_some() {
        return Err(og_core::Error::with_code(
            og_core::ErrorCode::DeterminismViolation,
            "og.audio.outputLatency() reads live hardware audio latency and cannot be called inside a simulation tick",
        ));
    }
    Ok(og_audio::link(world).map_or(0.0, |l| l.presentation_output_latency()))
}

/// Lists a sound the game made among the loaded ones, so soundInfo,
/// timelines and themes find it by handle.
fn list_sound(eng: &Engine, id: String, rate: u32, channels: u32, frames: u32, handle: u64) {
    let mut a = eng.assets.borrow_mut();
    a.sounds.push(og_bundle::runtime::CookedSound {
        id,
        meta: og_bundle::format::SoundMeta {
            sample_rate: rate,
            channels,
            frames,
            chunk_frames: 0,
            chunk_count: 0,
            codec: og_bundle::format::sound_codec::QOA,
        },
        qoa: Vec::new(),
        opus: Vec::new(),
    });
    a.sound_handles.push(handle);
}

/// Shared PCM registration helper for og.audio.createSound and og.audio.createSynthSound.
fn register_pcm_sound(
    eng: &Engine,
    prefix: &str,
    rate: u32,
    channels: u32,
    pcm: &[i16],
) -> Result<u64, String> {
    let link = og_audio::link(eng.id).ok_or("this engine has no audio")?;
    let id = format!("{prefix}#{}", eng.assets.borrow().sounds.len());
    let handle = link
        .bank()
        .insert_pcm(&id, rate, channels as usize, pcm)
        .map_err(|e| e.reason().to_string())?;
    let frames = (pcm.len() / channels as usize) as u32;
    list_sound(eng, id, rate, channels, frames, handle);
    // Named by what it holds: its rate, channels and samples.
    let held: Vec<u8> = [rate, channels]
        .iter()
        .flat_map(|n| n.to_le_bytes())
        .chain(pcm.iter().flat_map(|x| x.to_le_bytes()))
        .collect();
    eng.assets
        .borrow_mut()
        .made("Sound", handle, prefix, &[&held]);
    Ok(handle)
}

/// `og.audio.createSound`: PCM from the game, clamped to 16 bits and put in
/// the bank resident, and listed among the loaded sounds so soundInfo,
/// timelines and themes find it by handle.
pub fn og_audio_create_sound(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    (|| {
        let eng = engine(world)?;
        let d: wire::SoundDesc = crate::host::wire::decode(desc, "desc")?;
        let (rate, channels) = (d.rate, d.channels);
        if !(8_000..=192_000).contains(&rate) {
            return Err(format!("rate {rate} is out of range: 8000 to 192000"));
        }
        if !(1..=2).contains(&channels) {
            return Err(format!("channels {channels} is out of range: 1 or 2"));
        }
        let mut pcm = Vec::with_capacity(d.samples.len());
        for x in d.samples {
            if !x.is_finite() {
                return Err("samples holds something that is not a finite number".into());
            }
            pcm.push((f64::from(x).clamp(-1.0, 1.0) * 32767.0).round() as i16);
        }
        if pcm.is_empty() || !pcm.len().is_multiple_of(channels as usize) {
            return Err(format!(
                "samples holds {} values: at least one frame of {channels} channel(s), whole frames",
                pcm.len()
            ));
        }
        register_pcm_sound(&eng, "og.audio.createSound", rate, channels, &pcm)
    })()
}

fn synth_layers(
    desc: &[u8],
) -> Result<(Vec<og_audio::synth::Layer>, og_audio::synth::Variation), String> {
    use og_audio::synth::{Layer, Sample, Variation, Wave};
    let d: wire::SfxDesc = wire::decode(Some(desc), "desc")?;
    let seed = d.seed.unwrap_or(1);
    let pitch = d.pitch.unwrap_or(1.0);
    let duration = d.duration.unwrap_or(1.0);
    let volume = d.volume.unwrap_or(1.0);
    let vary = d.vary.unwrap_or_default();
    for (name, val) in [
        ("pitch", pitch),
        ("duration", duration),
        ("volume", volume),
        ("vary", vary),
    ] {
        if !val.is_finite() {
            return Err(format!("desc.{name} must be finite"));
        }
    }
    if d.layers.is_empty() {
        return Err("desc.layers requires at least one layer".into());
    }
    let mut layers = Vec::with_capacity(d.layers.len());
    for (i, l) in d.layers.into_iter().enumerate() {
        let nums = [
            l.freq,
            l.freq_end,
            l.slide,
            l.arp_at,
            l.arp,
            l.vib_depth,
            l.vib_rate,
            l.attack,
            l.sustain,
            l.decay,
            l.sustain_level,
            l.release,
            l.punch,
            l.duty,
            l.lowpass,
            l.lp_slide,
            l.q,
            l.highpass,
            l.fm_freq,
            l.fm_index,
            l.drive,
            l.gain,
            l.delay,
        ];
        if nums.iter().any(|x| !x.is_finite()) {
            return Err(format!("desc.layers[{i}] contains a non-finite parameter"));
        }
        let sample = l.sample.map(|s| {
                if s.samples.is_empty() || s.samples.iter().any(|v| !v.is_finite() || v.abs() > 1.0)
                    || !(8000..=192000).contains(&s.rate) || !s.reference.is_finite() || s.reference <= 0.0
                    || l.fm_index != 0.0 || l.fm_freq != 0.0 {
                    return Err(format!("desc.layers[{i}].sample needs finite mono PCM in -1..1, rate 8000..192000 and positive reference; FM is oscillator-only"));
                }
                Ok(Sample { samples: s.samples, rate: s.rate, reference: f64::from(s.reference), looping: s.r#loop }.into())
            }).transpose()?;
        layers.push(Layer {
            wave: match l.wave {
                wire::SfxWave::Square => Wave::Square,
                wire::SfxWave::Saw => Wave::Saw,
                wire::SfxWave::Sine => Wave::Sine,
                wire::SfxWave::Triangle => Wave::Triangle,
                wire::SfxWave::Noise => Wave::Noise,
            },
            // Unset: the oscillators' 440, and white for noise.
            freq: match l.wave {
                _ if l.freq > 0.0 => l.freq,
                wire::SfxWave::Noise if sample.is_none() => og_audio::synth::WHITE_NOISE_FREQ,
                _ => og_audio::synth::L.freq,
            },
            sample,
            freq_end: (l.freq_end > 0.0).then_some(l.freq_end),
            slide: l.slide,
            arp_at: l.arp_at,
            arp: l.arp,
            vib_depth: l.vib_depth,
            vib_rate: l.vib_rate,
            attack: l.attack.max(0.0),
            sustain: l.sustain.max(0.0),
            decay: l.decay.max(0.0),
            sustain_level: l.sustain_level.clamp(0.0, 1.0),
            release: l.release.max(0.0),
            punch: l.punch.clamp(0.0, 1.0),
            duty: l.duty.clamp(0.01, 0.99),
            lowpass: l.lowpass.max(0.0),
            lp_slide: l.lp_slide,
            q: l.q.max(0.0),
            highpass: l.highpass.max(0.0),
            fm_freq: l.fm_freq.max(0.0),
            fm_index: l.fm_index.max(0.0),
            drive: l.drive.max(0.0),
            gain: l.gain.max(0.0),
            delay: l.delay.max(0.0),
        });
    }
    let vary = f64::from(vary).clamp(0.0, 1.0);
    let mut pitch = f64::from(pitch).clamp(0.1, 10.0);
    let mut length = f64::from(duration).clamp(0.05, 20.0);
    if vary > 0.0 {
        let mut r = Rng::new(seed ^ 0x51a3_c0de);
        pitch *= 1.0 + r.range(-vary, vary) * 0.25;
        length *= 1.0 + r.range(-vary, vary) * 0.25;
    }
    let v = Variation {
        seed,
        pitch,
        length,
        volume: f64::from(volume).clamp(0.0, 4.0),
        ..Variation::default()
    };
    Ok((layers, v))
}

pub fn og_audio_synth(desc: &[u8]) -> Result<wire::SfxSamples, String> {
    let (layers, variation) = synth_layers(desc)?;
    Ok(wire::SfxSamples {
        samples: og_audio::synth::render_layers_f32(&layers, variation),
        rate: og_audio::synth::RATE,
        channels: 1,
    })
}

pub fn og_audio_create_synth_sound(world: u32, desc: &[u8]) -> Result<u64, String> {
    let eng = engine(world)?;
    let (layers, variation) = synth_layers(desc)?;
    let pcm = og_audio::synth::render_layers(&layers, variation);
    register_pcm_sound(
        &eng,
        "og.audio.createSynthSound",
        og_audio::synth::RATE,
        1,
        &pcm,
    )
}

/// `og.audio.createStream`: a live PCM stream in the bank, listed among the
/// loaded sounds (its frames are 0: its length is what gets pushed).
pub fn og_audio_create_stream(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    let eng = engine(world)?;
    let d: wire::AudioStreamDesc = wire::decode(desc, "desc")?;
    if !(8_000..=192_000).contains(&d.rate) {
        return Err(format!("rate {} is out of range: 8000 to 192000", d.rate));
    }
    if !(1..=2).contains(&d.channels) {
        return Err(format!("channels {} is out of range: 1 or 2", d.channels));
    }
    if !(1_024..=960_000).contains(&d.capacity_frames) {
        return Err(format!(
            "capacityFrames {} is out of range: 1024 to 960000",
            d.capacity_frames
        ));
    }
    let link = og_audio::link(eng.id).ok_or("this engine has no audio")?;
    let id = format!("og.audio.createStream#{}", eng.assets.borrow().sounds.len());
    let handle = link
        .bank()
        .create_stream(
            id.as_str(),
            d.rate,
            d.channels as usize,
            d.capacity_frames as usize,
        )
        .map_err(|e| e.reason().to_string())?;
    list_sound(&eng, id, d.rate, d.channels, 0, handle);
    eng.assets.borrow_mut().made(
        "Sound",
        handle,
        "og.audio.createStream",
        &[desc.unwrap_or_default()],
    );
    Ok(handle)
}

/// `og.audio.createLiveSynth`: a live synth in the bank, listed among the
/// loaded sounds (its frames are 0: it has no samples and no end).
pub fn og_audio_create_live_synth(world: u32, desc: &[u8]) -> Result<u64, String> {
    use og_audio::live_synth::{
        Filter, Layer, LfoShape, LiveSynth, MAX_GLIDE, MAX_HARMONICS, MAX_LAYERS, Source, clamped,
        knob,
    };
    let eng = engine(world)?;
    let d: wire::LiveSynthDesc = wire::decode(Some(desc), "desc")?;
    if d.layers.is_empty() || d.layers.len() > MAX_LAYERS {
        return Err(format!(
            "desc.layers has {} layers: 1 to {MAX_LAYERS}",
            d.layers.len()
        ));
    }
    let glide = d.glide.unwrap_or(LiveSynth::default().glide);
    if !glide.is_finite() {
        return Err("desc.glide must be finite".into());
    }
    let mut layers = Vec::with_capacity(d.layers.len());
    for (n, l) in d.layers.into_iter().enumerate() {
        let mut knobs = [0.0; knob::COUNT];
        for (i, name, value) in [
            (knob::VOLUME, "volume", l.volume),
            (knob::FREQUENCY, "frequency", l.frequency),
            (knob::CUTOFF, "cutoff", l.cutoff),
            (knob::RESONANCE, "resonance", l.resonance),
            (knob::NOISE, "noise", l.noise),
            (knob::LFO_RATE, "lfoRate", l.lfo_rate),
            (knob::LFO_CUTOFF, "lfoCutoff", l.lfo_cutoff),
            (knob::LFO_GAIN, "lfoGain", l.lfo_gain),
            (knob::TILT, "tilt", l.tilt),
            (knob::RATE, "rate", l.rate),
            (knob::SPREAD, "spread", l.spread),
            (knob::RISE, "rise", l.rise),
        ] {
            if !value.is_finite() {
                return Err(format!("desc.layers[{n}].{name} must be finite"));
            }
            knobs[i] = clamped(i, value);
        }
        if l.harmonics.len() > MAX_HARMONICS || l.harmonics.iter().any(|v| !v.is_finite()) {
            return Err(format!(
                "desc.layers[{n}].harmonics needs at most {MAX_HARMONICS} finite levels"
            ));
        }
        let mut harmonics = Layer::default().harmonics;
        if !l.harmonics.is_empty() {
            harmonics = [0.0; MAX_HARMONICS];
            harmonics[..l.harmonics.len()].copy_from_slice(&l.harmonics);
        }
        layers.push(Layer {
            source: match l.source {
                wire::LiveSynthSource::Sine => Source::Sine,
                wire::LiveSynthSource::Triangle => Source::Triangle,
                wire::LiveSynthSource::Saw => Source::Saw,
                wire::LiveSynthSource::Square => Source::Square,
                wire::LiveSynthSource::Noise => Source::Noise,
                wire::LiveSynthSource::Harmonics => Source::Harmonics,
                wire::LiveSynthSource::Bubbles => Source::Bubbles,
            },
            filter: match l.filter {
                wire::LiveSynthFilter::Lowpass => Filter::Lowpass,
                wire::LiveSynthFilter::Bandpass => Filter::Bandpass,
                wire::LiveSynthFilter::Highpass => Filter::Highpass,
            },
            lfo_shape: match l.lfo {
                wire::LiveSynthLfo::Sine => LfoShape::Sine,
                wire::LiveSynthLfo::Random => LfoShape::Random,
            },
            harmonics,
            knobs,
        });
    }
    let patch = LiveSynth {
        layers,
        glide: glide.clamp(0.0, MAX_GLIDE),
    };
    let link = og_audio::link(eng.id).ok_or("this engine has no audio")?;
    let id = format!(
        "og.audio.createLiveSynth#{}",
        eng.assets.borrow().sounds.len()
    );
    let handle = link.bank().insert_synth(&id, patch);
    list_sound(&eng, id, og_audio::synth::RATE, 1, 0, handle);
    eng.assets
        .borrow_mut()
        .made("Sound", handle, "og.audio.createLiveSynth", &[desc]);
    Ok(handle)
}

/// `og.audio.setLiveSynth`: the knobs given, on their way in the world.
pub fn og_audio_set_live_synth(
    world: u32,
    sound: f64,
    params: Option<&[u8]>,
) -> Result<(), String> {
    use og_audio::live_synth::knob;
    let eng = engine(world)?;
    let d: wire::LiveSynthParams = wire::decode(params, "params")?;
    let link = og_audio::link(eng.id).ok_or("this engine has no audio")?;
    let data = link.bank().get(sound as u64);
    let layers = (data.as_ref().and_then(|s| s.live_synth()))
        .ok_or_else(|| format!("{sound} is not a live synth (og.audio.createLiveSynth)"))?
        .layers
        .len();
    if d.layer as usize >= layers {
        return Err(format!(
            "params.layer {} of a live synth with {layers} (from 0)",
            d.layer
        ));
    }
    let knobs = [
        (knob::VOLUME, "volume", d.volume),
        (knob::FREQUENCY, "frequency", d.frequency),
        (knob::CUTOFF, "cutoff", d.cutoff),
        (knob::RESONANCE, "resonance", d.resonance),
        (knob::NOISE, "noise", d.noise),
        (knob::LFO_RATE, "lfoRate", d.lfo_rate),
        (knob::LFO_CUTOFF, "lfoCutoff", d.lfo_cutoff),
        (knob::LFO_GAIN, "lfoGain", d.lfo_gain),
        (knob::TILT, "tilt", d.tilt),
        (knob::RATE, "rate", d.rate),
        (knob::SPREAD, "spread", d.spread),
        (knob::RISE, "rise", d.rise),
    ];
    if let Some(name) = (knobs.iter().map(|&(_, name, v)| (name, v)))
        .chain([("glide", d.glide)])
        .find_map(|(name, v)| v.is_some_and(|v| !v.is_finite()).then_some(name))
    {
        return Err(format!("params.{name} must be finite"));
    }
    for (i, _, value) in knobs {
        if let Some(value) = value {
            link.turn_synth(sound as u64, (d.layer as usize, i, value), d.glide)?;
        }
    }
    Ok(())
}

/// `og.audio.destroySound`: frees a sound og.audio.createSound,
/// createSynthSound or createStream made: its samples or ring, and its
/// listing among the loaded sounds (left empty, as a released bundle's).
pub fn og_audio_destroy_sound(world: u32, sound: f64) -> Result<(), String> {
    let eng = engine(world)?;
    let h = sound as u64;
    let made = eng
        .assets
        .borrow()
        .made
        .get(&h)
        .is_some_and(|names| names.iter().any(|(c, _)| *c == "Sound"));
    let listed = eng
        .assets
        .borrow()
        .sound_handles
        .iter()
        .position(|&x| x == h);
    let (true, Some(i), Some(link)) = (made, listed, og_audio::link(eng.id)) else {
        return Err(format!(
            "{sound} is not a sound og.audio made (or it was destroyed); a loaded one goes with its bundle (og.load.release)"
        ));
    };
    crate::world::assets::refuse_named(&eng, "og.audio.destroySound", "sound", &["Sound"], &[h])?;
    link.bank().remove(h);
    let mut a = eng.assets.borrow_mut();
    if let Some(s) = a.sounds.get_mut(i) {
        s.id.clear();
    }
    a.sound_handles[i] = 0;
    Ok(())
}

/// `og.audio.pushStream`: every whole frame, into the stream's ring and,
/// past its room, waiting behind it; never blocks.
pub fn og_audio_push_stream(world: u32, sound: f64, samples: &[u8]) -> Result<u32, String> {
    let eng = engine(world)?;
    let samples: Vec<f32> = wire::decode(Some(samples), "samples")?;
    if samples.iter().any(|x| !x.is_finite()) {
        return Err("samples holds something that is not a finite number".into());
    }
    let link = og_audio::link(eng.id).ok_or("this engine has no audio")?;
    link.bank()
        .push_stream(sound as u64, &samples)
        .map(|n| n as u32)
        .map_err(|e| e.reason().to_string())
}

/// `og.audio.finishStream`.
pub fn og_audio_finish_stream(world: u32, sound: f64) -> Result<(), String> {
    let eng = engine(world)?;
    let link = og_audio::link(eng.id).ok_or("this engine has no audio")?;
    link.bank()
        .finish_stream(sound as u64)
        .map_err(|e| e.reason().to_string())
}

/// What the mixer hears is the presentation's: a tick that read it would
/// run differently on another machine or in a replay.
fn outside_tick(world: u32, call: &str) -> og_core::Result<()> {
    if running(world).is_some() {
        return Err(og_core::Error::with_code(
            og_core::ErrorCode::DeterminismViolation,
            format!(
                "og.audio.{call}() reads live audio and cannot be called inside a simulation tick"
            ),
        ));
    }
    Ok(())
}

/// `og.audio.viseme`: the mixer's meter of the entity's voice, read between ticks.
pub fn og_audio_viseme(world: u32, entity: f64) -> og_core::Result<wire::AudioViseme> {
    outside_tick(world, "viseme")?;
    let entity = if entity.is_finite() && entity > 0.0 {
        entity as u64
    } else {
        0
    };
    let v = og_audio::link(world)
        .map(|l| l.viseme_for_entity(entity))
        .unwrap_or_default();
    Ok(wire::AudioViseme {
        rms: v.rms,
        jaw: v.jaw,
        oo: v.oo,
        ee: v.ee,
        silence: v.silence,
    })
}

/// `og.audio.micStart`: the default input device, on a host built with one.
pub fn og_audio_mic_start(world: u32) -> Result<(), String> {
    outside_tick(world, "micStart").map_err(|e| e.reason().to_string())?;
    let eng = engine(world)?;
    #[cfg(feature = "audio-device")]
    {
        let mut st = eng.state.borrow_mut();
        if st.mic.is_none() {
            st.mic = Some(og_audio::device::DeviceInput::open()?);
        }
        Ok(())
    }
    #[cfg(not(feature = "audio-device"))]
    {
        let _ = eng;
        Err("microphone capture is unavailable on this host".into())
    }
}

/// `og.audio.micStop`.
pub fn og_audio_mic_stop(world: u32) {
    #[cfg(feature = "audio-device")]
    if let Ok(eng) = engine(world) {
        eng.state.borrow_mut().mic = None;
    }
    #[cfg(not(feature = "audio-device"))]
    let _ = world;
}

/// `og.audio.micRead`: nothing inside a tick, or with no capture running.
pub fn og_audio_mic_read(world: u32, max_samples: u32) -> wire::MicReadResult {
    #[cfg(feature = "audio-device")]
    if running(world).is_none()
        && let Ok(eng) = engine(world)
        && let Some(mic) = eng.state.borrow_mut().mic.as_mut()
    {
        let (samples, sample_rate, voice_active) = mic.read(max_samples as usize);
        return wire::MicReadResult {
            samples,
            sample_rate,
            voice_active,
        };
    }
    let _ = (world, max_samples);
    wire::MicReadResult::default()
}

/// The host's sink reports its output latency (seconds from a sample's world
/// time to the speaker: the device's own and the buffering in front of it)
/// into `AudioLink::output_latency_bits` (presentation-only; never touches ECS).
pub fn set_audio_latency(engine_id: u32, seconds: f64) -> Result<(), String> {
    if running(engine_id).is_some() {
        return Err("the audio latency is host input: report it between ticks".into());
    }
    if let Some(link) = og_audio::link(engine_id) {
        link.report_output_latency(seconds);
    }
    Ok(())
}

// ── input ───────────────────────────────────────────────────────────────────

/// The `og.Input` resource as of this tick (inside a system, through its context).
fn input<T>(world: u32, f: impl FnOnce(&og_input::Input) -> T, refused: T) -> T {
    if let Some(fr) = running(world) {
        // SAFETY: the frame is published while its system runs.
        return match unsafe { fr.ctx() }.resource::<og_input::Input>() {
            Ok(i) => f(&i),
            Err(_) => refused,
        };
    }
    match engine(world).and_then(|eng| {
        eng.world_ref()?
            .resource::<og_input::Input>()
            .map(|i| *i)
            .map_err(err)
    }) {
        Ok(i) => f(&i),
        Err(_) => refused,
    }
}

fn button(name: &str) -> og_input::PointerButton {
    use og_input::PointerButton as B;
    match name {
        "left" => B::Left,
        "middle" => B::Middle,
        "right" => B::Right,
        _ => B::None,
    }
}

pub fn og_input_down(world: u32, key: String) -> bool {
    input(world, |i| i.down(&key), false)
}
pub fn og_input_just_pressed(world: u32, key: String) -> bool {
    input(world, |i| i.pressed(&key), false)
}
pub fn og_input_just_released(world: u32, key: String) -> bool {
    input(world, |i| i.released(&key), false)
}
pub fn og_input_axis(world: u32, negative: String, positive: String) -> f64 {
    input(world, |i| f64::from(i.axis(&negative, &positive)), 0.0)
}
pub fn og_input_axis2(
    world: u32,
    left: String,
    right: String,
    down: String,
    up: String,
) -> glam::Vec2 {
    input(
        world,
        |i| i.axis2(&left, &right, &down, &up),
        og_core::glam::Vec2::ZERO,
    )
}
pub fn og_input_button_down(world: u32, b: String) -> bool {
    input(world, |i| i.button_down(button(&b)), false)
}
pub fn og_input_button_just_pressed(world: u32, b: String) -> bool {
    input(world, |i| i.button_pressed(button(&b)), false)
}
pub fn og_input_button_just_released(world: u32, b: String) -> bool {
    input(world, |i| i.button_released(button(&b)), false)
}

/// A copy of an input resource as of this tick (inside a system, through
/// its context, which refuses it unless the system reads it).
pub(super) fn input_res<R: og_core::Reflect + Copy + Send + Sync + 'static, T>(
    world: u32,
    f: impl FnOnce(&R) -> T,
    refused: T,
) -> T {
    if let Some(fr) = running(world) {
        // SAFETY: the frame is published while its system runs.
        return match unsafe { fr.ctx() }.resource::<R>() {
            Ok(r) => f(&r),
            Err(_) => refused,
        };
    }
    match engine(world).and_then(|eng| eng.world_ref()?.resource::<R>().map(|r| *r).map_err(err)) {
        Ok(r) => f(&r),
        Err(_) => refused,
    }
}

pub fn og_pointers_down(world: u32, id: u32) -> bool {
    input_res(world, |p: &og_input::Pointers| p.down(id), false)
}
pub fn og_pointers_just_pressed(world: u32, id: u32) -> bool {
    input_res(world, |p: &og_input::Pointers| p.is_pressed(id), false)
}
pub fn og_pointers_just_released(world: u32, id: u32) -> bool {
    input_res(world, |p: &og_input::Pointers| p.is_released(id), false)
}
pub fn og_pointers_position(world: u32, id: u32) -> glam::Vec2 {
    input_res(
        world,
        |p: &og_input::Pointers| p.position(id),
        Default::default(),
    )
}
pub fn og_pointers_start(world: u32, id: u32) -> glam::Vec2 {
    input_res(
        world,
        |p: &og_input::Pointers| p.start(id),
        Default::default(),
    )
}
pub fn og_pointers_count(world: u32) -> u32 {
    input_res(world, |p: &og_input::Pointers| p.count(), 0)
}
pub fn og_gamepad_connected(world: u32, pad: Option<u32>) -> bool {
    input_res(
        world,
        |g: &og_input::Gamepad| g.is_connected(pad.unwrap_or(0)),
        false,
    )
}
fn pad_button(button: &str) -> Option<usize> {
    og_input::gamepad_button(button)
}
pub fn og_gamepad_down(world: u32, button: String, pad: Option<u32>) -> bool {
    pad_button(&button).is_some_and(|b| {
        input_res(
            world,
            |g: &og_input::Gamepad| g.down(b, pad.unwrap_or(0)),
            false,
        )
    })
}
pub fn og_gamepad_just_pressed(world: u32, button: String, pad: Option<u32>) -> bool {
    pad_button(&button).is_some_and(|b| {
        input_res(
            world,
            |g: &og_input::Gamepad| g.pressed(b, pad.unwrap_or(0)),
            false,
        )
    })
}
pub fn og_gamepad_just_released(world: u32, button: String, pad: Option<u32>) -> bool {
    pad_button(&button).is_some_and(|b| {
        input_res(
            world,
            |g: &og_input::Gamepad| g.released(b, pad.unwrap_or(0)),
            false,
        )
    })
}
pub fn og_gamepad_axis(world: u32, axis: String, pad: Option<u32>) -> f64 {
    match og_input::GamepadAxis::from_name(&axis) {
        Some(a) => input_res(
            world,
            |g: &og_input::Gamepad| f64::from(g.axis(a, pad.unwrap_or(0))),
            0.0,
        ),
        None => 0.0,
    }
}

// ── camera ──────────────────────────────────────────────────────────────────

/// The play surface in CSS pixels (the unit of og.Input and the probe).
fn surface_size(eng: &Engine) -> (f32, f32) {
    let v = super::modules::viewport_of(eng.id);
    (v.width.max(1.0), v.height.max(1.0))
}

pub fn og_camera_look_at(world: u32, target: &[u8]) {
    let _ = (|| -> Result<(), String> {
        let eng = engine(world)?;
        let cam: record::Camera = resource_read_typed(&eng, "og.Camera")?;
        let q = og_core::facing::camera_look(
            cam.position,
            wire::decode(Some(target), "target")?,
            og_core::facing::UP,
        );
        let value = json!({ "quaternion": quat_json(q) });
        super::engine::write_resource_value(world, "og.Camera", &value)?;
        Ok(())
    })();
}

fn view_proj(eng: &Engine) -> Result<(glam::Mat4, glam::Mat4, f32, f32), String> {
    let cam: record::Camera = resource_read_typed(eng, "og.Camera")?;
    let (w, h) = surface_size(eng);
    let vp = camera_view_proj(&cam, w, h);
    Ok((vp, vp.inverse(), w, h))
}

/// [`camera_of`] of og.Camera's JSON (a value that is not one: the default
/// camera).
#[cfg(not(feature = "publish"))]
pub(crate) fn camera_view(cam: &Value, w: f32, h: f32) -> og_ui::view::WorldView {
    let camera = (|| {
        let decl = og_api::host::RECORDS
            .iter()
            .find(|decl| decl.schema == "og.Camera")
            .ok_or("og.Camera has no reflected declaration")?;
        let layout = Layout::from_decl(decl)?;
        let bytes = layout.encode(None, Some(cam))?;
        layout.read::<record::Camera>(&bytes)
    })()
    .unwrap_or_default();
    camera_of(&camera, w, h)
}

/// og.Camera's projection times view on a `w`×`h` surface, and its eye,
/// forward axis and whether it is orthographic: what og.camera's
/// worldToScreen projects with and the UI's world anchors follow.
pub(crate) fn camera_of(cam: &record::Camera, w: f32, h: f32) -> og_ui::view::WorldView {
    og_ui::view::WorldView {
        view_proj: camera_view_proj(cam, w, h),
        eye: eye(cam, (w / h).max(1e-4)),
        forward: og_core::facing::camera_forward(cam.quaternion),
        orthographic: cam.orthographic,
    }
}

/// Where og.Camera sees from on a surface of `aspect`, as the frame draws
/// it at the tick: an orthographic camera's centre kept inside its
/// og.CameraZone (`camera_presentation::zone_centre`); og.Camera.position
/// otherwise. The frame's shake, punch and kick are not in it.
fn eye(cam: &record::Camera, aspect: f32) -> glam::Vec3 {
    if !(cam.orthographic && cam.zone_active) {
        return cam.position;
    }
    let zoom = crate::present::camera_presentation::viewport_fit_zoom(cam, aspect);
    let half_h = cam.height / 2.0 / zoom;
    let half = glam::Vec2::new(half_h * aspect, half_h);
    let c = crate::present::camera_presentation::zone_centre(
        cam,
        cam.position.truncate(),
        half,
        cam.zone_scroll,
    );
    c.extend(cam.position.z)
}

fn camera_view_proj(cam: &record::Camera, w: f32, h: f32) -> glam::Mat4 {
    let (near, far) = (cam.near, cam.far);
    let aspect = (w / h).max(1e-4);
    let view = glam::Mat4::from_rotation_translation(cam.quaternion, eye(cam, aspect)).inverse();
    let zoom = crate::present::camera_presentation::viewport_fit_zoom(cam, aspect);
    let proj = if cam.orthographic {
        let half_h = cam.height / 2.0 / zoom;
        og_core::math::orthographic(half_h * aspect, half_h, near, far)
    } else if let Some(projection) = crate::present::lens::projection(cam, aspect) {
        projection.matrix(aspect, near, far)
    } else {
        // three.js zoom scales the focal length.
        let (s, c) = og_core::math::sin_cos(cam.fov.to_radians() / 2.0);
        og_core::math::perspective_focal(c / s * zoom, aspect, near, far)
    };
    proj * view
}

pub fn og_camera_world_to_screen(world: u32, point: &[u8]) -> Option<glam::Vec2> {
    let answer = (|| -> Result<Option<glam::Vec2>, String> {
        let eng = engine(world)?;
        let (vp, _, w, h) = view_proj(&eng)?;
        let p = vp * wire::decode::<glam::Vec3>(Some(point), "point")?.extend(1.0);
        if p.w <= 0.0 {
            return Ok(None);
        }
        let ndc = p.truncate() / p.w;
        Ok(Some(glam::Vec2::new(
            (ndc.x + 1.0) / 2.0 * w,
            (1.0 - ndc.y) / 2.0 * h,
        )))
    })();
    answer.ok().flatten()
}

pub fn og_camera_screen_to_ray(world: u32, x: f64, y: f64) -> crate::host::wire::Ray {
    let answer = (|| -> Result<crate::host::wire::Ray, String> {
        let eng = engine(world)?;
        let (_, inv, w, h) = view_proj(&eng)?;
        let nx = x as f32 / w * 2.0 - 1.0;
        let ny = 1.0 - y as f32 / h * 2.0;
        let near = inv.project_point3(glam::Vec3::new(nx, ny, 0.0));
        let far = inv.project_point3(glam::Vec3::new(nx, ny, 1.0));
        Ok(wire::Ray {
            origin: near,
            direction: (far - near).normalize_or_zero(),
        })
    })();
    answer.unwrap_or(wire::Ray {
        origin: glam::Vec3::ZERO,
        direction: og_core::facing::CAMERA_FORWARD,
    })
}

pub fn og_camera_screen_to_plane(
    world: u32,
    x: f64,
    y: f64,
    plane_point: &[u8],
    plane_normal: &[u8],
) -> Option<glam::Vec3> {
    let pt: glam::Vec3 = wire::decode(Some(plane_point), "planePoint").ok()?;
    let n: glam::Vec3 = wire::decode(Some(plane_normal), "planeNormal").ok()?;
    let n_len = n.length();
    if n_len < 1e-6 {
        return None;
    }
    let n = n / n_len;
    let ray = og_camera_screen_to_ray(world, x, y);
    let denom = ray.direction.dot(n);
    if denom.abs() < 1e-6 {
        return None;
    }
    let t = (pt - ray.origin).dot(n) / denom;
    if t < 0.0 {
        return None;
    }
    Some(ray.origin + ray.direction * t)
}

pub fn og_camera_screen_to_world_2d(world: u32, x: f64, y: f64, z: Option<f64>) -> glam::Vec3 {
    let target_z = z.unwrap_or(0.0) as f32;
    let ray = og_camera_screen_to_ray(world, x, y);
    if ray.direction.z.abs() < 1e-6 {
        return glam::Vec3::new(ray.origin.x, ray.origin.y, target_z);
    }
    let t = (target_z - ray.origin.z) / ray.direction.z;
    ray.origin + ray.direction * t
}

#[cfg(test)]
mod camera_viewport_fit_tests {
    use super::*;
    use crate::host::wire::ViewportFit;

    #[test]
    fn camera_view_proj_applies_viewport_fit_keep4by3_on_portrait_viewport() {
        let mut cam = record::Camera {
            position: glam::Vec3::new(0.0, 0.0, 10.0),
            zoom: 1.0,
            fov: 50.0,
            near: 0.1,
            far: 100.0,
            viewport_fit: ViewportFit::None,
            ..Default::default()
        };
        let vp_none = camera_view_proj(&cam, 400.0, 800.0);

        cam.viewport_fit = ViewportFit::Keep4By3;
        let vp_fit = camera_view_proj(&cam, 400.0, 800.0);

        // Portrait 400x800 (aspect 0.5 < 4/3) must zoom out compared to ViewportFit::None.
        let p = glam::Vec4::new(2.0, 0.0, 0.0, 1.0);
        let ndc_none = vp_none * p;
        let ndc_fit = vp_fit * p;
        assert!(
            (ndc_fit.x / ndc_fit.w).abs() < (ndc_none.x / ndc_none.w).abs(),
            "Keep4By3 should widen FOV / lower zoom on narrow portrait viewport"
        );
    }
}
