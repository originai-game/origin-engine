//! Native binary codec for cooked [`Timeline`] and scene [`PathDesc`] lists.
//!
//! Uses `og_core::bytes::{ByteWriter, ByteReader}`: deterministic little-endian
//! bytes with exact IEEE-754 float bit patterns, strict bounds checks and no
//! trailing bytes.

use super::*;
use crate::captions::CaptionSpan;
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::ease::{EASES, Ease, StepPosition};

const TIMELINE_MAGIC: &[u8; 4] = b"OGTL";
const PATHS_MAGIC: &[u8; 4] = b"OGPT";
const CODEC_VERSION: u32 = 1;

fn write_opt_f32(w: &mut ByteWriter<'_>, v: Option<f32>) {
    match v {
        None => w.u8(0),
        Some(x) => {
            w.u8(1);
            w.f32(x);
        }
    }
}

fn read_opt_f32(r: &mut ByteReader<'_>) -> Result<Option<f32>, String> {
    match r.u8().map_err(|e| e.to_string())? {
        0 => Ok(None),
        1 => Ok(Some(r.f32().map_err(|e| e.to_string())?)),
        t => Err(format!("invalid optional f32 tag {t}")),
    }
}

fn write_opt_vec3(w: &mut ByteWriter<'_>, v: Option<Vec3>) {
    match v {
        None => w.u8(0),
        Some(x) => {
            w.u8(1);
            w.vec3(x);
        }
    }
}

fn read_opt_vec3(r: &mut ByteReader<'_>) -> Result<Option<Vec3>, String> {
    match r.u8().map_err(|e| e.to_string())? {
        0 => Ok(None),
        1 => Ok(Some(r.vec3().map_err(|e| e.to_string())?)),
        t => Err(format!("invalid optional Vec3 tag {t}")),
    }
}

fn write_opt_quat(w: &mut ByteWriter<'_>, v: Option<Quat>) {
    match v {
        None => w.u8(0),
        Some(q) => {
            w.u8(1);
            w.quat(q);
        }
    }
}

fn read_opt_quat(r: &mut ByteReader<'_>) -> Result<Option<Quat>, String> {
    match r.u8().map_err(|e| e.to_string())? {
        0 => Ok(None),
        1 => Ok(Some(r.quat().map_err(|e| e.to_string())?)),
        t => Err(format!("invalid optional Quat tag {t}")),
    }
}

fn write_opt_str(w: &mut ByteWriter<'_>, v: Option<&str>) {
    match v {
        None => w.u8(0),
        Some(s) => {
            w.u8(1);
            w.str(s);
        }
    }
}

fn read_opt_str(r: &mut ByteReader<'_>) -> Result<Option<String>, String> {
    match r.u8().map_err(|e| e.to_string())? {
        0 => Ok(None),
        1 => Ok(Some(r.str().map_err(|e| e.to_string())?.to_owned())),
        t => Err(format!("invalid optional string tag {t}")),
    }
}

fn write_ease(w: &mut ByteWriter<'_>, e: Ease) {
    match e {
        Ease::CubicBezier(p) => {
            w.u8(1);
            for v in p {
                w.f32(v);
            }
        }
        Ease::Steps { count, position } => {
            w.u8(2);
            w.u32(count);
            w.u8(position as u8);
        }
        Ease::Points(pts) => {
            w.u8(3);
            w.length(pts.len());
            for [x, y] in pts {
                w.f32(*x);
                w.f32(*y);
            }
        }
        named => {
            w.u8(0);
            w.u8(named.code() as u8);
        }
    }
}

