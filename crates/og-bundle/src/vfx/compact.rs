//! Compact JSON serializer and deserializer for composed [`Vfx`] declarations.
//!
//! Omits every field equal to its canonical default (`at: 0`, `life: 0`, zero
//! `offset`/`rotate`/`velocity`/`acceleration`, `looping: false`, empty
//! `events`/`params`, `seed: 0`, unit `[1, 1, 1, 1]` tints, default `FxLook`,
//! etc.) and normalizes IEEE-754 f32 mantissa noise (e.g. `1.4500000476837158`
//! -> `1.45`) to shortest decimal up to 4 fractional digits when within `1e-5`.
//!
//! Kept orthogonal to [`super::cooked`] (`bincode` positional binary format) so
//! cooked `.ogb` blobs retain zero-overhead positional encoding while authored
//! and exported JSON/TS declarations shrink by `>= 65%`.

use super::{Vfx, VfxElement, VfxEventKey, VfxFacing, VfxKind, VfxParam, VfxScreen, VfxShape};
use glam::Vec3;
use og_render_data::{BeamPath, ColorSource, Curve, EffectRing, EffectValue, FxLook};
use serde_json::{Map, Number, Value};

const FLOAT_EPS: f64 = 1e-5;

/// Normalizes an `f32` to a clean `f64` for JSON serialization, removing
/// IEEE-754 single-precision mantissa noise (`1.4500000476837158` -> `1.45`).
pub fn compact_f32(v: f32) -> f64 {
    if !v.is_finite() || v == 0.0 {
        return 0.0;
    }
    let raw = f64::from(v);
    for scale in [1.0, 10.0, 100.0, 1_000.0, 10_000.0] {
        let rounded = (raw * scale).round() / scale;
        if (raw - rounded).abs() < FLOAT_EPS {
            return if rounded == 0.0 { 0.0 } else { rounded };
        }
    }
    raw
}

fn json_num(v: f32) -> Value {
    let f = compact_f32(v);
    if f.fract() == 0.0 && f.abs() < 9e15 {
        Value::Number(Number::from(f as i64))
    } else {
        Number::from_f64(f).map_or_else(|| Value::Number(Number::from(0)), Value::Number)
    }
}

fn json_vec2(v: [f32; 2]) -> Value {
    Value::Array(vec![json_num(v[0]), json_num(v[1])])
}

fn json_vec3(v: [f32; 3]) -> Value {
    Value::Array(vec![json_num(v[0]), json_num(v[1]), json_num(v[2])])
}

fn json_vec4(v: [f32; 4]) -> Value {
    Value::Array(vec![
        json_num(v[0]),
        json_num(v[1]),
        json_num(v[2]),
        json_num(v[3]),
    ])
}

fn is_zero_vec3(v: Vec3) -> bool {
    v.x == 0.0 && v.y == 0.0 && v.z == 0.0
}

fn is_one_rgba(c: [f32; 4]) -> bool {
    c == [1.0, 1.0, 1.0, 1.0]
}

fn is_one_rgb(c: [f32; 3]) -> bool {
    c == [1.0, 1.0, 1.0]
}

fn effect_value_to_json(v: &EffectValue) -> Value {
    match v {
        EffectValue::Constant(c) => json_num(*c),
        EffectValue::Random([min, max]) => {
            let mut m = Map::new();
            m.insert("kind".into(), Value::String("random".into()));
            m.insert("min".into(), json_num(*min));
            m.insert("max".into(), json_num(*max));
            Value::Object(m)
        }
        EffectValue::Curve(curve) => {
            let mut m = Map::new();
            m.insert("kind".into(), Value::String("curve".into()));
            m.insert(
                "keys".into(),
                Value::Array(
                    curve
                        .keys
                        .iter()
                        .map(|&(t, val)| Value::Array(vec![json_num(t), json_num(val)]))
                        .collect(),
                ),
            );
            Value::Object(m)
        }
    }
}

fn fx_look_to_json(look: FxLook) -> Value {
    let mut m = Map::new();
    match look {
        FxLook::Emissive {
            opacity,
            exposure_weight,
        } => {
            m.insert("kind".into(), Value::String("emissive".into()));
            if opacity != 0.0 {
                m.insert("opacity".into(), json_num(opacity));
            }
            if exposure_weight != 0.0 {
                m.insert("exposureWeight".into(), json_num(exposure_weight));
            }
        }
        FxLook::Medium { phase, thick, torn } => {
            m.insert("kind".into(), Value::String("medium".into()));
            if (phase - 0.55).abs() > 1e-6 {
                m.insert("phase".into(), json_num(phase));
            }
            if thick != 0.0 {
                m.insert("thick".into(), json_num(thick));
            }
            if torn != 0.0 {
                m.insert("torn".into(), json_num(torn));
            }
        }
        FxLook::Surface {
            roughness,
            translucency,
        } => {
            m.insert("kind".into(), Value::String("surface".into()));
            if (roughness - 1.0).abs() > 1e-6 {
                m.insert("roughness".into(), json_num(roughness));
            }
            if translucency != 0.0 {
                m.insert("translucency".into(), json_num(translucency));
            }
        }
        FxLook::Distortion { strength } => {
            m.insert("kind".into(), Value::String("distortion".into()));
            m.insert("strength".into(), json_num(strength));
        }
        FxLook::Multiply => {
            m.insert("kind".into(), Value::String("multiply".into()));
        }
        FxLook::Subtract => {
            m.insert("kind".into(), Value::String("subtract".into()));
        }
    }
    Value::Object(m)
}

