//! og-motion-train's `live_reference.py`. A database is shared, but each
//! body has its own playback cursor, steering spring and inertial offsets.
//! Like the tracker this runs only in presentation, in MuJoCo axes.
#![allow(clippy::disallowed_methods)]

use super::{
    Onnx, Reference, Tracker,
    reference::{entries, npy},
    track::{End, Tick},
};
use glam::{DQuat, DVec2, DVec3, Vec4};
use og_mujoco::{Data, Model};
use std::{
    collections::VecDeque,
    f64::consts::{LN_2, PI, TAU},
    sync::Arc,
};

const DT: f64 = 1. / 60.;
mod gait;
pub use gait::Gait;

pub enum Source {
    Clips(Arc<Reference>),
    Live(Arc<Database>),
}

impl Source {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        // Existing clips may carry extra training arrays, including features.
        if entries(bytes)?
            .iter()
            .any(|(n, _)| n == "joint_pos.npy" || n == "joint_pos")
        {
            Ok(Self::Clips(Arc::new(Reference::parse(bytes)?)))
        } else {
            Ok(Self::Live(Arc::new(Database::parse(bytes)?)))
        }
    }
}

#[derive(serde::Deserialize)]
struct Limits {
    accel: f64,
    spin: f64,
    arc: Option<f64>,
    top: f64,
    crouch_top: Option<f64>,
    retry_ticks: Option<std::num::NonZeroUsize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    Stand,
    Crouch,
    Jump,
    Down,
}

struct Fallen {
    parts: usize,
    points: Vec<f32>,
    up: Vec<f32>,
}

// Adjacent capture frames tend to share a trajectory. Keep capture order
// so equal costs still select the first frame.
const BLOCK: usize = 32;
struct Bounds {
    low: [Vec4; 3],
    high: [Vec4; 3],
}

impl Bounds {
    fn new(rows: &[f32], width: usize) -> Self {
        let mut low = [Vec4::INFINITY; 3];
        let mut high = [Vec4::NEG_INFINITY; 3];
        for row in rows.chunks_exact(width) {
            for j in 0..3 {
                let v = Vec4::from_slice(&row[4 * j..]);
                low[j] = low[j].min(v);
                high[j] = high[j].max(v);
            }
        }
        Self { low, high }
    }

    // Distance to the box cannot exceed any row's trajectory distance.
    // Accumulate in the same lane order as the per-row rejection test.
    fn distance(&self, query: &[Vec4; 3]) -> f32 {
        let mut sum = Vec4::ZERO;
        for (j, &v) in query.iter().enumerate() {
            let d = v.clamp(self.low[j], self.high[j]) - v;
            sum += d * d;
        }
        sum.element_sum()
    }
}

pub struct Database {
    limits: Limits,
    pub frames: usize,
    pub joints: usize,
    start: usize,
    idle: Option<usize>,
    ends: Vec<usize>,
    valid: Vec<bool>,
    z: Vec<f64>,
    local: Vec<DQuat>,
    angles: Vec<f32>,
    step: Vec<DVec2>,
    yaw: Vec<f32>,
    features: Vec<f32>,
    bounds: Vec<Bounds>,
    labels: Vec<gait::Label>,
    entry_gaits: Vec<u8>,
    scale: Vec<f32>,
    modes: [usize; 5],
    until: Vec<usize>,
    fallen: Option<Fallen>,
}