fn read_ease(r: &mut ByteReader<'_>) -> Result<Ease, String> {
    let e = match r.u8().map_err(|e| e.to_string())? {
        0 => {
            let code = r.u8().map_err(|e| e.to_string())? as usize;
            *EASES
                .get(code)
                .ok_or_else(|| format!("invalid ease code {code}"))?
        }
        1 => {
            let p = [
                r.f32().map_err(|e| e.to_string())?,
                r.f32().map_err(|e| e.to_string())?,
                r.f32().map_err(|e| e.to_string())?,
                r.f32().map_err(|e| e.to_string())?,
            ];
            Ease::CubicBezier(p)
        }
        2 => {
            let count = r.u32().map_err(|e| e.to_string())?;
            let position = match r.u8().map_err(|e| e.to_string())? {
                0 => StepPosition::JumpStart,
                1 => StepPosition::JumpEnd,
                2 => StepPosition::JumpNone,
                3 => StepPosition::JumpBoth,
                p => return Err(format!("invalid ease step position {p}")),
            };
            Ease::Steps { count, position }
        }
        3 => {
            let count = r.count(8).map_err(|e| e.to_string())?;
            let mut pts = Vec::with_capacity(count);
            for _ in 0..count {
                pts.push([
                    r.f32().map_err(|e| e.to_string())?,
                    r.f32().map_err(|e| e.to_string())?,
                ]);
            }
            if pts.len() < 2 {
                return Err("linear() ease needs at least two points".into());
            }
            Ease::linear(&pts)
        }
        t => return Err(format!("invalid ease tag {t}")),
    };
    if !e.is_valid() {
        return Err("invalid ease parameters".into());
    }
    Ok(e)
}

fn write_path(w: &mut ByteWriter<'_>, name: &str, desc: &PathDesc) {
    w.str(name);
    w.u8(desc.kind.code() as u8);
    w.bool(desc.closed);
    w.f32(desc.tension);
    w.length(desc.points.len());
    for &p in &desc.points {
        w.vec3(p);
    }
}

fn read_path(r: &mut ByteReader<'_>) -> Result<(String, PathDesc), String> {
    let name = r.str().map_err(|e| e.to_string())?.to_owned();
    let kind_code = u32::from(r.u8().map_err(|e| e.to_string())?);
    let kind =
        PathKind::from_code(kind_code).ok_or_else(|| format!("invalid path kind {kind_code}"))?;
    let closed = r.bool().map_err(|e| e.to_string())?;
    let tension = r.f32().map_err(|e| e.to_string())?;
    let count = r.count(12).map_err(|e| e.to_string())?;
    let mut points = Vec::with_capacity(count);
    for _ in 0..count {
        points.push(r.vec3().map_err(|e| e.to_string())?);
    }
    Ok((
        name,
        PathDesc {
            points,
            closed,
            kind,
            tension,
        },
    ))
}

fn write_caption_keys(w: &mut ByteWriter<'_>, keys: &[CaptionKey]) {
    w.length(keys.len());
    for k in keys {
        w.f32(k.time);
        w.f32(k.end);
        w.str(&k.text);
        w.str(&k.speaker);
        w.str(&k.position);
        w.length(k.spans.len());
        for s in &k.spans {
            w.str(&s.name);
            w.u32(s.position);
            w.u32(s.length);
            w.str(&s.color);
        }
    }
}

fn read_caption_keys(r: &mut ByteReader<'_>) -> Result<Vec<CaptionKey>, String> {
    let count = r.count(24).map_err(|e| e.to_string())?;
    let mut keys = Vec::with_capacity(count);
    for _ in 0..count {
        let time = r.f32().map_err(|e| e.to_string())?;
        let end = r.f32().map_err(|e| e.to_string())?;
        let text = r.str().map_err(|e| e.to_string())?.to_owned();
        let speaker = r.str().map_err(|e| e.to_string())?.to_owned();
        let position = r.str().map_err(|e| e.to_string())?.to_owned();
        let span_count = r.count(16).map_err(|e| e.to_string())?;
        let mut spans = Vec::with_capacity(span_count);
        for _ in 0..span_count {
            spans.push(CaptionSpan {
                name: r.str().map_err(|e| e.to_string())?.to_owned(),
                position: r.u32().map_err(|e| e.to_string())?,
                length: r.u32().map_err(|e| e.to_string())?,
                color: r.str().map_err(|e| e.to_string())?.to_owned(),
            });
        }
        keys.push(CaptionKey {
            time,
            end,
            text,
            speaker,
            spans,
            position,
        });
    }
    Ok(keys)
}

