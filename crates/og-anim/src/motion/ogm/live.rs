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
    idle: usize,
    ends: Vec<usize>,
    valid: Vec<bool>,
    z: Vec<f64>,
    local: Vec<DQuat>,
    angles: Vec<f32>,
    step: Vec<DVec2>,
    yaw: Vec<f32>,
    features: Vec<f32>,
    bounds: Vec<Bounds>,
    scale: Vec<f32>,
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
        let names = get("names")?.strings;
        let clips = numbers("clip", &[n])?;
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
        let speed = |i: usize| {
            angles[i * joints..(i + 1) * joints]
                .iter()
                .zip(&angles[(i + 1) * joints..])
                .map(|(&x, &y)| (f64::from(x) - f64::from(y)).abs())
                .sum::<f64>()
        };
        let idle = (0..n)
            .filter(|&i| {
                valid[i]
                    && names
                        .get(clips[i] as usize)
                        .is_some_and(|s| s.contains("idle"))
            })
            .min_by(|&a, &b| speed(a).total_cmp(&speed(b)))
            .ok_or("no valid idle frame")?;
        let local: Vec<_> = numbers("root_local", &[n, 4])?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[w, x, y, z]| DQuat::from_xyzw(x, y, z, w))
            .collect();
        if local.iter().any(|q| (q.length_squared() - 1.).abs() > 1e-4) {
            return Err("invalid root rotation".into());
        }
        Ok(Self {
            limits,
            frames: n,
            joints,
            idle,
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
        })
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
    pub velocity: DVec2,
    pub facing: f64,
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
        Self {
            i: db.idle,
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

    fn search(&self, input: Input) -> usize {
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
        let mut score = if db.valid[self.i] && self.i + 2 < db.ends[self.i] {
            0.6 * search_cost(db.row(self.i), &q, norm)
        } else {
            f64::INFINITY
        };
        let mut limit = bound(score);
        for (block, bounds) in db.bounds.iter().enumerate() {
            if bounds.distance(&query) >= limit {
                continue;
            }
            let start = block * BLOCK;
            for i in start..(start + BLOCK).min(db.frames) {
                if !db.valid[i] || self.i.abs_diff(i) <= 20 {
                    continue;
                }
                let row = db.row(i);
                if distance(row, limit) >= limit {
                    continue;
                }
                let cost = search_cost(row, &q, norm);
                if cost < score {
                    best = i;
                    score = cost;
                    limit = bound(score);
                }
            }
        }
        best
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

    fn advance(&mut self, mut input: Input, search: bool) {
        input.velocity = input.velocity.clamp_length_max(self.db.limits.top);
        if search && (self.ticks.is_multiple_of(6) || self.i + 2 >= self.db.ends[self.i]) {
            let b = self.search(input);
            if b != self.i {
                self.jump(b)
            }
        }
        let (db, i, o) = (&self.db, self.i, &mut self.offsets);
        // Training keeps the yaw offset and the recorded step in float32.
        self.yaw = f64::from(
            ((self.yaw as f32 + db.yaw[i] + o.yaw * DT as f32 + std::f32::consts::PI)
                .rem_euclid(std::f32::consts::TAU))
                - std::f32::consts::PI,
        );
        self.xy += DVec2::from_angle(self.yaw).rotate(db.step[i] + o.xy * DT);
        self.path.advance(input, &db.limits);
        let k = 1. - (-LN_2 * DT / 0.1).exp();
        let cap = f64::from((0.5 * db.step[i].as_vec2().length() * 60. + 0.05) * DT as f32);
        self.xy += ((self.path.xy - self.xy) * k).clamp_length_max(cap);
        let cap = f64::from((0.5 * db.yaw[i].abs() * 60. + 0.2) * DT as f32);
        self.yaw = wrap(self.yaw + (wrap(self.path.yaw - self.yaw) * k).clamp(-cap, cap));
        let gap = self.path.xy - self.xy;
        if gap.length() > 0.5 {
            self.path.xy = self.xy + gap.normalize() * 0.5;
        }
        self.path.yaw = self.yaw + wrap(self.path.yaw - self.yaw).clamp(-0.6, 0.6);
        self.i = (i + 1).min(db.ends[i] - 1);
        for (x, v) in &mut o.joints {
            spring(x, v, 0.1)
        }
        spring(&mut o.z, &mut o.vz, 0.1);
        spring(&mut o.rot, &mut o.spin, 0.1);
        spring(&mut o.xy, &mut o.vel, 0.1);
        let y = 2. * LN_2 / 0.1;
        let e = (-y * DT).exp() as f32;
        let j = o.turn + o.yaw * y as f32;
        o.yaw = e * (o.yaw + j * DT as f32);
        o.turn = e * (o.turn - j * y as f32 * DT as f32);
        self.ticks += 1;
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

/// The committed poses include the current one. Only the remaining 22
/// ticks are predicted anew on every input; forecasts cannot commit jumps.
#[derive(Clone)]
pub struct Live {
    generator: Generator,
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
        let mut generator = Generator::new(db);
        let mut committed = VecDeque::from([generator.pose()]);
        for _ in 0..LEAD {
            generator.step(input);
            committed.push_back(generator.pose());
        }
        let mut live = Self {
            generator,
            committed,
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
        live.reset(data, tracker, None);
        live
    }

    pub fn current(&self) -> &[f64] {
        &self.committed[0]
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
        let previous = self.committed.pop_front().unwrap();
        self.generator.step(input);
        self.committed.push_back(self.generator.pose());
        let r = &mut self.window;
        for (i, q) in self.committed.iter().enumerate() {
            Self::write(r, i + 1, q);
        }
        let mut forecast = self.generator.clone();
        for k in LEAD + 1..=HORIZON {
            forecast.advance(input, false);
            if k == 16 || k == HORIZON {
                Self::write(r, k + 1, &forecast.pose());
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
        result.frame = self.generator.ticks - LEAD;
        if result.end == Some(End::Fell) {
            self.reset(data, tracker, Some(&previous));
        }
        result
    }
}