impl Database {
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let files = entries(bytes)?;
        let get = |key: &str| {
            let (_, raw) = files
                .iter()
                .find(|(n, _)| n.strip_suffix(".npy") == Some(key))
                .ok_or_else(|| format!("missing {key}"))?;
            npy(key, raw)
        };
        let numbers = |key: &str, shape: &[usize]| {
            let a = get(key)?;
            if a.shape != shape
                || a.numbers.is_empty()
                || a.numbers.iter().any(|&x| !(x as f32).is_finite())
            {
                return Err(format!("expected finite {key} {shape:?}"));
            }
            Ok(a.numbers)
        };
        let text = |key: &str| {
            get(key)?
                .strings
                .pop()
                .ok_or_else(|| format!("missing {key} string"))
        };
        let limits: Limits = serde_json::from_str(&text("limits")?).map_err(|e| e.to_string())?;
        if limits.accel <= 0.
            || limits.spin <= 0.
            || limits.top <= 0.
            || limits.crouch_top.is_some_and(|v| v <= 0.)
            || limits.arc.is_some_and(|x| x < 0.)
        {
            return Err("invalid input limits".into());
        }
        let slices: serde_json::Value =
            serde_json::from_str(&text("feature_slices")?).map_err(|e| e.to_string())?;
        if numbers("fps", &[1])? != [60.]
            || numbers("future", &[3])? != [20., 40., 60.]
            || slices["trajectory_pos"] != serde_json::json!([0, 6])
            || slices["trajectory_dir"] != serde_json::json!([6, 12])
        {
            return Err("expected 60 Hz trajectory at 20, 40 and 60 ticks".into());
        }
        let z = get("root_z")?.numbers;
        let n = z.len();
        if n == 0 || z.iter().any(|x| !x.is_finite()) {
            return Err("invalid root_z".into());
        }
        let matrix = |key: &str, min: usize| {
            let a = get(key)?;
            match a.shape[..] {
                [rows, width]
                    if rows == n
                        && width >= min
                        && !a.numbers.is_empty()
                        && a.numbers.iter().all(|&x| (x as f32).is_finite()) =>
                {
                    Ok((
                        width,
                        a.numbers.into_iter().map(|x| x as f32).collect::<Vec<_>>(),
                    ))
                }
                _ => Err(format!("invalid {key} matrix")),
            }
        };
        let (joints, angles) = matrix("joints", 1)?;
        let (width, features) = matrix("features", 12)?;
        let scale = numbers("feature_scale", &[width])?
            .into_iter()
            .map(|x| x as f32)
            .collect();
        let ends: Vec<_> = numbers("ends", &[n])?
            .into_iter()
            .map(|x| x as usize)
            .collect();
        let valid: Vec<_> = numbers("valid", &[n])?
            .into_iter()
            .map(|x| x != 0.)
            .collect();
        for (i, &end) in ends.iter().enumerate() {
            if end <= i
                || end > n
                || (valid[i] && i + 1 >= end)
                || (i > 0 && ends[i - 1] > i && end != ends[i - 1])
            {
                return Err(format!("invalid clip end {end} at {i}"));
            }
        }
        let mut modes = [0, n, n, n, n];
        let mut until = vec![0; n];
        if files.iter().any(|(name, _)| name == "modes.npy") {
            for (dst, x) in modes.iter_mut().zip(numbers("modes", &[5])?) {
                *dst = x as usize;
            }
            if modes[0] != 0 || modes[4] != n || !modes.is_sorted() || modes[1] == 0 {
                return Err("invalid live mode blocks".into());
            }
            for pair in modes.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if a < b && (ends[b - 1] != b || !valid[a..b].contains(&true)) {
                    return Err("mode splits a clip or lacks an entry".into());
                }
            }
            for (i, x) in numbers("until", &[n])?.into_iter().enumerate() {
                if x < 0. || x >= ends[i] as f64 {
                    return Err("invalid live release frame".into());
                }
                until[i] = x as usize;
            }
        }
        let fallen = if modes[3] < n {
            let count = n - modes[3];
            let p = get("down_points")?;
            let [rows, parts, 3] = p.shape[..] else {
                return Err("invalid down_points shape".into());
            };
            if rows != count
                || parts == 0
                || p.numbers.is_empty()
                || p.numbers.iter().any(|&v| !(v as f32).is_finite())
            {
                return Err("invalid down_points".into());
            }
            Some(Fallen {
                parts,
                points: p.numbers.into_iter().map(|x| x as f32).collect(),
                up: numbers("down_up", &[count, 3])?
                    .into_iter()
                    .map(|x| x as f32)
                    .collect(),
            })
        } else {
            None
        };
        let speed = |i: usize| {
            angles[i * joints..(i + 1) * joints]
                .iter()
                .zip(&angles[(i + 1) * joints..])
                .map(|(&x, &y)| (f64::from(x) - f64::from(y)).abs())
                .sum::<f64>()
        };
        let start = if files.iter().any(|(name, _)| name == "start.npy") {
            let a = get("start")?;
            if a.dtype != "<i4" || a.shape != [1] {
                return Err("expected int32 start [1]".into());
            }
            let i = a.numbers[0] as i32;
            if i < 0 || i as usize >= modes[1] || !valid[i as usize] {
                return Err(format!("invalid standing start frame {i}"));
            }
            i as usize
        } else {
            let names = get("names")?.strings;
            let clips = numbers("clip", &[n])?;
            (0..modes[1])
                .filter(|&i| {
                    valid[i]
                        && names
                            .get(clips[i] as usize)
                            .is_some_and(|s| s.contains("idle"))
                })
                .min_by(|&a, &b| speed(a).total_cmp(&speed(b)))
                .ok_or("no valid idle frame")?
        };
        let local: Vec<_> = numbers("root_local", &[n, 4])?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[w, x, y, z]| DQuat::from_xyzw(x, y, z, w))
            .collect();
        if local.iter().any(|q| (q.length_squared() - 1.).abs() > 1e-4) {
            return Err("invalid root rotation".into());
        }
        let mut db = Self {
            labels: Vec::new(),
            entry_gaits: Vec::new(),
            limits,
            frames: n,
            joints,
            start,
            idle: None,
            ends,
            valid,
            z,
            local,
            angles,
            bounds: features
                .chunks(BLOCK * width)
                .map(|rows| Bounds::new(rows, width))
                .collect(),
            features,
            scale,
            modes,
            until,
            fallen,
            step: numbers("step_xy", &[n, 2])?
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&v| DVec2::from(v))
                .collect(),
            yaw: numbers("step_yaw", &[n])?
                .into_iter()
                .map(|v| v as f32)
                .collect(),
        };
        if width >= 24
            && slices["foot_pos"] == serde_json::json!([12, 18])
            && slices["foot_vel"] == serde_json::json!([18, 24])
            && db.scale[12..24].iter().all(|&s| s > 0.)
            && db.z[start] > 0.
        {
            db.labels = gait::classify(&db);
            db.entry_gaits = gait::blocks(&db.labels);
            if let Ok(neutral) = numbers("default_joint_pos", &[joints]) {
                db.idle = gait::upright(&db, &neutral);
            }
        }
        Ok(db)
    }

    fn rate(&self, i: usize) -> (usize, usize) {
        let next = (i + 1).min(self.ends[i] - 1);
        (next.saturating_sub(1), next)
    }
    fn spin(&self, i: usize) -> DVec3 {
        let (a, b) = self.rate(i);
        log(self.local[b] * self.local[a].conjugate()) * 60.
    }
    fn row(&self, i: usize) -> &[f32] {
        let w = self.scale.len();
        &self.features[i * w..(i + 1) * w]
    }
}