fn color_source_to_json(src: ColorSource) -> Value {
    let mut m = Map::new();
    match src {
        ColorSource::Literal { rgba } => {
            m.insert("kind".into(), Value::String("literal".into()));
            m.insert("rgba".into(), json_vec4(rgba));
        }
        ColorSource::LookOutline { alpha } => {
            m.insert("kind".into(), Value::String("lookOutline".into()));
            if (alpha - 1.0).abs() > 1e-6 {
                m.insert("alpha".into(), json_num(alpha));
            }
        }
        ColorSource::LookAccent { index, alpha } => {
            m.insert("kind".into(), Value::String("lookAccent".into()));
            if index != 0 {
                m.insert("index".into(), Value::Number(Number::from(index)));
            }
            if (alpha - 1.0).abs() > 1e-6 {
                m.insert("alpha".into(), json_num(alpha));
            }
        }
        ColorSource::MoodTinted { base, mood_weight } => {
            m.insert("kind".into(), Value::String("moodTinted".into()));
            m.insert("base".into(), json_vec4(base));
            m.insert("moodWeight".into(), json_num(mood_weight));
        }
    }
    Value::Object(m)
}

/// A part written in its native fields, its floats without mantissa noise.
fn native(part: &impl serde::Serialize) -> Value {
    fn clean(v: &mut Value) {
        match v {
            Value::Number(n) if n.is_f64() => *v = json_num(n.as_f64().unwrap_or(0.0) as f32),
            Value::Array(a) => a.iter_mut().for_each(clean),
            Value::Object(m) => m.values_mut().for_each(clean),
            _ => {}
        }
    }
    let mut v = serde_json::to_value(part).unwrap_or_default();
    clean(&mut v);
    v
}

/// What [`native`] wrote under `key`.
fn from_native<T: serde::de::DeserializeOwned>(
    m: &Map<String, Value>,
    key: &str,
) -> Result<T, String> {
    let v = m.get(key).ok_or_else(|| format!("needs `{key}`"))?;
    serde_json::from_value(v.clone()).map_err(|e| format!("`{key}`: {e}"))
}

fn shape_to_json(shape: &VfxShape) -> Value {
    let mut m = Map::new();
    match shape {
        VfxShape::Sphere => {
            m.insert("kind".into(), Value::String("sphere".into()));
        }
        VfxShape::Quad => {
            m.insert("kind".into(), Value::String("quad".into()));
        }
        VfxShape::Box => {
            m.insert("kind".into(), Value::String("box".into()));
        }
        VfxShape::Cylinder => {
            m.insert("kind".into(), Value::String("cylinder".into()));
        }
        VfxShape::Model(asset) => {
            m.insert("kind".into(), Value::String("model".into()));
            m.insert("asset".into(), Value::String(asset.clone()));
        }
        VfxShape::Generated(shape) => {
            m.insert("kind".into(), Value::String("generated".into()));
            m.insert("from".into(), native(shape));
        }
        VfxShape::Ring(ring) => {
            m.insert("kind".into(), Value::String("ring".into()));
            if let Some(r) = ring {
                let d = EffectRing::default();
                let mut rm = Map::new();
                if r.inner != d.inner {
                    rm.insert("inner".into(), json_num(r.inner));
                }
                if r.band != d.band {
                    rm.insert("band".into(), json_num(r.band));
                }
                if r.height != d.height {
                    rm.insert("height".into(), json_vec2(r.height));
                }
                if r.start != d.start {
                    rm.insert("start".into(), json_num(r.start));
                }
                if r.length != d.length {
                    rm.insert("length".into(), json_num(r.length));
                }
                if r.width != d.width {
                    rm.insert("width".into(), json_vec3(r.width));
                }
                if r.segments != d.segments {
                    rm.insert("segments".into(), Value::Number(Number::from(r.segments)));
                }
                if r.colors != d.colors {
                    rm.insert(
                        "colors".into(),
                        Value::Array(r.colors.iter().map(|&c| json_vec4(c)).collect()),
                    );
                }
                if !rm.is_empty() {
                    m.insert("ring".into(), Value::Object(rm));
                }
            }
        }
    }
    Value::Object(m)
}

