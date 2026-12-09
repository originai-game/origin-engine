//! Evaluation at a time: every value a timeline sets is a function of the
//! time alone (keys eased between, held outside), never a sum over ticks,
//! so a seek to `t` and playing to `t` give the same values.
//!
//! All sorted key tracks use `partition_point` binary search with `f64`
//! internal timestamp arithmetic (preventing `f32` precision drift past 27 min).

use crate::model::*;
use og_core::ease::Ease;
use og_core::glam::{Quat, Vec3};
use og_core::math;
use std::collections::BTreeMap;

/// A channel's value at `t` (`f64` timestamp, binary search via `partition_point`):
/// held at the first key that has it before it, at the last after it; between
/// two such keys, mixed by the later key's ease. `None` when no key has the channel.
pub fn channel_f64<K, T: Copy>(
    keys: &[K],
    t: f64,
    time: impl Fn(&K) -> f64,
    ease: impl Fn(&K) -> Ease,
    get: impl Fn(&K) -> Option<T>,
    mix: impl Fn(T, T, f32) -> T,
) -> Option<T> {
    if keys.is_empty() {
        return None;
    }
    let split = keys.partition_point(|k| time(k) <= t);
    let before = keys[..split]
        .iter()
        .rev()
        .find_map(|k| get(k).map(|v| (time(k), v)));
    let after = keys[split..]
        .iter()
        .find_map(|k| get(k).map(|v| (time(k), ease(k), v)));
    match (before, after) {
        (Some((at, a)), Some((bt, e, b))) => {
            let span = bt - at;
            let u = if span > 0.0 {
                ((t - at) / span).clamp(0.0, 1.0) as f32
            } else {
                1.0
            };
            Some(mix(a, b, e.apply(u)))
        }
        (Some((_, a)), None) => Some(a),
        (None, Some((_, _, b))) => Some(b),
        (None, None) => None,
    }
}

/// A channel's value at `t` (`f32` wrapper over [`channel_f64`]).
pub fn channel<K, T: Copy>(
    keys: &[K],
    t: f32,
    time: impl Fn(&K) -> f32,
    ease: impl Fn(&K) -> Ease,
    get: impl Fn(&K) -> Option<T>,
    mix: impl Fn(T, T, f32) -> T,
) -> Option<T> {
    channel_f64(keys, f64::from(t), |k| f64::from(time(k)), ease, get, mix)
}

pub fn lerp3(a: Vec3, b: Vec3, u: f32) -> Vec3 {
    a + (b - a) * u
}

pub fn lerp(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

/// og-core's one deterministic slerp ([`math::quat_slerp`]), kept unit.
fn slerp(a: Quat, b: Quat, u: f32) -> Quat {
    math::quat_slerp(a, b, u).normalize()
}

/// What a camera track asks for at a time (in its mode's terms: world
/// positions, a rail parameter, or offsets from a followed entity).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraAt {
    pub position: Option<Vec3>,
    pub target: Option<Vec3>,
    pub at: Option<f32>,
    pub fov: Option<f32>,
    pub roll: Option<f32>,
    pub focus: Option<f32>,
    pub focus_range: Option<f32>,
}

pub fn camera_at(track: &CameraTrack, t: f32) -> CameraAt {
    camera_at_f64(track, f64::from(t))
}

pub fn camera_at_f64(track: &CameraTrack, t: f64) -> CameraAt {
    let k = &track.keys;
    let (time, ease) = (|k: &CameraKey| f64::from(k.time), |k: &CameraKey| k.ease);
    CameraAt {
        position: channel_f64(k, t, time, ease, |k| k.position, lerp3),
        target: channel_f64(k, t, time, ease, |k| k.target, lerp3),
        at: channel_f64(k, t, time, ease, |k| k.at, lerp),
        fov: channel_f64(k, t, time, ease, |k| k.fov, lerp),
        roll: channel_f64(k, t, time, ease, |k| k.roll, lerp),
        focus: channel_f64(k, t, time, ease, |k| k.focus, lerp),
        focus_range: channel_f64(k, t, time, ease, |k| k.focus_range, lerp),
    }
}