fn write_track(w: &mut ByteWriter<'_>, track: &Track) {
    match track {
        Track::Camera(c) => {
            w.u8(0);
            match &c.mode {
                CameraMode::Keys => w.u8(0),
                CameraMode::Rail(p) => {
                    w.u8(1);
                    w.str(p);
                }
                CameraMode::Follow(e) => {
                    w.u8(2);
                    w.str(e);
                }
            }
            w.f32(c.blend_in);
            w.f32(c.blend_out);
            w.length(c.keys.len());
            for k in &c.keys {
                w.f32(k.time);
                write_ease(w, k.ease);
                write_opt_vec3(w, k.position);
                write_opt_vec3(w, k.target);
                write_opt_f32(w, k.at);
                write_opt_f32(w, k.fov);
                write_opt_f32(w, k.roll);
                write_opt_f32(w, k.focus);
                write_opt_str(w, k.focus_on.as_deref());
                write_opt_f32(w, k.focus_range);
            }
        }
        Track::Transform(t) => {
            w.u8(1);
            w.str(&t.entity);
            w.length(t.keys.len());
            for k in &t.keys {
                w.f32(k.time);
                write_ease(w, k.ease);
                write_opt_vec3(w, k.position);
                write_opt_quat(w, k.quaternion);
                write_opt_vec3(w, k.scale);
            }
        }
        Track::Animation(a) => {
            w.u8(2);
            w.str(&a.entity);
            w.str(&a.model);
            w.length(a.keys.len());
            for k in &a.keys {
                w.f32(k.time);
                w.str(&k.clip);
                w.f32(k.speed);
                w.f32(k.blend_in);
                w.bool(k.looping);
            }
        }
        Track::Audio(keys) => {
            w.u8(3);
            w.length(keys.len());
            for k in keys {
                w.f32(k.time);
                w.str(&k.sound);
                w.f32(k.volume);
                w.f32(k.pitch);
                w.u32(k.bus);
            }
        }
        Track::Music(keys) => {
            w.u8(4);
            w.length(keys.len());
            for k in keys {
                w.f32(k.time);
                w.str(&k.sound);
                w.f32(k.volume);
                w.f32(k.fade_in);
                w.f32(k.fade_out);
                write_opt_f32(w, k.end);
                w.bool(k.looping);
                w.u32(k.bus);
            }
        }
        Track::Caption(c) => {
            w.u8(5);
            write_caption_keys(w, &c.keys);
            w.length(c.locales.len());
            for (tag, keys) in &c.locales {
                w.str(tag);
                write_caption_keys(w, keys);
            }
        }
        Track::Event(keys) => {
            w.u8(6);
            w.length(keys.len());
            for k in keys {
                w.f32(k.time);
                w.str(&k.action);
                w.bool(k.retroactive);
            }
        }
        Track::Transition(keys) => {
            w.u8(7);
            w.length(keys.len());
            for k in keys {
                w.f32(k.time);
                w.u8(k.kind as u8);
                w.u8(k.mode as u8);
                w.f32(k.duration);
                w.vec3(k.color);
                w.u32(k.from);
            }
        }
        Track::Marker(keys) => {
            w.u8(8);
            w.length(keys.len());
            for k in keys {
                w.f32(k.time);
                w.str(&k.name);
            }
        }
        Track::Fields(f) => {
            w.u8(9);
            w.u8(f.kind as u8);
            w.str(&f.entity);
            w.u32(f.index);
            w.length(f.keys.len());
            for k in &f.keys {
                w.f32(k.time);
                write_ease(w, k.ease);
                w.length(k.values.len());
                for (name, val) in &k.values {
                    w.str(name);
                    match val {
                        FieldValue::Numbers(nums) => {
                            w.u8(0);
                            w.length(nums.len());
                            for &n in nums {
                                w.f32(n);
                            }
                        }
                        FieldValue::Word(word) => {
                            w.u8(1);
                            w.str(word);
                        }
                    }
                }
            }
        }
        Track::Timeline(keys) => {
            w.u8(10);
            w.length(keys.len());
            for k in keys {
                w.f32(k.time);
                w.str(&k.play);
                w.f32(k.speed);
                w.bool(k.looping);
            }
        }
        Track::Shot(keys) => {
            w.u8(11);
            w.length(keys.len());
            for k in keys {
                w.f32(k.time);
                w.str(&k.camera);
                w.f32(k.blend);
                write_ease(w, k.ease);
            }
        }
        Track::Vfx(keys) => {
            w.u8(12);
            w.length(keys.len());
            for k in keys {
                w.f32(k.time);
                w.str(&k.effect);
                w.str(&k.at);
                w.vec3(k.position);
                w.quat(k.quaternion);
                w.f32(k.scale);
                w.u32(k.seed);
            }
        }
        Track::Video(v) => {
            w.u8(13);
            w.str(&v.entity);
            w.u8(v.layer as u8);
            w.length(v.keys.len());
            for k in &v.keys {
                w.f32(k.time);
                w.str(&k.video);
                w.f32(k.from);
                w.f32(k.speed);
            }
        }
        Track::Hotspot(keys) => {
            w.u8(14);
            w.length(keys.len());
            for k in keys {
                w.f32(k.time);
                w.str(&k.id);
                for v in k.rect {
                    w.f32(v);
                }
                w.u8(k.shape as u8);
                w.u8(k.kind as u8);
                w.str(&k.label);
                write_ease(w, k.ease);
                w.bool(k.off);
            }
        }
        Track::Scene(keys) => {
            w.u8(15);
            w.length(keys.len());
            for k in keys {
                w.f32(k.time);
                w.str(&k.scene);
            }
        }
    }
}