fn kind_to_json(kind: &VfxKind, params: &[VfxParam], stretch: Option<usize>) -> Value {
    let mut n = Map::new();
    let param_name = |idx: Option<usize>| idx.and_then(|i| params.get(i)).map(|p| p.name.clone());
    match kind {
        VfxKind::Emitter {
            id,
            seed,
            brightness,
        } => {
            n.insert("kind".into(), Value::String("emitter".into()));
            n.insert("asset".into(), Value::String(id.clone()));
            if *seed != 0 {
                n.insert("seed".into(), Value::Number(Number::from(*seed)));
            }
            if *brightness != EffectValue::Constant(1.0) {
                n.insert("brightness".into(), effect_value_to_json(brightness));
            }
        }
        VfxKind::Mesh {
            shape,
            effect,
            size,
            scale,
            spin,
            color,
            look,
            facing,
        } => {
            n.insert("kind".into(), Value::String("mesh".into()));
            n.insert("shape".into(), shape_to_json(shape));
            n.insert("effect".into(), Value::String(effect.clone()));
            if *size != Vec3::ONE {
                n.insert("size".into(), json_vec3(size.to_array()));
            }
            if *scale != EffectValue::Constant(1.0) {
                n.insert("scale".into(), effect_value_to_json(scale));
            }
            if !is_zero_vec3(*spin) {
                n.insert("spin".into(), json_vec3(spin.to_array()));
            }
            if !is_one_rgba(*color) {
                n.insert("color".into(), json_vec4(*color));
            }
            if *look != FxLook::EMISSIVE {
                n.insert("look".into(), fx_look_to_json(*look));
            }
            match facing {
                VfxFacing::Fixed => {}
                VfxFacing::Camera => {
                    n.insert("faceCamera".into(), Value::Bool(true));
                }
                VfxFacing::Along(d) => {
                    n.insert("along".into(), json_vec3(d.to_array()));
                }
            }
            if let Some(s) = param_name(stretch) {
                n.insert("stretch".into(), Value::String(s));
            }
        }
        VfxKind::Trail {
            effect,
            width,
            lifetime,
            color,
            tail_color,
            look,
            orbit,
            rise,
            ground,
        } => {
            n.insert("kind".into(), Value::String("trail".into()));
            if *ground != 0.0 {
                n.insert("ground".into(), json_num(*ground));
            }
            if let Some(e) = effect {
                n.insert("effect".into(), Value::String(e.clone()));
            }
            if *width != [0.2, 0.0] {
                n.insert("width".into(), json_vec2(*width));
            }
            if (*lifetime - 0.4).abs() > 1e-6 {
                n.insert("lifetime".into(), json_num(*lifetime));
            }
            if !is_one_rgba(*color) {
                n.insert("color".into(), json_vec4(*color));
            }
            if let Some(tc) = tail_color {
                n.insert("tailColor".into(), json_vec4(*tc));
            }
            if *look != FxLook::EMISSIVE {
                n.insert("look".into(), fx_look_to_json(*look));
            }
            if *orbit != [0.0, 0.0] {
                n.insert("orbit".into(), json_vec2(*orbit));
            }
            if *rise != 0.0 {
                n.insert("rise".into(), json_num(*rise));
            }
        }
        VfxKind::Beam {
            effect,
            to,
            width,
            color,
            look,
            path,
            contact,
        } => {
            n.insert("kind".into(), Value::String("beam".into()));
            if let Some(c) = contact {
                n.insert("contact".into(), native(c));
            }
            if let Some(e) = effect {
                n.insert("effect".into(), Value::String(e.clone()));
            }
            if *to != Vec3::Y {
                n.insert("to".into(), json_vec3(to.to_array()));
            }
            if (*width - 0.2).abs() > 1e-6 {
                n.insert("width".into(), json_num(*width));
            }
            if !is_one_rgba(*color) {
                n.insert("color".into(), json_vec4(*color));
            }
            if *look != FxLook::EMISSIVE {
                n.insert("look".into(), fx_look_to_json(*look));
            }
            if *path != BeamPath::default() {
                n.insert("path".into(), native(path));
            }
            if let Some(s) = param_name(stretch) {
                n.insert("stretch".into(), Value::String(s));
            }
        }
        VfxKind::Light {
            color,
            intensity,
            distance,
            exposure_weight,
            cast_shadow,
        } => {
            n.insert("kind".into(), Value::String("light".into()));
            if *cast_shadow {
                n.insert("castShadow".into(), Value::Bool(true));
            }
            if !is_one_rgb(*color) {
                n.insert("color".into(), json_vec3(*color));
            }
            if *intensity != EffectValue::Constant(1.0) {
                n.insert("intensity".into(), effect_value_to_json(intensity));
            }
            if (*distance - 5.0).abs() > 1e-6 {
                n.insert("distance".into(), json_num(*distance));
            }
            if *exposure_weight != 0.0 {
                n.insert("exposureWeight".into(), json_num(*exposure_weight));
            }
        }
        VfxKind::Decal {
            texture,
            normal,
            normal_scale,
            uv,
            size,
            fade,
            color,
            emissive,
            exposure_weight,
            roughness,
            metallic,
            wet,
            angle_fade,
            turn,
        } => {
            n.insert("kind".into(), Value::String("decal".into()));
            if let Some(t) = texture {
                n.insert("texture".into(), Value::String(t.clone()));
            }
            if let Some(nm) = normal {
                n.insert("normal".into(), Value::String(nm.clone()));
            }
            if (*normal_scale - 1.0).abs() > 1e-6 {
                n.insert("normalScale".into(), json_num(*normal_scale));
            }
            if *uv != [0.0, 0.0, 1.0, 1.0] {
                n.insert("uv".into(), json_vec4(*uv));
            }
            if *size != Vec3::ONE {
                n.insert("size".into(), json_vec3(size.to_array()));
            }
            if *fade != 0.0 {
                n.insert("fade".into(), json_num(*fade));
            }
            if !is_one_rgba(*color) {
                n.insert("color".into(), json_vec4(*color));
            }
            if *emissive != [0.0; 3] {
                n.insert("emissive".into(), json_vec3(*emissive));
            }
            if *exposure_weight != 0.0 {
                n.insert("exposureWeight".into(), json_num(*exposure_weight));
            }
            if *roughness >= 0.0 {
                n.insert("roughness".into(), json_num(*roughness));
            }
            if *metallic >= 0.0 {
                n.insert("metallic".into(), json_num(*metallic));
            }
            if *wet {
                n.insert("wet".into(), Value::Bool(true));
            }
            if (*angle_fade - 75.0).abs() > 1e-6 {
                n.insert("angleFade".into(), json_num(*angle_fade));
            }
            if *turn != [0.0, 0.0] {
                n.insert("turn".into(), json_vec2(*turn));
            }
        }
        VfxKind::Glow { size, color } => {
            n.insert("kind".into(), Value::String("glow".into()));
            if *size != EffectValue::Constant(1.0) {
                n.insert("size".into(), effect_value_to_json(size));
            }
            if !is_one_rgba(*color) {
                n.insert("color".into(), json_vec4(*color));
            }
            if let Some(s) = param_name(stretch) {
                n.insert("stretch".into(), Value::String(s));
            }
        }
        VfxKind::Solid {
            shape,
            surface,
            size,
            scale,
            spin,
            fade,
        } => {
            n.insert("kind".into(), Value::String("solid".into()));
            n.insert("shape".into(), shape_to_json(shape));
            n.insert("surface".into(), native(surface));
            if *size != Vec3::ONE {
                n.insert("size".into(), json_vec3(size.to_array()));
            }
            if *scale != EffectValue::Constant(1.0) {
                n.insert("scale".into(), effect_value_to_json(scale));
            }
            if !is_zero_vec3(*spin) {
                n.insert("spin".into(), json_vec3(spin.to_array()));
            }
            if *fade != 0.0 {
                n.insert("fade".into(), json_num(*fade));
            }
        }
        VfxKind::Debris(d) => {
            n.insert("kind".into(), Value::String("debris".into()));
            n.insert("debris".into(), native(d));
        }
        VfxKind::Body(b) => {
            n.insert("kind".into(), Value::String("body".into()));
            n.insert("body".into(), native(b));
        }
        VfxKind::Field(f) => {
            n.insert("kind".into(), Value::String(kind.name().into()));
            n.insert("field".into(), native(f));
        }
        VfxKind::Contact { contact, to } => {
            n.insert("kind".into(), Value::String("contact".into()));
            n.insert("contact".into(), native(contact));
            if let Some(to) = to {
                n.insert("to".into(), json_vec3(to.to_array()));
            }
        }
        VfxKind::HitStop => {
            n.insert("kind".into(), Value::String("hit-stop".into()));
        }
        VfxKind::SlowMotion { pace } => {
            n.insert("kind".into(), Value::String("slow-motion".into()));
            n.insert("pace".into(), effect_value_to_json(pace));
        }
        VfxKind::Screen(s) => {
            n.insert("kind".into(), Value::String("screen".into()));
            for (name, v) in s.values() {
                if *v != EffectValue::Constant(0.0) {
                    n.insert(name.into(), effect_value_to_json(v));
                }
            }
            if !is_one_rgb(s.color) {
                n.insert("color".into(), json_vec3(s.color));
            }
            if s.reach != 0.0 {
                n.insert("reach".into(), json_num(s.reach));
            }
        }
        VfxKind::Shake { trauma } => {
            n.insert("kind".into(), Value::String("shake".into()));
            if (*trauma - 0.2).abs() > 1e-6 {
                n.insert("trauma".into(), json_num(*trauma));
            }
        }
        VfxKind::Sound { id, volume, pitch } => {
            n.insert("kind".into(), Value::String("sound".into()));
            n.insert("asset".into(), Value::String(id.clone()));
            if (*volume - 1.0).abs() > 1e-6 {
                n.insert("volume".into(), json_num(*volume));
            }
            if *pitch != [1.0, 1.0] {
                n.insert("pitch".into(), json_vec2(*pitch));
            }
        }
        VfxKind::Flipbook {
            id,
            size,
            fill,
            along,
            color,
            look,
        } => {
            n.insert("kind".into(), Value::String("flipbook".into()));
            n.insert("asset".into(), Value::String(id.clone()));
            if *fill {
                n.insert("fill".into(), Value::Bool(true));
            }
            if let Some(d) = along {
                n.insert("along".into(), json_vec3(d.to_array()));
            }
            if (*size - 1.0).abs() > 1e-6 {
                n.insert("size".into(), json_num(*size));
            }
            if !is_one_rgba(*color) {
                n.insert("color".into(), json_vec4(*color));
            }
            if *look == FxLook::EMISSIVE {
                n.insert("blend".into(), Value::String("additive".into()));
            }
        }
    }
    Value::Object(n)
}