/// How much of a camera track's own pose shows at `t` of a timeline of
/// `duration`, from 0 (the camera it took, or hands back) to 1: its
/// `blendIn` from the start and its `blendOut` before the end, cubic in and
/// out (a Sequencer camera cut's blend).
pub fn camera_weight(track: &CameraTrack, t: f32, duration: f32) -> f32 {
    let part = |span: f32, into: f32| {
        if span > 0.0 {
            Ease::CubicInOut.apply((into / span).clamp(0.0, 1.0))
        } else {
            1.0
        }
    };
    part(track.blend_in, t) * part(track.blend_out, duration - t)
}

/// The entity a camera keeps in focus at `t`: the last key at or before it
/// that names one, unless a later such key sets a `focus` distance instead.
pub fn focus_on_at(track: &CameraTrack, t: f32) -> Option<&str> {
    focus_on_at_f64(track, f64::from(t))
}

pub fn focus_on_at_f64(track: &CameraTrack, t: f64) -> Option<&str> {
    let split = track.keys.partition_point(|k| f64::from(k.time) <= t);
    for k in track.keys[..split].iter().rev() {
        if let Some(e) = &k.focus_on {
            return Some(e.as_str());
        } else if k.focus.is_some() {
            return None;
        }
    }
    None
}

/// How a field moves between two keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mix {
    /// Each number eased (scalars, vectors, colours).
    Lerp,
    /// A quaternion: spherical, on the shorter arc.
    Slerp,
    /// Held until the next key (bools, enums, integers, visibility).
    Step,
}

/// A field track's value of `field` at `t`: eased between the keys that
/// set it by the later one's ease (stepped for [`Mix::Step`]), held outside
/// them. Numbers of different lengths, or a word against numbers, step.
pub fn field_at(track: &FieldsTrack, field: &str, t: f32, mix: Mix) -> Option<FieldValue> {
    field_at_f64(track, field, f64::from(t), mix)
}

pub fn field_at_f64(track: &FieldsTrack, field: &str, t: f64, mix: Mix) -> Option<FieldValue> {
    fn get<'a>(k: &'a FieldKey, field: &str) -> Option<&'a FieldValue> {
        k.values.iter().find(|(n, _)| n == field).map(|(_, v)| v)
    }
    let split = track.keys.partition_point(|k| f64::from(k.time) <= t);
    let before = track.keys[..split]
        .iter()
        .rev()
        .find_map(|k| get(k, field).map(|v| (f64::from(k.time), v)));
    let after = track.keys[split..]
        .iter()
        .find_map(|k| get(k, field).map(|v| (f64::from(k.time), k.ease, v)));
    match (before, after) {
        (Some((at, a)), Some((bt, ease, v))) => {
            let span = bt - at;
            let u = if span > 0.0 {
                ((t - at) / span).clamp(0.0, 1.0) as f32
            } else {
                1.0
            };
            let u = ease.apply(u);
            Some(match (a, v, mix) {
                (FieldValue::Numbers(x), FieldValue::Numbers(y), Mix::Slerp)
                    if x.len() == 4 && y.len() == 4 =>
                {
                    let q = slerp(
                        Quat::from_xyzw(x[0], x[1], x[2], x[3]).normalize(),
                        Quat::from_xyzw(y[0], y[1], y[2], y[3]).normalize(),
                        u,
                    );
                    FieldValue::Numbers(vec![q.x, q.y, q.z, q.w])
                }
                (FieldValue::Numbers(x), FieldValue::Numbers(y), Mix::Lerp | Mix::Slerp)
                    if x.len() == y.len() =>
                {
                    FieldValue::Numbers(x.iter().zip(y).map(|(a, b)| lerp(*a, *b, u)).collect())
                }
                _ => a.clone(),
            })
        }
        (Some((_, a)), None) => Some(a.clone()),
        (None, Some((_, _, v))) => Some(v.clone()),
        (None, None) => None,
    }
}

