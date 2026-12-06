//! Tween targets, inline fixed-capacity value vectors (`TweenVec`), and leaf
//! interpolation math (including shortest-arc quaternion multiplication/nlerp).

use crate::invalid;
use og_core::ease::Ease;
use og_core::reflect::FieldType;
use og_core::{Result, Schema};

/// How a field's lanes are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    F32,
    F64,
    I32,
    U32,
    /// Four f32 interpolated as a rotation (normalised lerp, shortest arc).
    Quat,
}

impl Lane {
    pub(crate) fn width(self) -> usize {
        match self {
            Lane::F64 => 8,
            _ => 4,
        }
    }
}

/// Inline fixed-capacity vector of up to 4 `f64` lanes (zero heap allocation;
/// preserves full `f64`, `i32`, and `u32` precision without `f32` truncation).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TweenVec {
    pub lanes: [f64; 4],
    pub len: u8,
}

impl TweenVec {
    pub const EMPTY: TweenVec = TweenVec {
        lanes: [0.0; 4],
        len: 0,
    };

    pub fn splat(value: f64, len: u8) -> Self {
        let clamped = len.min(4);
        let mut lanes = [0.0; 4];
        for slot in lanes.iter_mut().take(clamped as usize) {
            *slot = value;
        }
        TweenVec {
            lanes,
            len: clamped,
        }
    }

    pub fn from_f64_slice(values: &[f64]) -> Self {
        let mut lanes = [0.0; 4];
        for (slot, &v) in lanes.iter_mut().zip(values.iter()) {
            *slot = v;
        }
        // Preserve overflow (>4) in `len` so `Leaf::check()` rejects invalid inputs cleanly.
        TweenVec {
            lanes,
            len: values.len().min(u8::MAX as usize) as u8,
        }
    }

    pub fn from_f32_slice(values: &[f32]) -> Self {
        let mut lanes = [0.0; 4];
        for (slot, &v) in lanes.iter_mut().zip(values.iter()) {
            *slot = f64::from(v);
        }
        TweenVec {
            lanes,
            len: values.len().min(u8::MAX as usize) as u8,
        }
    }

    pub fn as_slice(&self) -> &[f64] {
        &self.lanes[..(self.len as usize).min(4)]
    }