/// Converts a [`Vfx`] timeline into compact JSON with all default fields omitted
/// and IEEE-754 float mantissa noise stripped.
pub fn to_compact_value(vfx: &Vfx) -> Value {
    let mut root = Map::new();
    root.insert("duration".into(), json_num(vfx.duration));
    if vfx.looping {
        root.insert("looping".into(), Value::Bool(true));
    }
    if let Some(sustain) = vfx.sustain {
        root.insert("sustain".into(), json_vec2(sustain));
    }
    if !vfx.events.is_empty() {
        root.insert(
            "events".into(),
            Value::Array(
                vfx.events
                    .iter()
                    .map(|e| {
                        let mut m = Map::new();
                        m.insert("name".into(), Value::String(e.name.clone()));
                        if e.time != 0.0 {
                            m.insert("time".into(), json_num(e.time));
                        }
                        Value::Object(m)
                    })
                    .collect(),
            ),
        );
    }
    if !vfx.params.is_empty() {
        root.insert(
            "params".into(),
            Value::Array(
                vfx.params
                    .iter()
                    .map(|p| {
                        let mut m = Map::new();
                        m.insert("name".into(), Value::String(p.name.clone()));
                        if p.default != 0.0 {
                            m.insert("default".into(), json_num(p.default));
                        }
                        Value::Object(m)
                    })
                    .collect(),
            ),
        );
    }
    let elements = vfx
        .elements
        .iter()
        .map(|el| {
            let mut m = Map::new();
            if el.at != 0.0 {
                m.insert("at".into(), json_num(el.at));
            }
            if el.life != 0.0 {
                m.insert("life".into(), json_num(el.life));
            }
            if !is_zero_vec3(el.offset) {
                m.insert("offset".into(), json_vec3(el.offset.to_array()));
            }
            if !is_zero_vec3(el.rotate) {
                m.insert("rotate".into(), json_vec3(el.rotate.to_array()));
            }
            if !is_zero_vec3(el.velocity) {
                m.insert("velocity".into(), json_vec3(el.velocity.to_array()));
            }
            if !is_zero_vec3(el.acceleration) {
                m.insert("acceleration".into(), json_vec3(el.acceleration.to_array()));
            }
            if let Some(p) = el.when.and_then(|i| vfx.params.get(i)) {
                m.insert("when".into(), Value::String(p.name.clone()));
            }
            if let Some(p) = el.amount.and_then(|i| vfx.params.get(i)) {
                m.insert("amount".into(), Value::String(p.name.clone()));
            }
            if let Some(src) = el.color_source {
                m.insert("colorSource".into(), color_source_to_json(src));
            }
            m.insert(
                "node".into(),
                kind_to_json(&el.kind, &vfx.params, el.stretch),
            );
            Value::Object(m)
        })
        .collect();
    root.insert("elements".into(), Value::Array(elements));
    Value::Object(root)
}