/// The nested timeline playing at `t` of a `timeline` track: its key, when
/// that key's span ends (the next key, else `end`), and the child's own
/// time: `(t - key) * speed`, wrapped by `duration` when it loops, else
/// held at it.
pub fn nested_at(
    keys: &[NestedKey],
    t: f32,
    end: f32,
    duration: impl Fn(&NestedKey) -> f32,
) -> Option<(usize, f32, f32)> {
    nested_at_f64(keys, f64::from(t), f64::from(end), |k| {
        f64::from(duration(k))
    })
    .map(|(i, u, c)| (i, u as f32, c as f32))
}

pub fn nested_at_f64(
    keys: &[NestedKey],
    t: f64,
    end: f64,
    duration: impl Fn(&NestedKey) -> f64,
) -> Option<(usize, f64, f64)> {
    let split = keys.partition_point(|k| f64::from(k.time) <= t);
    let i = split.checked_sub(1)?;
    let k = &keys[i];
    let until = keys.get(i + 1).map_or(end, |n| f64::from(n.time));
    Some((i, until, child_time_f64(k, t, duration(k))))
}

/// A nested timeline's own time at the parent's `t`.
pub fn child_time(k: &NestedKey, t: f32, duration: f32) -> f32 {
    child_time_f64(k, f64::from(t), f64::from(duration)) as f32
}

pub fn child_time_f64(k: &NestedKey, t: f64, duration: f64) -> f64 {
    let ct = ((t - f64::from(k.time)) * f64::from(k.speed)).max(0.0);
    if k.looping && duration > 0.0 {
        ct.rem_euclid(duration)
    } else {
        ct.min(duration)
    }
}

/// The parent's playback span `(a, b]` as the child's spans: shifted to the
/// key, scaled by its speed, cut to `[key, until)`, and split at each wrap
/// of a looping child (each a span of its own, the next from just before
/// 0 so a key at 0 fires again).
pub fn child_spans(k: &NestedKey, until: f32, duration: f32, a: f64, b: f64) -> Vec<(f64, f64)> {
    let (start, until) = (f64::from(k.time), f64::from(until));
    let lo = a.max(start - 1e-9);
    let hi = b.min(until);
    if hi <= lo {
        return Vec::new();
    }
    let speed = f64::from(k.speed);
    let map = |x: f64| {
        if x < start {
            -1e-9
        } else {
            (x - start) * speed
        }
    };
    let (ca, cb) = (map(lo), map(hi));
    let d = f64::from(duration);
    if !k.looping || d <= 0.0 {
        let cb = cb.min(d);
        return if cb > ca { vec![(ca, cb)] } else { Vec::new() };
    }
    let mut out = Vec::new();
    let mut lap = (ca.max(0.0) / d).floor();
    let mut span_from = ca - lap * d;
    loop {
        let off = lap * d;
        let to = cb.min(off + d) - off;
        if to > span_from {
            out.push((span_from, to));
        }
        if cb <= off + d || out.len() > 64 {
            break;
        }
        lap += 1.0;
        span_from = -1e-9;
    }
    out
}

/// The parts of a transform a track sets at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TransformAt {
    pub position: Option<Vec3>,
    pub quaternion: Option<Quat>,
    pub scale: Option<Vec3>,
}

pub fn transform_at(track: &TransformTrack, t: f32) -> TransformAt {
    transform_at_f64(track, f64::from(t))
}

pub fn transform_at_f64(track: &TransformTrack, t: f64) -> TransformAt {
    let k = &track.keys;
    let (time, ease) = (
        |k: &TransformKey| f64::from(k.time),
        |k: &TransformKey| k.ease,
    );
    TransformAt {
        position: channel_f64(k, t, time, ease, |k| k.position, lerp3),
        quaternion: channel_f64(k, t, time, ease, |k| k.quaternion, slerp),
        scale: channel_f64(k, t, time, ease, |k| k.scale, lerp3),
    }
}