fn read_track(r: &mut ByteReader<'_>) -> Result<Track, String> {
    let tag = r.u8().map_err(|e| e.to_string())?;
    Ok(match tag {
        0 => {
            let mode = match r.u8().map_err(|e| e.to_string())? {
                0 => CameraMode::Keys,
                1 => CameraMode::Rail(r.str().map_err(|e| e.to_string())?.to_owned()),
                2 => CameraMode::Follow(r.str().map_err(|e| e.to_string())?.to_owned()),
                m => return Err(format!("invalid camera mode {m}")),
            };
            let blend_in = r.f32().map_err(|e| e.to_string())?;
            let blend_out = r.f32().map_err(|e| e.to_string())?;
            let count = r.count(13).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(CameraKey {
                    time: r.f32().map_err(|e| e.to_string())?,
                    ease: read_ease(r)?,
                    position: read_opt_vec3(r)?,
                    target: read_opt_vec3(r)?,
                    at: read_opt_f32(r)?,
                    fov: read_opt_f32(r)?,
                    roll: read_opt_f32(r)?,
                    focus: read_opt_f32(r)?,
                    focus_on: read_opt_str(r)?,
                    focus_range: read_opt_f32(r)?,
                });
            }
            Track::Camera(CameraTrack {
                mode,
                keys,
                blend_in,
                blend_out,
            })
        }
        1 => {
            let entity = r.str().map_err(|e| e.to_string())?.to_owned();
            let count = r.count(8).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(TransformKey {
                    time: r.f32().map_err(|e| e.to_string())?,
                    ease: read_ease(r)?,
                    position: read_opt_vec3(r)?,
                    quaternion: read_opt_quat(r)?,
                    scale: read_opt_vec3(r)?,
                });
            }
            Track::Transform(TransformTrack { entity, keys })
        }
        2 => {
            let entity = r.str().map_err(|e| e.to_string())?.to_owned();
            let model = r.str().map_err(|e| e.to_string())?.to_owned();
            let count = r.count(17).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(AnimationKey {
                    time: r.f32().map_err(|e| e.to_string())?,
                    clip: r.str().map_err(|e| e.to_string())?.to_owned(),
                    speed: r.f32().map_err(|e| e.to_string())?,
                    blend_in: r.f32().map_err(|e| e.to_string())?,
                    looping: r.bool().map_err(|e| e.to_string())?,
                });
            }
            Track::Animation(AnimationTrack {
                entity,
                model,
                keys,
            })
        }
        3 => {
            let count = r.count(20).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(SoundKey {
                    time: r.f32().map_err(|e| e.to_string())?,
                    sound: r.str().map_err(|e| e.to_string())?.to_owned(),
                    volume: r.f32().map_err(|e| e.to_string())?,
                    pitch: r.f32().map_err(|e| e.to_string())?,
                    bus: r.u32().map_err(|e| e.to_string())?,
                });
            }
            Track::Audio(keys)
        }
        4 => {
            let count = r.count(26).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(MusicKey {
                    time: r.f32().map_err(|e| e.to_string())?,
                    sound: r.str().map_err(|e| e.to_string())?.to_owned(),
                    volume: r.f32().map_err(|e| e.to_string())?,
                    fade_in: r.f32().map_err(|e| e.to_string())?,
                    fade_out: r.f32().map_err(|e| e.to_string())?,
                    end: read_opt_f32(r)?,
                    looping: r.bool().map_err(|e| e.to_string())?,
                    bus: r.u32().map_err(|e| e.to_string())?,
                });
            }
            Track::Music(keys)
        }
        5 => {
            let keys = read_caption_keys(r)?;
            let locale_count = r.count(8).map_err(|e| e.to_string())?;
            let mut locales = Vec::with_capacity(locale_count);
            for _ in 0..locale_count {
                let tag = r.str().map_err(|e| e.to_string())?.to_owned();
                let lkeys = read_caption_keys(r)?;
                locales.push((tag, lkeys));
            }
            Track::Caption(CaptionTrack { keys, locales })
        }
        6 => {
            let count = r.count(9).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(EventKey {
                    time: r.f32().map_err(|e| e.to_string())?,
                    action: r.str().map_err(|e| e.to_string())?.to_owned(),
                    retroactive: r.bool().map_err(|e| e.to_string())?,
                });
            }
            Track::Event(keys)
        }
        7 => {
            let count = r.count(26).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                let time = r.f32().map_err(|e| e.to_string())?;
                let kind = match r.u8().map_err(|e| e.to_string())? {
                    0 => TransitionKind::Cut,
                    1 => TransitionKind::Fade,
                    2 => TransitionKind::Wipe,
                    3 => TransitionKind::Dissolve,
                    4 => TransitionKind::Iris,
                    5 => TransitionKind::Slide,
                    k => return Err(format!("invalid transition kind {k}")),
                };
                let mode = match r.u8().map_err(|e| e.to_string())? {
                    0 => TransitionMode::Through,
                    1 => TransitionMode::In,
                    2 => TransitionMode::Out,
                    m => return Err(format!("invalid transition mode {m}")),
                };
                let duration = r.f32().map_err(|e| e.to_string())?;
                let color = r.vec3().map_err(|e| e.to_string())?;
                let from = r.u32().map_err(|e| e.to_string())?;
                keys.push(TransitionKey {
                    time,
                    kind,
                    mode,
                    duration,
                    color,
                    from,
                });
            }
            Track::Transition(keys)
        }
        8 => {
            let count = r.count(8).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(MarkerKey {
                    time: r.f32().map_err(|e| e.to_string())?,
                    name: r.str().map_err(|e| e.to_string())?.to_owned(),
                });
            }
            Track::Marker(keys)
        }
        9 => {
            let kind_idx = r.u8().map_err(|e| e.to_string())? as usize;
            let kind = *FieldsKind::ALL
                .get(kind_idx)
                .ok_or_else(|| format!("invalid fields track kind {kind_idx}"))?;
            let entity = r.str().map_err(|e| e.to_string())?.to_owned();
            let index = r.u32().map_err(|e| e.to_string())?;
            let key_count = r.count(9).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(key_count);
            for _ in 0..key_count {
                let time = r.f32().map_err(|e| e.to_string())?;
                let ease = read_ease(r)?;
                let val_count = r.count(9).map_err(|e| e.to_string())?;
                let mut values = Vec::with_capacity(val_count);
                for _ in 0..val_count {
                    let name = r.str().map_err(|e| e.to_string())?.to_owned();
                    let val = match r.u8().map_err(|e| e.to_string())? {
                        0 => {
                            let n = r.count(4).map_err(|e| e.to_string())?;
                            let mut nums = Vec::with_capacity(n);
                            for _ in 0..n {
                                nums.push(r.f32().map_err(|e| e.to_string())?);
                            }
                            FieldValue::Numbers(nums)
                        }
                        1 => FieldValue::Word(r.str().map_err(|e| e.to_string())?.to_owned()),
                        t => return Err(format!("invalid field value tag {t}")),
                    };
                    values.push((name, val));
                }
                keys.push(FieldKey { time, ease, values });
            }
            Track::Fields(FieldsTrack {
                kind,
                entity,
                index,
                keys,
            })
        }
        10 => {
            let count = r.count(13).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(NestedKey {
                    time: r.f32().map_err(|e| e.to_string())?,
                    play: r.str().map_err(|e| e.to_string())?.to_owned(),
                    speed: r.f32().map_err(|e| e.to_string())?,
                    looping: r.bool().map_err(|e| e.to_string())?,
                });
            }
            Track::Timeline(keys)
        }
        11 => {
            let count = r.count(13).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(ShotKey {
                    time: r.f32().map_err(|e| e.to_string())?,
                    camera: r.str().map_err(|e| e.to_string())?.to_owned(),
                    blend: r.f32().map_err(|e| e.to_string())?,
                    ease: read_ease(r)?,
                });
            }
            Track::Shot(keys)
        }
        12 => {
            let count = r.count(32).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(VfxKey {
                    time: r.f32().map_err(|e| e.to_string())?,
                    effect: r.str().map_err(|e| e.to_string())?.to_owned(),
                    at: r.str().map_err(|e| e.to_string())?.to_owned(),
                    position: r.vec3().map_err(|e| e.to_string())?,
                    quaternion: r.quat().map_err(|e| e.to_string())?,
                    scale: r.f32().map_err(|e| e.to_string())?,
                    seed: r.u32().map_err(|e| e.to_string())?,
                });
            }
            Track::Vfx(keys)
        }
        13 => {
            let entity = r.str().map_err(|e| e.to_string())?.to_owned();
            let layer = match r.u8().map_err(|e| e.to_string())? {
                0 => VideoLayer::Over,
                1 => VideoLayer::Under,
                l => return Err(format!("invalid video layer {l}")),
            };
            let count = r.count(16).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(VideoKey {
                    time: r.f32().map_err(|e| e.to_string())?,
                    video: r.str().map_err(|e| e.to_string())?.to_owned(),
                    from: r.f32().map_err(|e| e.to_string())?,
                    speed: r.f32().map_err(|e| e.to_string())?,
                });
            }
            Track::Video(VideoTrack {
                entity,
                layer,
                keys,
            })
        }
        14 => {
            let count = r.count(33).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                let time = r.f32().map_err(|e| e.to_string())?;
                let id = r.str().map_err(|e| e.to_string())?.to_owned();
                let rect = [
                    r.f32().map_err(|e| e.to_string())?,
                    r.f32().map_err(|e| e.to_string())?,
                    r.f32().map_err(|e| e.to_string())?,
                    r.f32().map_err(|e| e.to_string())?,
                ];
                let shape = match r.u8().map_err(|e| e.to_string())? {
                    0 => HotspotShape::Rect,
                    1 => HotspotShape::Circle,
                    s => return Err(format!("invalid hotspot shape {s}")),
                };
                let kind = match r.u8().map_err(|e| e.to_string())? {
                    0 => HotspotKind::Choice,
                    1 => HotspotKind::Inspect,
                    k => return Err(format!("invalid hotspot kind {k}")),
                };
                let label = r.str().map_err(|e| e.to_string())?.to_owned();
                let ease = read_ease(r)?;
                let off = r.bool().map_err(|e| e.to_string())?;
                keys.push(HotspotKey {
                    time,
                    id,
                    rect,
                    shape,
                    kind,
                    label,
                    ease,
                    off,
                });
            }
            Track::Hotspot(keys)
        }
        15 => {
            let count = r.count(8).map_err(|e| e.to_string())?;
            let mut keys = Vec::with_capacity(count);
            for _ in 0..count {
                keys.push(SceneKey {
                    time: r.f32().map_err(|e| e.to_string())?,
                    scene: r.str().map_err(|e| e.to_string())?.to_owned(),
                });
            }
            Track::Scene(keys)
        }
        t => return Err(format!("invalid track kind tag {t}")),
    })
}