    pub fn len(&self) -> usize {
        self.len as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl From<f32> for TweenVec {
    fn from(v: f32) -> Self {
        TweenVec::splat(f64::from(v), 1)
    }
}

impl From<f64> for TweenVec {
    fn from(v: f64) -> Self {
        TweenVec::splat(v, 1)
    }
}

impl<const N: usize> From<[f32; N]> for TweenVec {
    fn from(v: [f32; N]) -> Self {
        TweenVec::from_f32_slice(&v)
    }
}

impl<const N: usize> From<[f64; N]> for TweenVec {
    fn from(v: [f64; N]) -> Self {
        TweenVec::from_f64_slice(&v)
    }
}

impl From<&[f32]> for TweenVec {
    fn from(v: &[f32]) -> Self {
        TweenVec::from_f32_slice(v)
    }
}

impl From<&[f64]> for TweenVec {
    fn from(v: &[f64]) -> Self {
        TweenVec::from_f64_slice(v)
    }
}

impl From<Vec<f32>> for TweenVec {
    fn from(v: Vec<f32>) -> Self {
        TweenVec::from_f32_slice(&v)
    }
}

impl From<Vec<f64>> for TweenVec {
    fn from(v: Vec<f64>) -> Self {
        TweenVec::from_f64_slice(&v)
    }
}

/// What a tween writes: `lanes` consecutive values of one component's
/// packed bytes, from byte `offset`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub entity: u64,
    /// The component's schema id index.
    pub component: u32,
    pub offset: u32,
    pub lane: Lane,
    pub lanes: u32,
}

impl Target {
    /// The target of `path` (`position`, `position.y`, `color.r`, `opacity`)
    /// in a component with `schema`. Vector lanes are `x y z w` (or `r g b
    /// a`); a quaternion tweens whole. Refused for a field that is not
    /// numeric (bool, enum, handle, matrix, string) or does not exist.
    pub fn resolve(schema: &Schema, component: u32, entity: u64, path: &str) -> Result<Target> {
        let (field, lane) = match path.split_once('.') {
            Some((f, l)) => (f, Some(l)),
            None => (path, None),
        };
        let index = schema
            .fields
            .iter()
            .position(|f| f.name == field)
            .ok_or_else(|| {
                let names: Vec<_> = schema.fields.iter().map(|f| f.name.as_str()).collect();
                invalid(format!(
                    "{} has no field '{field}' (its fields: {})",
                    schema.name,
                    names.join(", ")
                ))
            })?;
        let offset: usize = schema.fields[..index].iter().map(|f| f.ty.size()).sum();
        let ty = schema.fields[index].ty;
        let (kind, count) = match ty {
            FieldType::F32 => (Lane::F32, 1),
            FieldType::F64 => (Lane::F64, 1),
            FieldType::I32 => (Lane::I32, 1),
            FieldType::U32 => (Lane::U32, 1),
            FieldType::Vec2 => (Lane::F32, 2),
            FieldType::Vec3 => (Lane::F32, 3),
            FieldType::Vec4 => (Lane::F32, 4),
            FieldType::Quat => (Lane::Quat, 4),
            _ => {
                return Err(invalid(format!(
                    "{}.{field} is a {ty:?} field; tweens animate numbers (f32, f64, i32, u32, vectors, colours, quaternions)",
                    schema.name
                )));
            }
        };
        let mut t = Target {
            entity,
            component,
            offset: offset as u32,
            lane: kind,
            lanes: count,
        };
        if let Some(l) = lane {
            let i = match l {
                "x" | "r" => 0,
                "y" | "g" => 1,
                "z" | "b" => 2,
                "w" | "a" => 3,
                _ => u32::MAX,
            };
            if count == 1 || kind == Lane::Quat || i >= count {
                return Err(invalid(format!(
                    "{}.{field} has no lane '{l}': a vector or colour field has x y z w (r g b a) up to its size",
                    schema.name
                )));
            }
            t.offset += 4 * i;
            t.lanes = 1;
        }
        Ok(t)
    }

    /// Read the target lanes from a packed component, for call-time capture.
    pub fn read(&self, bytes: &[u8]) -> Option<TweenVec> {
        let count = self.lanes as usize;
        if count > 4 {
            return None;
        }
        let w = self.lane.width();
        let mut out = TweenVec {
            lanes: [0.0; 4],
            len: count as u8,
        };
        for (i, slot) in out.lanes.iter_mut().enumerate().take(count) {
            let at = self.offset as usize + i * w;
            let b = bytes.get(at..at + w)?;
            *slot = match self.lane {
                Lane::F32 | Lane::Quat => f64::from(f32::from_le_bytes(b.try_into().ok()?)),
                Lane::F64 => f64::from_le_bytes(b.try_into().ok()?),
                Lane::I32 => f64::from(i32::from_le_bytes(b.try_into().ok()?)),
                Lane::U32 => f64::from(u32::from_le_bytes(b.try_into().ok()?)),
            };
        }
        Some(out)
    }