fn wrap(a: f64) -> f64 {
    (a + PI).rem_euclid(TAU) - PI
}
fn log(q: DQuat) -> DVec3 {
    let q = if q.w < 0. { -q } else { q };
    let v = q.xyz();
    let n = v.length();
    v * if n > 1e-9 { 2. * n.atan2(q.w) / n } else { 2. }
}

/// Player command in the generator's ground plane, m/s and radians.
#[derive(Clone, Copy, Default)]
pub struct Input {
    pub gait: Gait,
    pub velocity: DVec2,
    pub facing: f64,
    pub crouch: bool,
    pub jump: bool,
}

impl Input {
    fn resting(self, yaw: f64) -> bool {
        self.gait != Gait::Unrestricted
            && !self.crouch
            && !self.jump
            && self.velocity == DVec2::ZERO
            && wrap(self.facing - yaw).abs() < 0.15
    }
}

#[derive(Clone, Copy, Default)]
struct Path {
    xy: DVec2,
    vel: DVec2,
    acc: DVec2,
    yaw: f64,
    spin: f64,
    want: Input,
}

impl Path {
    fn advance(&mut self, input: Input, l: &Limits) {
        let w = &mut self.want;
        let dv = l.accel * DT;
        if let Some(arc) = l.arc {
            let mut speed = input.velocity.length();
            let fast = w.velocity.length();
            let left = wrap(
                if speed > 1e-6 {
                    input.velocity.y.atan2(input.velocity.x)
                } else {
                    input.facing
                } - w.facing,
            );
            let turn = l.spin.min(l.accel / fast.max(1e-6)) * DT;
            w.facing = wrap(w.facing + left.clamp(-turn, turn));
            if speed > arc {
                speed = arc + (speed - arc) * left.cos().max(0.)
            }
            w.velocity = DVec2::from_angle(w.facing) * (fast + (speed - fast).clamp(-dv, dv));
        } else {
            w.velocity += (input.velocity - w.velocity).clamp_length_max(dv);
            w.facing =
                wrap(w.facing + wrap(input.facing - w.facing).clamp(-l.spin * DT, l.spin * DT));
        }
        // Integral of a critically damped spring on velocity.
        let y = 2. * LN_2 / 0.27;
        let j0 = self.vel - w.velocity;
        let j1 = self.acc + j0 * y;
        let e = (-y * DT).exp();
        self.xy +=
            e * (-j1 / (y * y) + (-j0 - j1 * DT) / y) + j1 / (y * y) + j0 / y + w.velocity * DT;
        self.vel = e * (j0 + j1 * DT) + w.velocity;
        self.acc = e * (self.acc - j1 * y * DT);
        let mut gap = wrap(self.yaw - w.facing);
        spring(&mut gap, &mut self.spin, 0.25);
        self.yaw = wrap(gap + w.facing);
    }
}

fn spring<
    T: Copy + std::ops::Mul<f64, Output = T> + std::ops::Add<Output = T> + std::ops::Sub<Output = T>,
>(
    x: &mut T,
    v: &mut T,
    half: f64,
) {
    let y = 2. * LN_2 / half;
    let j = *v + *x * y;
    let e = (-y * DT).exp();
    *x = (*x + j * DT) * e;
    *v = (*v - j * y * DT) * e;
}

#[derive(Clone, Default)]
struct Offsets {
    joints: Vec<(f64, f64)>,
    z: f64,
    vz: f64,
    rot: DVec3,
    spin: DVec3,
    xy: DVec2,
    vel: DVec2,
    yaw: f32,
    turn: f32,
}

#[derive(Clone)]
pub struct Generator {
    db: Arc<Database>,
    gait: Gait,
    turning: bool,
    searches: u64,
    fallbacks: u64,
    fallback: bool,
    mode: Mode,
    hold: usize,
    blend: f64,
    i: usize,
    ticks: usize,
    path: Path,
    xy: DVec2,
    yaw: f64,
    offsets: Offsets,
}