impl Timeline {
    /// Encodes the timeline as deterministic native binary bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = ByteWriter::new(&mut out);
        w.bytes(TIMELINE_MAGIC);
        w.u32(CODEC_VERSION);
        w.str(&self.name);
        w.f32(self.duration);
        w.length(self.paths.len());
        for (name, desc) in &self.paths {
            write_path(&mut w, name, desc);
        }
        w.length(self.tracks.len());
        for track in &self.tracks {
            write_track(&mut w, track);
        }
        out
    }

    /// Decodes a timeline produced by [`Timeline::to_bytes`].
    pub fn from_bytes(bytes: &[u8]) -> Result<Timeline, String> {
        let mut r = ByteReader::new(bytes, "og.TimelineAsset");
        let magic = r.array::<4>().map_err(|e| e.to_string())?;
        if &magic != TIMELINE_MAGIC {
            return Err("invalid timeline magic".into());
        }
        let version = r.u32().map_err(|e| e.to_string())?;
        if version != CODEC_VERSION {
            return Err(format!("unsupported timeline codec version {version}"));
        }
        let name = r.str().map_err(|e| e.to_string())?.to_owned();
        let duration = r.f32().map_err(|e| e.to_string())?;
        let path_count = r.count(14).map_err(|e| e.to_string())?;
        let mut paths = Vec::with_capacity(path_count);
        for _ in 0..path_count {
            paths.push(read_path(&mut r)?);
        }
        let track_count = r.count(1).map_err(|e| e.to_string())?;
        let mut tracks = Vec::with_capacity(track_count);
        for _ in 0..track_count {
            tracks.push(read_track(&mut r)?);
        }
        r.finish().map_err(|e| e.to_string())?;
        Ok(Timeline {
            name,
            duration,
            paths,
            tracks,
        })
    }
}

/// Encodes a scene's named paths as deterministic native binary bytes.
pub fn paths_to_bytes(paths: &[(String, PathDesc)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut w = ByteWriter::new(&mut out);
    w.bytes(PATHS_MAGIC);
    w.u32(CODEC_VERSION);
    w.length(paths.len());
    for (name, desc) in paths {
        write_path(&mut w, name, desc);
    }
    out
}

/// Decodes bytes produced by [`paths_to_bytes`].
pub fn paths_from_bytes(bytes: &[u8]) -> Result<Vec<(String, PathDesc)>, String> {
    let mut r = ByteReader::new(bytes, "og.Scene paths");
    let magic = r.array::<4>().map_err(|e| e.to_string())?;
    if &magic != PATHS_MAGIC {
        return Err("invalid scene paths magic".into());
    }
    let version = r.u32().map_err(|e| e.to_string())?;
    if version != CODEC_VERSION {
        return Err(format!("unsupported scene paths codec version {version}"));
    }
    let count = r.count(14).map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        out.push(read_path(&mut r)?);
    }
    r.finish().map_err(|e| e.to_string())?;
    Ok(out)
}