/// Serializes `vfx` as compact pretty-printed JSON.
pub fn to_compact_json(vfx: &Vfx) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&to_compact_value(vfx))
}

/// Serializes `vfx` as single-line compact JSON.
pub fn to_compact_json_minified(vfx: &Vfx) -> Result<String, serde_json::Error> {
    serde_json::to_string(&to_compact_value(vfx))
}

// ── Deserialization (hydrating omitted defaults) ─────────────────────────────

fn opt_f32(m: &Map<String, Value>, k: &str, default: f32) -> Result<f32, String> {
    match m.get(k) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_f64()
            .map(|n| n as f32)
            .ok_or_else(|| format!("expected number for `{k}`")),
    }
}

fn opt_vec2(m: &Map<String, Value>, k: &str, default: [f32; 2]) -> Result<[f32; 2], String> {
    let Some(v) = m.get(k) else {
        return Ok(default);
    };
    let arr = v
        .as_array()
        .filter(|a| a.len() == 2)
        .ok_or_else(|| format!("expected [x, y] for `{k}`"))?;
    Ok([
        arr[0].as_f64().ok_or("number")? as f32,
        arr[1].as_f64().ok_or("number")? as f32,
    ])
}

fn opt_vec3(m: &Map<String, Value>, k: &str, default: [f32; 3]) -> Result<[f32; 3], String> {
    let Some(v) = m.get(k) else {
        return Ok(default);
    };
    let arr = v
        .as_array()
        .filter(|a| a.len() == 3)
        .ok_or_else(|| format!("expected [x, y, z] for `{k}`"))?;
    Ok([
        arr[0].as_f64().ok_or("number")? as f32,
        arr[1].as_f64().ok_or("number")? as f32,
        arr[2].as_f64().ok_or("number")? as f32,
    ])
}

fn opt_vec4(m: &Map<String, Value>, k: &str, default: [f32; 4]) -> Result<[f32; 4], String> {
    let Some(v) = m.get(k) else {
        return Ok(default);
    };
    let arr = v
        .as_array()
        .filter(|a| a.len() == 4)
        .ok_or_else(|| format!("expected [r, g, b, a] for `{k}`"))?;
    Ok([
        arr[0].as_f64().ok_or("number")? as f32,
        arr[1].as_f64().ok_or("number")? as f32,
        arr[2].as_f64().ok_or("number")? as f32,
        arr[3].as_f64().ok_or("number")? as f32,
    ])
}

fn parse_effect_value(v: Option<&Value>, default: f32) -> Result<EffectValue, String> {
    let Some(v) = v else {
        return Ok(EffectValue::Constant(default));
    };
    if let Some(n) = v.as_f64() {
        return Ok(EffectValue::Constant(n as f32));
    }
    let obj = v.as_object().ok_or("expected effect value")?;
    match obj.get("kind").and_then(Value::as_str) {
        Some("random") => Ok(EffectValue::Random([
            opt_f32(obj, "min", 0.0)?,
            opt_f32(obj, "max", 1.0)?,
        ])),
        Some("curve") => {
            let keys = obj
                .get("keys")
                .and_then(Value::as_array)
                .ok_or("curve needs keys")?;
            let mut parsed = Vec::with_capacity(keys.len());
            for pair in keys {
                let a = pair
                    .as_array()
                    .filter(|a| a.len() == 2)
                    .ok_or("curve key must be [t, v]")?;
                parsed.push((
                    a[0].as_f64().ok_or("number")? as f32,
                    a[1].as_f64().ok_or("number")? as f32,
                ));
            }
            Ok(EffectValue::Curve(Curve::new(&parsed)))
        }
        other => Err(format!("unknown effect value kind: {other:?}")),
    }
}

fn parse_fx_look(v: Option<&Value>) -> Result<FxLook, String> {
    let Some(v) = v else {
        return Ok(FxLook::EMISSIVE);
    };
    let obj = v.as_object().ok_or("look must be an object")?;
    match obj.get("kind").and_then(Value::as_str) {
        Some("emissive") => Ok(FxLook::Emissive {
            opacity: opt_f32(obj, "opacity", 0.0)?,
            exposure_weight: opt_f32(obj, "exposureWeight", 0.0)?,
        }),
        Some("medium") => Ok(FxLook::Medium {
            phase: opt_f32(obj, "phase", 0.55)?,
            thick: opt_f32(obj, "thick", 0.0)?,
            torn: opt_f32(obj, "torn", 0.0)?,
        }),
        Some("surface") => Ok(FxLook::Surface {
            roughness: opt_f32(obj, "roughness", 1.0)?,
            translucency: opt_f32(obj, "translucency", 0.0)?,
        }),
        Some("distortion") => Ok(FxLook::Distortion {
            strength: opt_f32(obj, "strength", 0.05)?,
        }),
        Some("multiply") => Ok(FxLook::Multiply),
        Some("subtract") => Ok(FxLook::Subtract),
        other => Err(format!("unknown look kind: {other:?}")),
    }
}