/// The animation key in effect at `t` (the last at or before it) and the
/// clip's own time: `(t - key.time) * speed`, unwrapped.
pub fn clip_at(track: &AnimationTrack, t: f32) -> Option<(usize, f32)> {
    clip_at_f64(track, f64::from(t)).map(|(i, v)| (i, v as f32))
}

pub fn clip_at_f64(track: &AnimationTrack, t: f64) -> Option<(usize, f64)> {
    let split = track.keys.partition_point(|k| f64::from(k.time) <= t);
    let i = split.checked_sub(1)?;
    let k = &track.keys[i];
    Some((i, (t - f64::from(k.time)) * f64::from(k.speed)))
}

/// The video key playing at `t` and the video's time then: `from + (t −
/// key) · speed` (`None` before the first key).
pub fn video_at(track: &VideoTrack, t: f32) -> Option<(usize, f32)> {
    video_at_f64(track, f64::from(t)).map(|(i, v)| (i, v as f32))
}

/// Exact `f64` form of [`video_at`], avoiding `f32` precision drift in long
/// (>27 min) video timelines via `partition_point`.
pub fn video_at_f64(track: &VideoTrack, t: f64) -> Option<(usize, f64)> {
    let split = track.keys.partition_point(|k| f64::from(k.time) <= t);
    let i = split.checked_sub(1)?;
    let k = &track.keys[i];
    Some((
        i,
        f64::from(k.from) + (t - f64::from(k.time)) * f64::from(k.speed),
    ))
}

/// The key of a `scene` track whose scene is in the world at `t`: the last
/// at or before it, unless that one names none (`None` before the first
/// key too).
pub fn scene_at(keys: &[SceneKey], t: f32) -> Option<usize> {
    scene_at_f64(keys, f64::from(t))
}

pub fn scene_at_f64(keys: &[SceneKey], t: f64) -> Option<usize> {
    let split = keys.partition_point(|k| f64::from(k.time) <= t);
    let i = split.checked_sub(1)?;
    (!keys[i].scene.is_empty()).then_some(i)
}

/// A hotspot at a time: its id, bounding box (x, y, width, height in
/// fractions of the video frame), shape, kind, and label.
#[derive(Clone, Debug, PartialEq)]
pub struct HotspotAt<'a> {
    pub id: &'a str,
    pub rect: [f32; 4],
    pub shape: HotspotShape,
    pub kind: HotspotKind,
    pub label: &'a str,
}

/// The hotspots of a track at `t`, in the order their ids first appear:
/// each from its key at or before `t` (none before its first or from a
/// key `off`), moving with the next key's ease to its next key and held
/// after its last. Uses `partition_point` + linear map (eliminating O(K^2)).
pub fn hotspots_at(keys: &[HotspotKey], t: f32) -> Vec<HotspotAt<'_>> {
    hotspots_at_f64(keys, f64::from(t))
}

pub fn hotspots_at_f64(keys: &[HotspotKey], t: f64) -> Vec<HotspotAt<'_>> {
    let split = keys.partition_point(|k| f64::from(k.time) <= t);
    if split == 0 {
        return Vec::new();
    }
    let mut order: Vec<&str> = Vec::new();
    let mut latest: BTreeMap<&str, usize> = BTreeMap::new();
    for (idx, k) in keys[..split].iter().enumerate() {
        let id = k.id.as_str();
        if !latest.contains_key(id) {
            order.push(id);
        }
        latest.insert(id, idx);
    }
    let mut next_key: BTreeMap<&str, usize> = BTreeMap::new();
    let mut remaining = latest.values().filter(|&&idx| !keys[idx].off).count();
    if remaining > 0 {
        for (offset, k) in keys[split..].iter().enumerate() {
            let id = k.id.as_str();
            if let Some(&prev_idx) = latest.get(id)
                && !keys[prev_idx].off
                && !next_key.contains_key(id)
            {
                next_key.insert(id, split + offset);
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
            }
        }
    }
    let mut out = Vec::new();
    for id in order {
        let Some(&ai) = latest.get(id) else { continue };
        let a = &keys[ai];
        if a.off {
            continue;
        }
        let rect = match next_key.get(id).map(|&bi| &keys[bi]) {
            Some(b) if !b.off => {
                let span = f64::from(b.time) - f64::from(a.time);
                let frac = if span > 0.0 {
                    ((t - f64::from(a.time)) / span).clamp(0.0, 1.0) as f32
                } else {
                    1.0
                };
                let u = b.ease.apply(frac);
                std::array::from_fn(|i| a.rect[i] + (b.rect[i] - a.rect[i]) * u)
            }
            _ => a.rect,
        };
        out.push(HotspotAt {
            id,
            rect,
            shape: a.shape,
            kind: a.kind,
            label: &a.label,
        });
    }
    out
}