    pub(crate) fn write(&self, bytes: &mut [u8], values: &TweenVec) {
        let w = self.lane.width();
        for (i, &v) in values
            .as_slice()
            .iter()
            .enumerate()
            .take(self.lanes as usize)
        {
            let at = self.offset as usize + i * w;
            let Some(slot) = bytes.get_mut(at..at + w) else {
                return;
            };
            match self.lane {
                Lane::F32 | Lane::Quat => slot.copy_from_slice(&(v as f32).to_le_bytes()),
                Lane::F64 => slot.copy_from_slice(&v.to_le_bytes()),
                Lane::I32 => slot.copy_from_slice(&(v.round() as i32).to_le_bytes()),
                Lane::U32 => slot.copy_from_slice(&(v.round().max(0.0) as u32).to_le_bytes()),
            }
        }
    }
}

/// One tween of one target.
#[derive(Clone, Debug, PartialEq)]
pub struct Leaf {
    pub target: Target,
    /// The end value per lane (one value fills every lane).
    pub to: TweenVec,
    /// The start value, written from the tick the tween is started and held
    /// through its delay; `None` takes the field's value when the tween
    /// starts (after its delay).
    pub from: Option<TweenVec>,
    /// `to` is an offset from the start value (multiplied for `Lane::Quat`).
    pub relative: bool,
    pub duration: f32,
    pub delay: f32,
    pub ease: Ease,
    /// Extra cycles: 0 plays once, n repeats n more times, -1 forever.
    pub loops: i32,
    /// Odd cycles play backwards.
    pub yoyo: bool,
    /// Seconds held between cycles (GSAP's `repeatDelay`).
    pub repeat_delay: f32,
    // Running state (in the state block).
    pub(crate) elapsed: f64,
    pub(crate) started: bool,
    pub(crate) start: TweenVec,
    pub(crate) end: TweenVec,
}

impl Leaf {
    /// Moves the leaf's absolute lanes on a place in the world by the
    /// shift (og.WorldOrigin, R12): `to` unless relative, `from`, and the
    /// running start and end, each lane along its field's axis
    /// ([`og_ecs::Shift::lane`]).
    pub(crate) fn shift(&mut self, s: &og_ecs::Shift) {
        let t = self.target;
        let width = t.lane.width() as u32;
        for i in 0..t.lanes {
            let d = s.lane(t.entity, t.component, t.offset + i * width);
            if d == 0.0 {
                continue;
            }
            let i = i as usize;
            let by = |v: &mut TweenVec, lanes: usize| {
                if v.len == 1 && lanes > 1 {
                    *v = TweenVec::splat(v.lanes[0], lanes as u8);
                }
                if i < v.as_slice().len() {
                    v.lanes[i] += d;
                }
            };
            let lanes = t.lanes as usize;
            if !self.relative {
                by(&mut self.to, lanes);
            }
            if let Some(f) = &mut self.from {
                by(f, lanes);
            }
            if self.started {
                by(&mut self.start, lanes);
                by(&mut self.end, lanes);
            }
        }
    }

    /// A 0.3 s power1.out tween of `target` to `to`.
    pub fn new(target: Target, to: impl Into<TweenVec>) -> Leaf {
        Leaf {
            target,
            to: to.into(),
            from: None,
            relative: false,
            duration: 0.3,
            delay: 0.0,
            ease: Ease::QuadOut,
            loops: 0,
            yoyo: false,
            repeat_delay: 0.0,
            elapsed: 0.0,
            started: false,
            start: TweenVec::EMPTY,
            end: TweenVec::EMPTY,
        }
    }
    pub fn duration(mut self, s: f32) -> Leaf {
        self.duration = s;
        self
    }
    pub fn delay(mut self, s: f32) -> Leaf {
        self.delay = s;
        self
    }
    pub fn ease(mut self, e: Ease) -> Leaf {
        self.ease = e;
        self
    }
    pub fn from(mut self, v: impl Into<TweenVec>) -> Leaf {
        self.from = Some(v.into());
        self
    }
    pub fn relative(mut self, r: bool) -> Leaf {
        self.relative = r;
        self
    }
    pub fn loops(mut self, n: i32, yoyo: bool) -> Leaf {
        self.loops = n;
        self.yoyo = yoyo;
        self
    }

    /// Seconds held between cycles.
    pub fn repeat_delay(mut self, s: f32) -> Leaf {
        self.repeat_delay = s;
        self
    }

    /// Seconds from start to end, delay included; infinite for `loops -1`.
    pub fn length(&self) -> f32 {
        if self.loops < 0 {
            return f32::INFINITY;
        }
        self.delay
            + self.duration * (self.loops as f32 + 1.0)
            + self.repeat_delay * self.loops as f32
    }

    /// Whether `elapsed` reached the end (within a microsecond, so a tween
    /// of n ticks ends on its n-th tick whatever the rounding of dt).
    pub(crate) fn at_end(&self) -> bool {
        self.elapsed + 1e-6 >= f64::from(self.length())
    }

    /// Whether it has played to its end.
    pub fn ended(&self) -> bool {
        self.started && self.at_end()
    }