fn parse_color_source(v: Option<&Value>) -> Result<Option<ColorSource>, String> {
    let Some(v) = v else {
        return Ok(None);
    };
    let obj = v.as_object().ok_or("colorSource must be an object")?;
    let src = match obj.get("kind").and_then(Value::as_str) {
        Some("literal") => ColorSource::Literal {
            rgba: opt_vec4(obj, "rgba", [1.0; 4])?,
        },
        Some("lookOutline") => ColorSource::LookOutline {
            alpha: opt_f32(obj, "alpha", 1.0)?,
        },
        Some("lookAccent") => ColorSource::LookAccent {
            index: obj.get("index").and_then(Value::as_u64).unwrap_or(0) as u8,
            alpha: opt_f32(obj, "alpha", 1.0)?,
        },
        Some("moodTinted") => ColorSource::MoodTinted {
            base: opt_vec4(obj, "base", [1.0; 4])?,
            mood_weight: opt_f32(obj, "moodWeight", 0.5)?,
        },
        other => return Err(format!("unknown colorSource kind: {other:?}")),
    };
    src.validate()?;
    Ok(Some(src))
}

fn parse_shape(node: &Map<String, Value>) -> Result<VfxShape, String> {
    let sh = node
        .get("shape")
        .and_then(Value::as_object)
        .ok_or("mesh needs shape")?;
    Ok(match sh.get("kind").and_then(Value::as_str) {
        Some("sphere") => VfxShape::Sphere,
        Some("quad") => VfxShape::Quad,
        Some("box") => VfxShape::Box,
        Some("cylinder") => VfxShape::Cylinder,
        Some("model") => VfxShape::Model(
            sh.get("asset")
                .and_then(Value::as_str)
                .ok_or("model shape needs asset")?
                .to_string(),
        ),
        Some("ring") => {
            let ring = match sh.get("ring").and_then(Value::as_object) {
                None => None,
                Some(rm) => {
                    let d = EffectRing::default();
                    let colors = match rm.get("colors").and_then(Value::as_array) {
                        Some(cs) if cs.len() == 3 => {
                            let mut out = d.colors;
                            for (slot, c) in out.iter_mut().zip(cs) {
                                let a = c.as_array().ok_or("ring color")?;
                                if a.len() == 4 {
                                    *slot = [
                                        a[0].as_f64().unwrap_or(1.0) as f32,
                                        a[1].as_f64().unwrap_or(1.0) as f32,
                                        a[2].as_f64().unwrap_or(1.0) as f32,
                                        a[3].as_f64().unwrap_or(1.0) as f32,
                                    ];
                                }
                            }
                            out
                        }
                        _ => d.colors,
                    };
                    Some(EffectRing {
                        inner: opt_f32(rm, "inner", d.inner)?,
                        band: opt_f32(rm, "band", d.band)?,
                        height: opt_vec2(rm, "height", d.height)?,
                        start: opt_f32(rm, "start", d.start)?,
                        length: opt_f32(rm, "length", d.length)?,
                        width: opt_vec3(rm, "width", d.width)?,
                        segments: rm
                            .get("segments")
                            .and_then(Value::as_u64)
                            .unwrap_or(u64::from(d.segments))
                            as u32,
                        colors,
                    })
                }
            };
            VfxShape::Ring(ring)
        }
        Some("generated") => VfxShape::Generated(from_native(sh, "from")?),
        other => return Err(format!("unknown shape kind: {other:?}")),
    })
}