/// The caption showing at `t` in `locale` ([`CaptionTrack::keys_in`]): the
/// latest started that has not ended.
pub fn caption_at<'a>(
    track: &'a CaptionTrack,
    locale: &str,
    t: f32,
) -> Option<(usize, &'a CaptionKey)> {
    caption_at_f64(track, locale, f64::from(t))
}

pub fn caption_at_f64<'a>(
    track: &'a CaptionTrack,
    locale: &str,
    t: f64,
) -> Option<(usize, &'a CaptionKey)> {
    let keys = track.keys_in(locale);
    let split = keys.partition_point(|k| f64::from(k.time) <= t);
    for i in (0..split).rev() {
        if t < f64::from(keys[i].end) {
            return Some((i, &keys[i]));
        }
    }
    None
}

/// How a transition track covers the screen at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverAt {
    pub kind: TransitionKind,
    pub from: u32,
    pub color: Vec3,
    /// 0 clear to 1 covered.
    pub amount: f32,
    /// The cover is opening (it covered before).
    pub revealing: bool,
}

/// The cover at `t`, from the last transition at or before it; `None` when
/// nothing covers the screen.
pub fn cover_at(keys: &[TransitionKey], t: f32) -> Option<CoverAt> {
    cover_at_f64(keys, f64::from(t))
}

pub fn cover_at_f64(keys: &[TransitionKey], t: f64) -> Option<CoverAt> {
    let split = keys.partition_point(|k| f64::from(k.time) <= t);
    let k = &keys[split.checked_sub(1)?];
    let p = if k.duration > 0.0 {
        (((t - f64::from(k.time)) / f64::from(k.duration)).clamp(0.0, 1.0)) as f32
    } else {
        1.0
    };
    let held = k.duration > 0.0 && p < 1.0;
    let (amount, revealing) = match (k.kind, k.mode) {
        (TransitionKind::Cut, TransitionMode::Out) => (1.0, false),
        (TransitionKind::Cut, _) => (if held { 1.0 } else { 0.0 }, false),
        (_, TransitionMode::Out) => (p, false),
        (_, TransitionMode::In) => (1.0 - p, true),
        (_, TransitionMode::Through) if p < 0.5 => (p * 2.0, false),
        (_, TransitionMode::Through) => (2.0 - p * 2.0, true),
    };
    (amount > 0.0).then_some(CoverAt {
        kind: k.kind,
        from: k.from,
        color: k.color,
        amount: amount.min(1.0),
        revealing,
    })
}

/// A music key's gain at `t` (its volume through its fades), or `None`
/// outside `time..end` (`end` defaults to the timeline's duration).
pub fn music_gain(k: &MusicKey, t: f32, duration: f32) -> Option<f32> {
    let end = k.end.unwrap_or(duration);
    if t < k.time || t >= end {
        return None;
    }
    let fin = if k.fade_in > 0.0 {
        ((t - k.time) / k.fade_in).min(1.0)
    } else {
        1.0
    };
    let fout = if k.fade_out > 0.0 {
        ((end - t) / k.fade_out).min(1.0)
    } else {
        1.0
    };
    Some(k.volume * fin * fout)
}

/// Whether a key at `time` is passed going from `from` (exclusive) to `to`
/// (inclusive).
pub fn crossed(time: f32, from: f64, to: f64) -> bool {
    let t = f64::from(time);
    t > from && t <= to
}