// The reference ranks rows with a float32 matrix-vector product and
// float64 norms. Direct squared differences can reverse near-tied poses.
fn search_cost(row: &[f32], q: &[f32], norm: f64) -> f64 {
    let mut lanes = [0f32; 8];
    let end = row.len() / 8 * 8;
    for i in 0..end {
        lanes[i % 8] = row[i].mul_add(q[i], lanes[i % 8]);
    }
    let [a, b, c, d, e, f, g, h] = lanes;
    let dot = ((a + e) + (b + f)) + ((c + g) + (d + h));
    let mut tail = 0f32;
    for i in end..row.len() {
        tail = row[i].mul_add(q[i], tail);
    }
    row.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>() - 2. * f64::from(dot + tail) + norm
}

impl Generator {
    pub fn new(db: Arc<Database>) -> Self {
        let start = db.start;
        Self::at(db, start)
    }
    pub fn at(db: Arc<Database>, start: usize) -> Self {
        assert!(start < db.modes[1] && db.valid[start]);
        Self {
            i: start,
            gait: Gait::Auto,
            turning: false,
            searches: 0,
            fallbacks: 0,
            fallback: false,
            mode: Mode::Stand,
            hold: 0,
            blend: 0.1,
            ticks: 0,
            path: Path::default(),
            xy: DVec2::ZERO,
            yaw: 0.,
            offsets: Offsets {
                joints: vec![(0., 0.); db.joints],
                ..Default::default()
            },
            db,
        }
    }
    pub fn frame(&self) -> usize {
        self.i
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    fn search(&self, input: Input, mode: Mode, gait: Gait) -> Option<usize> {
        let db = &self.db;
        let mut q = db.row(self.i).to_vec();
        let mut path = self.path;
        for k in 0..3 {
            for _ in 0..20 {
                path.advance(input, &db.limits)
            }
            let pos = DVec2::from_angle(-self.path.yaw).rotate(path.xy - self.path.xy);
            let dir = DVec2::from_angle(path.yaw - self.path.yaw);
            for (at, v) in [(2 * k, pos), (6 + 2 * k, dir)] {
                for j in at..at + 2 {
                    q[j] = (v[j - at] * f64::from(db.scale[j])) as f32;
                }
            }
        }
        // Prune by direct distance, allowing for dot product rounding near
        // the threshold. Only score rows that can still beat the incumbent.
        let norm = q.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>();
        let bound = |score: f64| {
            score as f32 + 4. * q.len() as f32 * f32::EPSILON * (norm as f32 + score.abs() as f32)
        };
        let query = std::array::from_fn(|j| Vec4::from_slice(&q[4 * j..]));
        let distance = |row: &[f32], limit: f32| {
            let mut sum = Vec4::ZERO;
            for (j, &v) in query.iter().enumerate() {
                let d = Vec4::from_slice(&row[4 * j..]) - v;
                sum += d * d;
            }
            let mut cost = sum.element_sum();
            if cost < limit {
                for (a, b) in row[12..].iter().zip(&q[12..]) {
                    cost += (a - b) * (a - b);
                }
            }
            cost
        };
        let mut best = self.i;
        let same = self.mode == mode;
        let mut score = if same
            && db.valid[self.i]
            && self.i + 2 < db.ends[self.i]
            && (gait == Gait::Auto || db.labels[self.i].through == gait)
        {
            0.6 * search_cost(db.row(self.i), &q, norm)
        } else {
            f64::INFINITY
        };
        let mut limit = bound(score);
        let start = db.modes[mode as usize];
        let end = db.modes[mode as usize + 1];
        // When changing gait we lose the continuation bound. Skip blocks
        // with no entry in the requested gait before reading their bounds.
        let required = 1 << gait as u8;
        for b in start / BLOCK..end.div_ceil(BLOCK) {
            if gait != Gait::Auto && db.entry_gaits[b] & required == 0 {
                continue;
            }
            if db.bounds[b].distance(&query) >= limit {
                continue;
            }
            for i in start.max(b * BLOCK)..end.min((b + 1) * BLOCK) {
                if db.valid[i]
                    && (!same || self.i.abs_diff(i) > 20)
                    && (gait == Gait::Auto || db.labels[i].enter == gait)
                {
                    if distance(db.row(i), limit) >= limit {
                        continue;
                    }
                    let cost = search_cost(db.row(i), &q, norm);
                    if cost < score {
                        best = i;
                        score = cost;
                        limit = bound(score);
                    }
                }
            }
        }
        score.is_finite().then_some(best)
    }

    fn jump(&mut self, b: usize) {
        let (db, i, o) = (&self.db, self.i, &mut self.offsets);
        let (a0, a1) = db.rate(i);
        let (b0, b1) = db.rate(b);
        for (j, (x, v)) in o.joints.iter_mut().enumerate() {
            let at = |k: usize| f64::from(db.angles[k * db.joints + j]);
            *x = at(i) + *x - at(b);
            *v = (at(a1) - at(a0)) * 60. + *v - (at(b1) - at(b0)) * 60.;
        }
        o.z = db.z[i] + o.z - db.z[b];
        o.vz = (db.z[a1] - db.z[a0]) * 60. + o.vz - (db.z[b1] - db.z[b0]) * 60.;
        o.rot = log(DQuat::from_scaled_axis(o.rot) * db.local[i] * db.local[b].conjugate());
        o.spin = db.spin(i) + o.spin - db.spin(b);
        let rate = |k: usize| (db.step[k].as_vec2() * 60.).as_dvec2();
        o.xy = rate(i) + o.xy - rate(b);
        o.yaw = ((db.yaw[i] + o.yaw / 60. - db.yaw[b] + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI)
            * 60.;
        self.i = b;
    }

    pub fn step(&mut self, input: Input) {
        self.advance(input, true)
    }

    pub fn forecast_step(&mut self, input: Input) {
        self.advance(input, false)
    }

    fn advance(&mut self, mut input: Input, search: bool) {
        let l = &self.db.limits;
        if let Some(top) = if self.mode == Mode::Crouch {
            l.crouch_top
        } else {
            Some(l.top)
        } {
            input.velocity = input.velocity.clamp_length_max(top);
        }
        // Let the path brake and finish turning before settling. Repeat only
        // the quiet part of a take, including in the tracker's prediction.
        if let Some(start) = self.db.idle
            && self.mode == Mode::Stand
            && self.i >= self.db.until[self.i]
            && input.resting(self.yaw)
            && self.path.vel.length_squared() < 0.08 * 0.08
        {
            if !(start..start + gait::IDLE_TICKS - 1).contains(&self.i) {
                self.jump(start);
                self.blend = 0.18;
            }
            self.gait = Gait::Auto;
            self.turning = false;
            self.fallback = false;
        } else if search && self.i >= self.db.until[self.i] {
            let m = self.db.modes;
            let want = if input.crouch && m[1] < m[2] {
                Mode::Crouch
            } else if input.jump && !input.crouch && self.mode == Mode::Stand && m[2] < m[3] {
                Mode::Jump
            } else {
                Mode::Stand
            };
            let speed2 = input.velocity.length_squared();
            let gait = if !self.db.labels.is_empty()
                && want == Mode::Stand
                && self.mode == Mode::Stand
                && speed2 > 0.
                && input.gait != Gait::Unrestricted
            {
                input
                    .gait
                    .select(self.gait, speed2 / (9.81 * self.db.z[self.db.start]))
            } else {
                Gait::Auto
            };
            // During a reversal the path must brake and pivot before it
            // can follow the new command. Keep its intent across the pivot.
            let turning = gait != Gait::Auto
                && (self.path.vel.dot(input.velocity) < 0.
                    || wrap(input.facing - self.path.yaw).abs() > PI / 4.);
            if want != self.mode
                || gait != self.gait
                || turning != self.turning
                || self.ticks.is_multiple_of(6)
                || self.i + 2 >= self.db.ends[self.i]
            {
                self.gait = gait;
                self.turning = turning;
                let gait = if turning { Gait::Auto } else { gait };
                self.searches += u64::from(gait != Gait::Auto);
                let candidate = self.search(input, want, gait);
                self.fallback = candidate.is_none() && gait != Gait::Auto;
                let b = if self.fallback {
                    self.fallbacks += 1;
                    self.search(input, want, Gait::Auto)
                } else {
                    candidate
                }
                .unwrap_or(self.i);
                if b != self.i {
                    self.jump(b);
                    self.blend = if want == self.mode { 0.1 } else { 0.15 };
                    self.mode = want;
                }
            }
        }
        let (db, i, o) = (&self.db, self.i, &mut self.offsets);
        let wait = self.hold > 0;
        let (step, turn) = if wait {
            (DVec2::ZERO, 0.)
        } else {
            (db.step[i], db.yaw[i])
        };
        // Training keeps the yaw offset and the recorded step in float32.
        self.yaw = if wait {
            wrap(self.yaw)
        } else {
            f64::from(
                ((self.yaw as f32 + turn + o.yaw * DT as f32 + std::f32::consts::PI)
                    .rem_euclid(std::f32::consts::TAU))
                    - std::f32::consts::PI,
            )
        };
        let dir = DVec2::from_angle(self.yaw);
        self.xy += dir.rotate(step + o.xy * DT);
        if i < db.until[i] {
            let velocity = dir.rotate((step.as_vec2() * 60.).as_dvec2() + o.xy);
            self.path = Path {
                xy: self.xy,
                vel: velocity,
                yaw: self.yaw,
                want: Input {
                    velocity,
                    facing: self.yaw,
                    ..Default::default()
                },
                ..Default::default()
            };
        } else {
            self.path.advance(input, &db.limits);
        }
        let k = 1. - (-LN_2 * DT / 0.1).exp();
        let cap = f64::from((0.5 * step.as_vec2().length() * 60. + 0.05) * DT as f32);
        self.xy += ((self.path.xy - self.xy) * k).clamp_length_max(cap);
        let cap = f64::from((0.5 * turn.abs() * 60. + 0.2) * DT as f32);
        self.yaw = wrap(self.yaw + (wrap(self.path.yaw - self.yaw) * k).clamp(-cap, cap));
        let gap = self.path.xy - self.xy;
        if gap.length() > 0.5 {
            self.path.xy = self.xy + gap.normalize() * 0.5;
        }
        self.path.yaw = self.yaw + wrap(self.path.yaw - self.yaw).clamp(-0.6, 0.6);
        if wait {
            self.hold -= 1;
        } else {
            self.i = (i + 1).min(db.ends[i] - 1);
        }
        for (x, v) in &mut o.joints {
            spring(x, v, self.blend)
        }
        spring(&mut o.z, &mut o.vz, self.blend);
        spring(&mut o.rot, &mut o.spin, self.blend);
        spring(&mut o.xy, &mut o.vel, self.blend);
        let y = 2. * LN_2 / self.blend;
        let e = (-y * DT).exp() as f32;
        let j = o.turn + o.yaw * y as f32;
        o.yaw = e * (o.yaw + j * DT as f32);
        o.turn = e * (o.turn - j * y as f32 * DT as f32);
        self.ticks += 1;
    }

    fn nearest_rise(&self, data: &Data) -> (usize, usize) {
        let db = &self.db;
        let down = db.fallen.as_ref().expect("recovery block");
        let root = data.model().joint_body(0);
        let inv = glam::DMat3::from_cols_array(&data.xmat()[root]);
        let up = inv.z_axis;
        let base = DVec3::from(data.xpos()[root]);
        let points: Vec<_> = data.xpos()[root + 1..]
            .iter()
            .flat_map(|&p| (inv * (DVec3::from(p) - base)).to_array())
            .collect();
        let q = data.qpos();
        let mut best = f64::INFINITY;
        let mut choice = (db.modes[3], 0);
        for (k, row) in down.points.chunks_exact(3 * down.parts).enumerate() {
            let i = db.modes[3] + k;
            if !db.valid[i] {
                continue;
            }
            let delta = up - glam::Vec3::from_slice(&down.up[k * 3..]).as_dvec3();
            let penalty = 0.01 * db.until[i].saturating_sub(i) as f64 * DT;
            let baseline = 0.25 * delta.length_squared() + (db.z[i] - q[2]).powi(2);
            if baseline + penalty >= best {
                continue;
            }
            let far = baseline
                + row
                    .iter()
                    .zip(&points)
                    .map(|(&a, &b)| (f64::from(a) - b).powi(2))
                    .sum::<f64>()
                    / down.parts as f64;
            if far + penalty < best {
                best = far + penalty;
                choice = (i, (60. * (2.5 * far.sqrt()).min(1.2)) as usize);
            }
        }
        choice
    }

    /// Anchor the selected rise to the physical pose and velocity.
    pub fn recover(&mut self, data: &Data) {
        (self.i, self.hold) = self.nearest_rise(data);
        let db = &self.db;
        let q = data.qpos();
        let v = data.qvel();
        let i = self.i;
        let body = DQuat::from_xyzw(q[4], q[5], q[6], q[3]);
        let r = body * db.local[i].conjugate();
        self.yaw = wrap(2. * r.z.atan2(r.w));
        self.xy = DVec2::from_slice(q);
        self.mode = Mode::Down;
        self.blend = 0.25;
        self.path = Path {
            xy: self.xy,
            yaw: self.yaw,
            want: Input {
                facing: self.yaw,
                ..Default::default()
            },
            ..Default::default()
        };
        let heading = DQuat::from_rotation_z(-self.yaw);
        self.offsets = Offsets {
            joints: (0..db.joints)
                .map(|j| (q[7 + j] - f64::from(db.angles[i * db.joints + j]), v[6 + j]))
                .collect(),
            z: q[2] - db.z[i],
            vz: v[2],
            rot: log(heading * r),
            spin: heading * body * DVec3::from_slice(&v[3..]),
            xy: DVec2::from_angle(-self.yaw).rotate(DVec2::from_slice(v)),
            ..Default::default()
        };
    }

    pub fn grounded_pose(&self, scratch: &mut Data) -> Vec<f64> {
        let mut pose = self.pose();
        if self.mode == Mode::Down {
            scratch.qpos_mut().copy_from_slice(&pose);
            pose[2] += (-0.01 - scratch.round_low()).max(0.);
        }
        pose
    }

    pub fn pose(&self) -> Vec<f64> {
        let (db, i, o) = (&self.db, self.i, &self.offsets);
        let q = (DQuat::from_rotation_z(self.yaw) * (DQuat::from_scaled_axis(o.rot) * db.local[i]))
            .normalize();
        let mut row = Vec::with_capacity(7 + db.joints);
        row.extend([self.xy.x, self.xy.y, db.z[i] + o.z, q.w, q.x, q.y, q.z]);
        row.extend(
            o.joints
                .iter()
                .enumerate()
                .map(|(j, (x, _))| f64::from(db.angles[i * db.joints + j]) + x),
        );
        row
    }
}

const LEAD: usize = 8;
const HORIZON: usize = 30;

impl Source {
    pub fn tracker(&self, model: &Model, policy: &Onnx) -> Result<Tracker, String> {
        match self {
            Self::Clips(r) => Tracker::new(model, policy, r),
            Self::Live(db) => {
                let anchor = model
                    .body(policy.meta("anchor_body_name")?)
                    .ok_or("missing live anchor")?;
                if model.njnt() == 0
                    || model.joint_body(0) != anchor
                    || db
                        .fallen
                        .as_ref()
                        .is_some_and(|d| d.parts != model.nbody() - anchor - 1)
                    || policy.numbers("ahead_ticks")? != [2., 4., 8., 16., 30.]
                {
                    return Err(
                        "live tracking needs a free anchor and ahead_ticks 2,4,8,16,30".into(),
                    );
                }
                Tracker::new(
                    model,
                    policy,
                    &Reference::<f64> {
                        fps: 60.,
                        joints: db.joints,
                        bodies: model.nbody() - anchor,
                        ..Default::default()
                    },
                )
            }
        }
    }
}

#[derive(Clone)]
struct Settling {
    ticks: usize,
    start: Vec<f64>,
    aim: Option<usize>,
}

impl Settling {
    /// Wait for impact, then drive the motors along the floor. The policy
    /// resumes only after a second rest, never during either wait.
    fn step(&mut self, data: &mut Data, generator: &Generator, substeps: usize) -> bool {
        const MOVE: usize = 30;
        let v = data.qvel();
        let still = DVec3::from_slice(v).length() < 0.3
            && v[6..].iter().map(|x| x.abs()).sum::<f64>() < 0.5 * (v.len() - 6) as f64;
        let delay = if self.aim.is_some() { MOVE } else { 0 };
        if self.ticks >= delay + 60 || (self.ticks >= delay + 6 && still) {
            if self.aim.is_some() {
                return true;
            }
            self.ticks = 0;
            self.start.copy_from_slice(&data.qpos()[7..]);
            self.aim = Some(generator.nearest_rise(data).0);
        } else if self.aim.is_some() && self.ticks == MOVE / 2 {
            self.aim = Some(generator.nearest_rise(data).0);
        }
        let ctrl = data.ctrl_mut();
        ctrl.copy_from_slice(&self.start);
        if let Some(i) = self.aim {
            let u = self.ticks.min(MOVE) as f64 / MOVE as f64;
            let angles = &generator.db.angles[i * generator.db.joints..];
            for (c, &goal) in ctrl.iter_mut().zip(angles) {
                *c += (f64::from(goal) - *c) * u * u * (3. - 2. * u);
            }
        }
        for _ in 0..substeps {
            data.step();
        }
        data.forward();
        self.ticks += 1;
        false
    }
}

/// The committed poses include the current one. Only the remaining 22
/// ticks are predicted anew on every input; forecasts cannot commit jumps.
#[derive(Clone)]
pub struct Live {
    generator: Generator,
    settling: Option<Settling>,
    failed: bool,
    target: Vec<f64>,
    retry: usize,
    elapsed: usize,
    committed: VecDeque<Vec<f64>>,
    kinematics: Data,
    window: Reference<f64>,
}

impl Live {
    pub fn start(db: Arc<Database>, data: &mut Data, tracker: &mut Tracker, input: Input) -> Self {
        let model = data.model().clone();
        let bodies = model.nbody() - model.joint_body(0);
        let joints = db.joints;
        let frames = HORIZON + 2;
        let start = db.idle.filter(|_| input.resting(0.)).unwrap_or(db.start);
        let mut live = Self {
            generator: Generator::at(db, start),
            settling: None,
            failed: false,
            target: Vec::with_capacity(7 + joints),
            committed: VecDeque::with_capacity(LEAD + 1),
            retry: 0,
            elapsed: 0,
            kinematics: Data::new(model),
            window: Reference {
                fps: 60.,
                frames,
                joints,
                bodies,
                starts: vec![0],
                names: vec!["live".into()],
                joint_pos: vec![0.; joints * frames],
                joint_vel: vec![0.; 2 * joints],
                body_pos_w: vec![0.; 3 * bodies * frames],
                body_quat_w: vec![0.; 4 * bodies * frames],
                body_lin_vel_w: vec![0.; 3],
                body_ang_vel_w: vec![0.; 3],
            },
        };
        live.fill(input);
        live.reset(data, tracker, None);
        live
    }

    fn fill(&mut self, input: Input) {
        self.committed.clear();
        self.committed
            .push_back(self.generator.grounded_pose(&mut self.kinematics));
        for _ in 0..LEAD {
            self.generator.step(input);
            self.committed
                .push_back(self.generator.grounded_pose(&mut self.kinematics));
        }
    }

    pub fn current(&self) -> &[f64] {
        &self.committed[0]
    }

    pub fn gait_report(&self) -> serde_json::Value {
        let g = &self.generator;
        let actual =
            g.db.labels
                .get(g.i)
                .map(|l| l.actual)
                .filter(|&v| v != Gait::Auto);
        let reason = if self.settling.is_some() || g.mode != Mode::Stand {
            "mode"
        } else if g.db.labels.is_empty() {
            "unsupported"
        } else if g.turning {
            "turning"
        } else if g.gait == Gait::Auto {
            "unfiltered"
        } else if g.fallback {
            "noCandidate"
        } else {
            "matched"
        };
        serde_json::json!({"desired":g.gait,"actual":actual,"searches":g.searches,"fallbacks":g.fallbacks,"reason":reason})
    }

    /// Cursor and motor phase at the last step, before scheduling recovery.
    pub fn status(&self) -> (usize, Mode, Option<usize>, bool) {
        let ticks = self
            .settling
            .as_ref()
            .filter(|s| s.ticks > 0)
            .map(|s| s.ticks);
        (
            self.generator.frame(),
            self.generator.mode(),
            ticks,
            self.failed,
        )
    }

    /// The target seen by the policy before the horizontal correction.
    pub fn target(&self) -> &[f64] {
        &self.target
    }

    fn wait(&mut self, data: &Data) {
        let gap = DVec2::from_slice(data.qpos()) - DVec2::from_slice(self.current());
        let n = gap.length();
        if n > 0.3 {
            let shift = gap * (1. - 0.3 / n);
            for q in &mut self.committed {
                q[0] += shift.x;
                q[1] += shift.y;
            }
            self.generator.xy += shift;
            self.generator.path.xy += shift;
        }
    }

    fn reset(&mut self, data: &mut Data, tracker: &mut Tracker, previous: Option<&[f64]>) {
        let r = &mut self.window;
        let now = &self.committed[0];
        let a = previous.unwrap_or(now);
        let b = &self.committed[1];
        let hz = if previous.is_some() { 30. } else { 60. };
        let quat = |q: &[f64]| DQuat::from_xyzw(q[4], q[5], q[6], q[3]);
        // At startup training uses a forward difference except for spin,
        // which spans the first two intervals. Resets use central differences.
        let end = &self.committed[if previous.is_some() { 1 } else { 2 }];
        r.body_ang_vel_w
            .copy_from_slice(&(log(quat(end) * quat(a).conjugate()) * 30.).to_array());
        for j in 0..3 {
            r.body_lin_vel_w[j] = (b[j] - a[j]) * hz;
        }
        for j in 0..r.joints {
            r.joint_vel[j] = (b[7 + j] - a[7 + j]) * hz;
        }
        Self::write(r, 0, now);
        tracker.start(data, r, 0);
    }

    fn write(r: &mut Reference<f64>, t: usize, q: &[f64]) {
        let at = t * r.bodies;
        r.body_pos_w[3 * at..3 * at + 3].copy_from_slice(&q[..3]);
        r.body_quat_w[4 * at..4 * at + 4].copy_from_slice(&q[3..7]);
        r.joint_pos[t * r.joints..(t + 1) * r.joints].copy_from_slice(&q[7..]);
    }

    pub fn tick(
        &mut self,
        data: &mut Data,
        tracker: &mut Tracker,
        policy: &Onnx,
        input: Input,
    ) -> Tick {
        self.elapsed += 1;
        if let Some(s) = &mut self.settling {
            self.generator.mode = Mode::Down;
            if !s.step(data, &self.generator, tracker.substeps) {
                self.failed = false;
                data.qpos().clone_into(&mut self.target);
                return Tick {
                    frame: self.elapsed,
                    root_error: 0.,
                    joint_error: 0.,
                    end: None,
                };
            }
            self.settling = None;
            tracker.last.fill(0.);
            self.generator.recover(data);
            self.fill(input);
        }
        let previous = self.committed.pop_front().unwrap();
        self.generator.step(input);
        self.committed
            .push_back(self.generator.grounded_pose(&mut self.kinematics));
        let r = &mut self.window;
        for (i, q) in self.committed.iter().enumerate() {
            Self::write(r, i + 1, q);
        }
        let mut forecast = self.generator.clone();
        for k in LEAD + 1..=HORIZON {
            forecast.forecast_step(input);
            if k == 16 || k == HORIZON {
                Self::write(r, k + 1, &forecast.grounded_pose(&mut self.kinematics));
            }
        }
        let now = &self.committed[0];
        for j in 0..r.joints {
            r.joint_vel[r.joints + j] = (now[7 + j] - previous[7 + j]) * 60.;
        }
        self.kinematics.qpos_mut().copy_from_slice(now);
        self.kinematics.forward();
        let anchor = self.kinematics.model().nbody() - r.bodies;
        r.body_pos_w[3 * r.bodies..6 * r.bodies]
            .copy_from_slice(self.kinematics.xpos()[anchor..].as_flattened());
        tracker.frame = 0;
        let mut result = tracker.tick(data, r, policy);
        self.target.clone_from(now);
        result.frame = self.elapsed;
        self.retry = self.retry.saturating_sub(1);
        self.failed = result.end == Some(End::Fell);
        if self.failed {
            if self.generator.db.fallen.is_none() {
                self.reset(data, tracker, Some(&previous));
            } else if self.retry == 0 {
                self.settling = Some(Settling {
                    ticks: 0,
                    start: data.qpos()[7..].to_vec(),
                    aim: None,
                });
                self.retry = self
                    .generator
                    .db
                    .limits
                    .retry_ticks
                    .map_or(12, |ticks| ticks.get());
            } else {
                result.end = None;
            }
        } else if self.generator.db.fallen.is_some()
            || (!self.generator.db.labels.is_empty() && input.gait != Gait::Unrestricted)
        {
            // A biped can lag a conditioned turn even without rise clips.
            // Keep the target within reach without moving the physics body.
            self.wait(data);
        }
        result
    }
}