/// Parses compact JSON produced by [`to_compact_json`] back into a validated [`Vfx`].
pub fn from_compact_json(text: &str) -> Result<Vfx, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let obj = root.as_object().ok_or("vfx root must be an object")?;
    let duration = opt_f32(obj, "duration", 0.0)?;
    let looping = obj.get("looping").and_then(Value::as_bool).unwrap_or(false);
    let sustain = if obj.contains_key("sustain") {
        Some(opt_vec2(obj, "sustain", [0.0, 0.0])?)
    } else {
        None
    };
    let mut events = Vec::new();
    if let Some(arr) = obj.get("events").and_then(Value::as_array) {
        for item in arr {
            let m = item.as_object().ok_or("event must be an object")?;
            events.push(VfxEventKey {
                name: m
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or("event needs name")?
                    .to_string(),
                time: opt_f32(m, "time", 0.0)?,
            });
        }
    }
    let mut params = Vec::new();
    if let Some(arr) = obj.get("params").and_then(Value::as_array) {
        for item in arr {
            let m = item.as_object().ok_or("param must be an object")?;
            params.push(VfxParam {
                name: m
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or("param needs name")?
                    .to_string(),
                default: opt_f32(m, "default", 0.0)?,
            });
        }
    }
    let find_param = |m: &Map<String, Value>, k: &str| -> Result<Option<usize>, String> {
        let Some(name) = m.get(k).and_then(Value::as_str) else {
            return Ok(None);
        };
        params
            .iter()
            .position(|p| p.name == name)
            .map(Some)
            .ok_or_else(|| format!("undeclared vfx param `{name}`"))
    };
    let arr = obj
        .get("elements")
        .and_then(Value::as_array)
        .ok_or("vfx needs elements array")?;
    let mut elements = Vec::with_capacity(arr.len());
    for item in arr {
        let m = item.as_object().ok_or("element must be an object")?;
        let node = m
            .get("node")
            .and_then(Value::as_object)
            .ok_or("element needs node object")?;
        let mut stretch = None;
        let kind = match node.get("kind").and_then(Value::as_str) {
            Some("emitter") => VfxKind::Emitter {
                id: node
                    .get("asset")
                    .and_then(Value::as_str)
                    .ok_or("emitter needs asset")?
                    .to_string(),
                seed: node.get("seed").and_then(Value::as_u64).unwrap_or(0) as u32,
                brightness: parse_effect_value(node.get("brightness"), 1.0)?,
            },
            Some("mesh") => {
                stretch = find_param(node, "stretch")?;
                let shape = parse_shape(node)?;
                VfxKind::Mesh {
                    shape,
                    effect: node
                        .get("effect")
                        .and_then(Value::as_str)
                        .ok_or("mesh needs effect")?
                        .to_string(),
                    size: Vec3::from(opt_vec3(node, "size", [1.0; 3])?),
                    scale: parse_effect_value(node.get("scale"), 1.0)?,
                    spin: Vec3::from(opt_vec3(node, "spin", [0.0; 3])?),
                    color: opt_vec4(node, "color", [1.0; 4])?,
                    look: parse_fx_look(node.get("look"))?,
                    facing: if node.contains_key("along") {
                        VfxFacing::Along(opt_vec3(node, "along", [1.0, 0.0, 0.0])?.into())
                    } else if node.get("faceCamera").and_then(Value::as_bool) == Some(true) {
                        VfxFacing::Camera
                    } else {
                        VfxFacing::Fixed
                    },
                }
            }
            Some("trail") => VfxKind::Trail {
                effect: node
                    .get("effect")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                width: opt_vec2(node, "width", [0.2, 0.0])?,
                lifetime: opt_f32(node, "lifetime", 0.4)?,
                color: opt_vec4(node, "color", [1.0; 4])?,
                tail_color: if node.contains_key("tailColor") {
                    Some(opt_vec4(node, "tailColor", [1.0; 4])?)
                } else {
                    None
                },
                look: parse_fx_look(node.get("look"))?,
                orbit: opt_vec2(node, "orbit", [0.0; 2])?,
                rise: opt_f32(node, "rise", 0.0)?,
                ground: opt_f32(node, "ground", 0.0)?,
            },
            Some("beam") => {
                stretch = find_param(node, "stretch")?;
                VfxKind::Beam {
                    effect: node
                        .get("effect")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    to: Vec3::from(opt_vec3(node, "to", [0.0, 1.0, 0.0])?),
                    width: opt_f32(node, "width", 0.2)?,
                    color: opt_vec4(node, "color", [1.0; 4])?,
                    look: parse_fx_look(node.get("look"))?,
                    path: if node.contains_key("path") {
                        from_native(node, "path")?
                    } else {
                        BeamPath::default()
                    },
                    contact: node
                        .contains_key("contact")
                        .then(|| from_native(node, "contact"))
                        .transpose()?,
                }
            }
            Some("light") => VfxKind::Light {
                color: opt_vec3(node, "color", [1.0; 3])?,
                intensity: parse_effect_value(node.get("intensity"), 1.0)?,
                distance: opt_f32(node, "distance", 5.0)?,
                exposure_weight: opt_f32(node, "exposureWeight", 0.0)?,
                cast_shadow: node.get("castShadow").and_then(Value::as_bool) == Some(true),
            },
            Some("decal") => VfxKind::Decal {
                texture: node
                    .get("texture")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                normal: node
                    .get("normal")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                normal_scale: opt_f32(node, "normalScale", 1.0)?,
                uv: opt_vec4(node, "uv", [0.0, 0.0, 1.0, 1.0])?,
                size: Vec3::from(opt_vec3(node, "size", [1.0; 3])?),
                fade: opt_f32(node, "fade", 0.0)?,
                color: opt_vec4(node, "color", [1.0; 4])?,
                emissive: opt_vec3(node, "emissive", [0.0; 3])?,
                exposure_weight: opt_f32(node, "exposureWeight", 0.0)?,
                roughness: opt_f32(node, "roughness", -1.0)?,
                metallic: opt_f32(node, "metallic", -1.0)?,
                wet: node.get("wet").and_then(Value::as_bool).unwrap_or(false),
                angle_fade: opt_f32(node, "angleFade", 75.0)?,
                turn: opt_vec2(node, "turn", [0.0; 2])?,
            },
            Some("glow") => {
                stretch = find_param(node, "stretch")?;
                VfxKind::Glow {
                    size: parse_effect_value(node.get("size"), 1.0)?,
                    color: opt_vec4(node, "color", [1.0; 4])?,
                }
            }
            Some("solid") => VfxKind::Solid {
                shape: parse_shape(node)?,
                surface: from_native(node, "surface")?,
                size: Vec3::from(opt_vec3(node, "size", [1.0; 3])?),
                scale: parse_effect_value(node.get("scale"), 1.0)?,
                spin: Vec3::from(opt_vec3(node, "spin", [0.0; 3])?),
                fade: opt_f32(node, "fade", 0.0)?,
            },
            Some("debris") => VfxKind::Debris(from_native(node, "debris")?),
            Some("body") => VfxKind::Body(from_native(node, "body")?),
            Some("wind" | "force" | "fog" | "water") => VfxKind::Field(from_native(node, "field")?),
            Some("contact") => VfxKind::Contact {
                contact: from_native(node, "contact")?,
                to: node
                    .contains_key("to")
                    .then(|| opt_vec3(node, "to", [0.0; 3]).map(Vec3::from))
                    .transpose()?,
            },
            Some("hit-stop") => VfxKind::HitStop,
            Some("slow-motion") => VfxKind::SlowMotion {
                pace: parse_effect_value(node.get("pace"), 0.2)?,
            },
            Some("screen") => {
                let v = |name| parse_effect_value(node.get(name), 0.0);
                VfxKind::Screen(VfxScreen {
                    flash: v("flash")?,
                    color: opt_vec3(node, "color", [1.0; 3])?,
                    blur: v("blur")?,
                    aberration: v("aberration")?,
                    lens: v("lens")?,
                    brightness: v("brightness")?,
                    contrast: v("contrast")?,
                    saturation: v("saturation")?,
                    invert: v("invert")?,
                    vignette: v("vignette")?,
                    reach: opt_f32(node, "reach", 0.0)?,
                })
            }
            Some("shake") => VfxKind::Shake {
                trauma: opt_f32(node, "trauma", 0.2)?,
            },
            Some("sound") => VfxKind::Sound {
                id: node
                    .get("asset")
                    .and_then(Value::as_str)
                    .ok_or("sound needs asset")?
                    .to_string(),
                volume: opt_f32(node, "volume", 1.0)?,
                pitch: opt_vec2(node, "pitch", [1.0; 2])?,
            },
            Some("flipbook") => VfxKind::Flipbook {
                id: node
                    .get("asset")
                    .and_then(Value::as_str)
                    .ok_or("flipbook needs asset")?
                    .to_string(),
                size: opt_f32(node, "size", 1.0)?,
                fill: node.get("fill").and_then(Value::as_bool).unwrap_or(false),
                along: match node.contains_key("along") {
                    true => Some(Vec3::from(opt_vec3(node, "along", [1.0, 0.0, 0.0])?)),
                    false => None,
                },
                color: opt_vec4(node, "color", [1.0; 4])?,
                look: match node.get("blend").and_then(Value::as_str) {
                    Some("additive") => FxLook::EMISSIVE,
                    _ => FxLook::SOLID,
                },
            },
            other => return Err(format!("unknown vfx node kind: {other:?}")),
        };
        elements.push(VfxElement {
            muted: false,
            at: opt_f32(m, "at", 0.0)?,
            life: opt_f32(m, "life", 0.0)?,
            offset: Vec3::from(opt_vec3(m, "offset", [0.0; 3])?),
            rotate: Vec3::from(opt_vec3(m, "rotate", [0.0; 3])?),
            velocity: Vec3::from(opt_vec3(m, "velocity", [0.0; 3])?),
            acceleration: Vec3::from(opt_vec3(m, "acceleration", [0.0; 3])?),
            when: find_param(m, "when")?,
            amount: find_param(m, "amount")?,
            stretch,
            color_source: parse_color_source(m.get("colorSource"))?,
            kind,
        });
    }
    let vfx = Vfx {
        duration,
        looping,
        sustain,
        events,
        elements,
        params,
    };
    vfx.validate()?;
    Ok(vfx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_explosion() -> Vfx {
        let em = |id: &str, y: f32| VfxElement {
            muted: false,
            at: 0.0,
            life: 0.0,
            offset: Vec3::new(0.0, y, 0.0),
            rotate: Vec3::ZERO,
            velocity: Vec3::ZERO,
            acceleration: Vec3::ZERO,
            when: None,
            amount: None,
            stretch: None,
            color_source: None,
            kind: VfxKind::Emitter {
                id: id.into(),
                seed: 0,
                brightness: EffectValue::Constant(0.5),
            },
        };
        Vfx {
            duration: 14.0,
            looping: false,
            sustain: None,
            events: vec![VfxEventKey {
                time: 0.0,
                name: "impact".into(),
            }],
            params: vec![VfxParam {
                name: "mark".into(),
                default: 1.0,
            }],
            elements: vec![
                em("base/vfx/cinematic-realism/emitters/fireball", 1.45),
                em("base/vfx/cinematic-realism/emitters/smoke-column", 1.6),
                em("base/vfx/cinematic-realism/emitters/ground-dust", 0.1),
                em("base/vfx/cinematic-realism/emitters/embers", 0.2),
                em("base/vfx/cinematic-realism/emitters/debris", 0.3),
                VfxElement {
                    muted: false,
                    at: 0.0,
                    life: 0.45,
                    offset: Vec3::new(0.0, 0.6, 0.0),
                    rotate: Vec3::ZERO,
                    velocity: Vec3::ZERO,
                    acceleration: Vec3::ZERO,
                    when: None,
                    amount: None,
                    stretch: None,
                    color_source: Some(ColorSource::LookAccent {
                        index: 0,
                        alpha: 1.0,
                    }),
                    kind: VfxKind::Light {
                        color: [1.0, 0.45, 0.12],
                        intensity: EffectValue::Curve(Curve::new(&[(0.0, 12.0), (1.0, 0.0)])),
                        distance: 8.0,
                        exposure_weight: 0.5,
                        cast_shadow: true,
                    },
                },
                VfxElement {
                    muted: false,
                    at: 0.0,
                    life: 0.0,
                    offset: Vec3::ZERO,
                    rotate: Vec3::ZERO,
                    velocity: Vec3::ZERO,
                    acceleration: Vec3::ZERO,
                    when: None,
                    amount: None,
                    stretch: None,
                    color_source: None,
                    kind: VfxKind::Shake { trauma: 0.45 },
                },
            ],
        }
    }

    #[test]
    fn compact_serializer_strips_mantissa_noise_and_shrinks_by_65_percent() {
        assert_eq!(compact_f32(1.45_f32), 1.45);
        assert_eq!(compact_f32(0.1_f32), 0.1);
        assert_eq!(compact_f32(-0.0_f32), 0.0);

        let vfx = sample_explosion();
        let verbose = serde_json::to_string_pretty(&vfx).unwrap();
        let compact = to_compact_json(&vfx).unwrap();
        let minified = to_compact_json_minified(&vfx).unwrap();

        assert!(!compact.contains("1.4500000476837158"));
        assert!(compact.contains("1.45"));
        assert!(
            minified.len() * 100 <= verbose.len() * 35,
            "expected >= 65% reduction: compact={} verbose={}",
            minified.len(),
            verbose.len()
        );

        let round_trip = from_compact_json(&compact).unwrap();
        assert_eq!(round_trip, vfx);
    }
}