    /// Refuses an invalid ease, values of the wrong length or non-finite
    /// times.
    pub fn check(&self) -> Result<()> {
        if !self.ease.is_valid() {
            return Err(invalid("ease needs finite bezier controls with x in 0..=1, or positive steps (jump-none needs at least 2)".into()));
        }
        let n = self.target.lanes as usize;
        let ok = |v: &TweenVec| {
            (v.len() == 1 || v.len() == n)
                && v.len() <= 4
                && v.as_slice().iter().all(|x| x.is_finite())
        };
        if !ok(&self.to) || self.from.as_ref().is_some_and(|f| !ok(f)) {
            return Err(invalid(format!(
                "a tween of {n} lane(s) takes 1 or {n} finite values for `to` and `from`"
            )));
        }
        if !(self.duration.is_finite() && self.duration >= 0.0)
            || !(self.delay.is_finite() && self.delay >= 0.0)
            || !(self.repeat_delay.is_finite() && self.repeat_delay >= 0.0)
        {
            return Err(invalid(
                "duration, delay and repeatDelay are finite seconds, 0 or more".into(),
            ));
        }
        if self.loops < -1 {
            return Err(invalid("loops is -1 (forever), 0 (once) or more".into()));
        }
        Ok(())
    }

    pub(crate) fn widen(&self, v: &TweenVec) -> TweenVec {
        if v.len == 1 {
            TweenVec::splat(v.lanes[0], self.target.lanes as u8)
        } else {
            *v
        }
    }

    /// The value at `elapsed` (once the start and end are known).
    pub(crate) fn value(&self) -> TweenVec {
        let t = (self.elapsed - f64::from(self.delay)).max(0.0);
        let d = f64::from(self.duration);
        let cycles = if self.loops < 0 {
            f64::INFINITY
        } else {
            f64::from(self.loops) + 1.0
        };
        let (k, p) = if d <= 0.0 || self.at_end() {
            (
                if cycles.is_finite() {
                    cycles - 1.0
                } else {
                    0.0
                },
                1.0,
            )
        } else if self.repeat_delay > 0.0 {
            // Each cycle is its duration, then the hold at its end.
            let cycle = d + f64::from(self.repeat_delay);
            let k = (t / cycle).floor();
            (k, ((t - k * cycle) / d).min(1.0))
        } else {
            let k = (t / d).floor();
            (k, (t - k * d) / d)
        };
        let backwards = self.yoyo && (k as i64) % 2 == 1;
        let phase = if backwards { 1.0 - p } else { p };
        let f = if matches!(self.ease, Ease::Linear) {
            phase
        } else {
            f64::from(self.ease.apply(phase as f32))
        };
        let (a, b) = (&self.start, &self.end);
        if self.target.lane == Lane::Quat && a.len == 4 && b.len == 4 {
            return nlerp(a, b, f);
        }
        let n = a.len.min(b.len).min(4) as usize;
        let mut lanes = [0.0; 4];
        for i in 0..n {
            lanes[i] = a.lanes[i] + (b.lanes[i] - a.lanes[i]) * f;
        }
        TweenVec {
            lanes,
            len: n as u8,
        }
    }
}

pub(crate) fn quat_normalize(q: [f64; 4]) -> [f64; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len > 0.0 {
        [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

/// Hamilton product `a * b` for `[x, y, z, w]` unit quaternions.
pub(crate) fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    quat_normalize([
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ])
}

fn nlerp(a: &TweenVec, b: &TweenVec, f: f64) -> TweenVec {
    let dot = a.lanes[0] * b.lanes[0]
        + a.lanes[1] * b.lanes[1]
        + a.lanes[2] * b.lanes[2]
        + a.lanes[3] * b.lanes[3];
    let sign = if dot < 0.0 { -1.0 } else { 1.0 };
    let mut v = [0.0; 4];
    for i in 0..4 {
        v[i] = a.lanes[i] + (sign * b.lanes[i] - a.lanes[i]) * f;
    }
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2] + v[3] * v[3]).sqrt();
    if len > 0.0 {
        for x in &mut v {
            *x /= len;
        }
        TweenVec { lanes: v, len: 4 }
    } else {
        *a
    }
}
