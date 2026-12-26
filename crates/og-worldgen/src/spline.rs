//! Splines laid on the ground: one curve, its height profile, and the three
//! mechanisms roads, rivers, walls and fences share.
//!
//! - [`Line`] samples an og-timeline [`Path`] into stations by arc length,
//!   closer together where it turns, each with its target height: the
//!   spline's own y, or the ground under it smoothed over a window and held
//!   to a greatest grade ([`Profile`]); `spans` bridge stretches whose
//!   ground is ignored (a bridge's deck runs straight between its ends).
//! - [`conform`] stamps a [`Section`] across the line into a heightfield:
//!   a bed (flat or a bowl), a level shoulder, then banks that cut down
//!   into ground above the line and fill up from ground below it at their
//!   own gradients, rounded at their top and toe, no wider than `reach`.
//!   It writes a weight (1 on the bed, fading across the shoulder) for
//!   materials and placement.
//! - [`along`] lays instances along the line at a spacing: posts, lamps,
//!   rocks at lateral offsets, facing along, across or anywhere; with
//!   `stretch` it lays a panel between each two posts, stretched and
//!   pitched along their chord (a fence's rails).
//! - [`ribbon`] sweeps a cross-section along the line into a mesh
//!   (positions, normals, uvs, indices), draped on the ground or at the
//!   line's heights.
//!
//! Positions are metres in the world frame of the [`Lattice`] the ground
//! stands on. A station, a stamp and an instance are each a function of the
//! line and the world position alone, so tiles with halos agree at their
//! edges. Only `+ − × ÷`, `sqrt`, `floor` and integer hashes, as
//! og-timeline's paths: the same bits on every host.

use crate::ground::Ground;
use og_core::glam::{Quat, Vec3};
use og_core::hash::{GOLDEN64, mix64, splitmix64_next, unit24_of64};
use og_render_data::instances::{Instance, InstanceSet};
use og_timeline::Path;

/// Where a line's heights come from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Height {
    /// The spline's own y.
    #[default]
    Spline,
    /// The ground under it (the spline's y where there is none).
    Ground,
}

/// A line's height profile.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Profile {
    pub height: Height,
    /// Metres the heights are averaged over (three box passes, about a
    /// Gaussian of this width); 0 keeps them.
    pub smooth: f32,
    /// The greatest rise per metre along the line (0.08 is an 8 % road);
    /// 0 sets none.
    pub grade: f32,
    /// Metres added to every height.
    pub lift: f32,
    /// Metres a span's deck rises at its middle over the straight line
    /// between its ends (a parabola: 0 is a straight deck).
    pub camber: f32,
}

/// A point of a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    /// x and z on the curve, y the profile's height there.
    pub at: [f64; 3],
    /// The unit direction of travel across the ground (x, z).
    pub forward: [f64; 2],
    /// Metres along the curve from its start.
    pub distance: f64,
}

impl Station {
    /// The unit direction to the right of travel (x, z), seen from above
    /// with y up: forward × up.
    pub fn right(&self) -> [f64; 2] {
        [-self.forward[1], self.forward[0]]
    }
}

/// A spline as stations with heights.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub stations: Vec<Station>,
}

/// The turn between two stations past which one is put between them
/// (cos 3°).
const TURN: f64 = 0.998_63;

fn horizontal(v: Vec3, fallback: [f64; 2]) -> [f64; 2] {
    let (x, z) = (f64::from(v.x), f64::from(v.z));
    let len = (x * x + z * z).sqrt();
    if len > 1e-9 {
        [x / len, z / len]
    } else {
        fallback
    }
}

pub(crate) fn inside(spans: &[[f64; 2]], d: f64) -> Option<[f64; 2]> {
    spans
        .iter()
        .copied()
        .find(|[a, b]| d >= a.min(*b) && d <= a.max(*b))
        .map(|[a, b]| [a.min(b), a.max(b)])
}

/// Three passes of a box `radius` samples either side, ends held.
pub(crate) fn smooth(values: &mut [f64], radius: usize) {
    if radius == 0 || values.len() < 3 {
        return;
    }
    let n = values.len();
    let mut sum = vec![0.0f64; n + 1];
    for _ in 0..3 {
        for i in 0..n {
            sum[i + 1] = sum[i] + values[i];
        }
        for (i, v) in values.iter_mut().enumerate() {
            let r = radius.min(i).min(n - 1 - i);
            *v = (sum[i + r + 1] - sum[i - r]) / (2 * r + 1) as f64;
        }
    }
}

impl Line {
    /// How it turns `distance` along it, in 1 over the radius in metres,
    /// above 0 to the right, on the whole over 12 m.
    pub fn turn(&self, distance: f64) -> f64 {
        let (a, b) = (self.at(distance - 6.0), self.at(distance + 6.0));
        let r = self.at(distance).right();
        let across = [0, 1].map(|i| (b.forward[i] - a.forward[i]) * r[i]);
        (across[0] + across[1]) / (b.distance - a.distance).max(1e-6)
    }

    /// The path's stations at most `step` metres apart (closer where it
    /// turns), with heights from `profile` over `ground`; within `spans`
    /// (distance ranges) a ground profile runs straight between the span's
    /// ends.
    pub fn new(
        path: &Path,
        profile: &Profile,
        ground: Option<Ground>,
        step: f64,
        spans: &[[f64; 2]],
    ) -> Result<Line, String> {
        if !(step.is_finite() && step > 0.0) {
            return Err(format!("a spline's step must be above 0, got {step}"));
        }
        for (key, v) in [
            ("smooth", profile.smooth),
            ("grade", profile.grade),
            ("lift", profile.lift),
            ("camber", profile.camber),
        ] {
            if !v.is_finite() || (key != "lift" && v < 0.0) {
                return Err(format!("a spline profile's {key} must be finite, got {v}"));
            }
        }
        let length = f64::from(path.length());
        let count = ((length / step).ceil() as usize).clamp(1, 1 << 22);
        let at = |d: f64| path.sample_distance(d as f32);
        let mut distances: Vec<f64> = (0..=count)
            .map(|k| length * k as f64 / count as f64)
            .collect();
        // A span's ends are stations: what is laid on it and off it meet
        // there, not at the station nearest it.
        for e in spans.iter().flatten().copied() {
            if e > 1e-6 && e < length - 1e-6 {
                let k = distances.partition_point(|&d| d < e);
                if (distances[k] - e).abs() < 1e-6 {
                    distances[k] = e;
                } else if (e - distances[k - 1]).abs() < 1e-6 && k > 1 {
                    distances[k - 1] = e;
                } else {
                    distances.insert(k, e);
                }
            }
        }
        // Closer where it turns: halve a gap whose ends turn past TURN,
        // down to a sixteenth of the step.
        let mut i = 0;
        let forward_at = |d: f64| horizontal(at(d).tangent, [1.0, 0.0]);
        while i + 1 < distances.len() {
            let (a, b) = (distances[i], distances[i + 1]);
            let (fa, fb) = (forward_at(a), forward_at(b));
            if fa[0] * fb[0] + fa[1] * fb[1] < TURN && b - a > step / 16.0 {
                distances.insert(i + 1, (a + b) * 0.5);
            } else {
                i += 1;
            }
        }
        let mut last = [1.0, 0.0];
        let mut stations: Vec<Station> = distances
            .iter()
            .map(|&d| {
                let s = at(d);
                last = horizontal(s.tangent, last);
                Station {
                    at: [
                        f64::from(s.position.x),
                        f64::from(s.position.y),
                        f64::from(s.position.z),
                    ],
                    forward: last,
                    distance: d,
                }
            })
            .collect();
        if profile.height == Height::Ground
            && let Some(g) = ground
        {
            // On an even resampling, so the window and the grade are in
            // metres whatever the stations' spacing.
            let n = ((length / step).ceil() as usize).max(1);
            let ds = length / n as f64;
            let even = |k: usize| (ds * k as f64).min(length);
            let mut ys: Vec<f64> = (0..=n)
                .map(|k| {
                    let s = at(even(k));
                    let (x, z) = (f64::from(s.position.x), f64::from(s.position.z));
                    g.at(x, z)
                        .map_or(f64::from(s.position.y), |a| f64::from(a.height))
                })
                .collect();
            // A span's deck runs straight between its ends: before the
            // window, so the valley under it never pulls its approaches
            // down, and again after it and the grade, so the window never
            // bends the deck (a bridge is rigid, its approaches graded),
            // then cambered.
            let deck = |ys: &mut [f64], camber: f64| {
                for k in 0..=n {
                    if let Some([a, b]) = inside(spans, even(k)) {
                        let (ka, kb) = (
                            ((a / ds).floor() as usize).min(n),
                            ((b / ds).ceil() as usize).min(n),
                        );
                        if kb > ka {
                            let t = ((k - ka.min(k)) as f64 / (kb - ka) as f64).clamp(0.0, 1.0);
                            ys[k] = ys[ka] + (ys[kb] - ys[ka]) * t + camber * 4.0 * t * (1.0 - t);
                        }
                    }
                }
            };
            deck(&mut ys, 0.0);
            if ds > 0.0 {
                smooth(&mut ys, (f64::from(profile.smooth) * 0.5 / ds) as usize);
            }
            if profile.grade > 0.0 {
                let rise = f64::from(profile.grade) * ds;
                for _ in 0..2 {
                    for k in 1..=n {
                        ys[k] = ys[k].clamp(ys[k - 1] - rise, ys[k - 1] + rise);
                    }
                    for k in (0..n).rev() {
                        ys[k] = ys[k].clamp(ys[k + 1] - rise, ys[k + 1] + rise);
                    }
                }
            }
            deck(&mut ys, f64::from(profile.camber));
            for s in &mut stations {
                let g = s.distance / ds.max(1e-12);
                let k = (g.floor() as usize).min(n.saturating_sub(1));
                let t = (g - k as f64).clamp(0.0, 1.0);
                s.at[1] = ys[k] + (ys[(k + 1).min(n)] - ys[k]) * t;
            }
        } else if profile.smooth > 0.0 || profile.grade > 0.0 {
            // The spline's own heights, smoothed and graded the same way.
            let mut ys: Vec<f64> = stations.iter().map(|s| s.at[1]).collect();
            let ds = length / (stations.len() - 1).max(1) as f64;
            if ds > 0.0 {
                smooth(&mut ys, (f64::from(profile.smooth) * 0.5 / ds) as usize);
            }
            if profile.grade > 0.0 {
                for _ in 0..2 {
                    for k in 1..ys.len() {
                        let rise = f64::from(profile.grade)
                            * (stations[k].distance - stations[k - 1].distance);
                        ys[k] = ys[k].clamp(ys[k - 1] - rise, ys[k - 1] + rise);
                    }
                    for k in (0..ys.len() - 1).rev() {
                        let rise = f64::from(profile.grade)
                            * (stations[k + 1].distance - stations[k].distance);
                        ys[k] = ys[k].clamp(ys[k + 1] - rise, ys[k + 1] + rise);
                    }
                }
            }
            for (s, y) in stations.iter_mut().zip(ys) {
                s.at[1] = y;
            }
        }
        for s in &mut stations {
            s.at[1] += f64::from(profile.lift);
        }
        Ok(Line { stations })
    }

    /// A line through stations already made (a router's centre line).
    pub fn from_stations(stations: Vec<Station>) -> Line {
        Line { stations }
    }

    /// Its length in metres.
    pub fn length(&self) -> f64 {
        self.stations.last().map_or(0.0, |s| s.distance)
    }

    /// The station at `distance` along it, between its stations.
    pub fn at(&self, distance: f64) -> Station {
        let s = &self.stations;
        let d = distance.clamp(0.0, self.length());
        let (mut lo, mut hi) = (0usize, s.len() - 1);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if s[mid].distance <= d {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let (a, b) = (&s[lo], &s[hi]);
        let span = b.distance - a.distance;
        let t = if span > 0.0 {
            ((d - a.distance) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let lerp = |x: f64, y: f64| x + (y - x) * t;
        let f = [
            lerp(a.forward[0], b.forward[0]),
            lerp(a.forward[1], b.forward[1]),
        ];
        let len = (f[0] * f[0] + f[1] * f[1]).sqrt();
        Station {
            at: [
                lerp(a.at[0], b.at[0]),
                lerp(a.at[1], b.at[1]),
                lerp(a.at[2], b.at[2]),
            ],
            forward: if len > 1e-9 {
                [f[0] / len, f[1] / len]
            } else {
                a.forward
            },
            distance: d,
        }
    }
}

// ── along ────────────────────────────────────────────────────────────────

/// Which way an instance laid along a line faces (its +Z).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Facing {
    /// Along the direction of travel.
    #[default]
    Along,
    /// Away from the line: right for an offset at or past 0, left below.
    Outward,
    /// Toward the line.
    Inward,
    /// Any turn about y.
    Random,
}

/// Instances laid along a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Along {
    pub kind: u16,
    pub tags: u32,
    pub seed: u32,
    /// Metres between two instances along the line.
    pub spacing: f32,
    /// The distances along the line laid between (`to` 0: its end).
    pub from: f32,
    pub to: f32,
    /// Lateral offsets in metres, right positive: each station lays one
    /// instance at each (none: one on the line).
    pub offsets: Vec<f32>,
    /// Metres each instance moves along and across the line at random, at
    /// most half of this either way.
    pub jitter: f32,
    pub lateral: f32,
    /// The chance each is kept (1: all).
    pub chance: f32,
    pub facing: Facing,
    /// How far they lean with the ground: 0 upright, 1 along its normal.
    pub lean: f32,
    pub scale: [f32; 2],
    /// A panel's length along its own +Z: each is laid between two
    /// stations, stretched and pitched along their chord (0: none).
    pub stretch: f32,
    /// Stand on the ground (else at the line's heights).
    pub on_ground: bool,
    /// Distance ranges laid nothing in.
    pub skip: Vec<[f64; 2]>,
}

/// An instance laid along a line, before it is packed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    pub at: [f64; 3],
    pub rotation: Quat,
    pub scale: Vec3,
    pub kind: u16,
    pub tags: u32,
}

/// The rotation whose +Z is `forward` and whose +Y is as near `up` as is
/// perpendicular to it (Shepperd's method: `sqrt` only).
fn basis(forward: Vec3, up: Vec3) -> Quat {
    let z = forward.normalize_or(Vec3::Z);
    let x = up.cross(z).normalize_or(Vec3::X);
    let y = z.cross(x);
    let (m00, m11, m22) = (x.x, y.y, z.z);
    let trace = m00 + m11 + m22;
    let q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        Quat::from_xyzw((y.z - z.y) / s, (z.x - x.z) / s, (x.y - y.x) / s, 0.25 * s)
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        Quat::from_xyzw(0.25 * s, (y.x + x.y) / s, (z.x + x.z) / s, (y.z - z.y) / s)
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        Quat::from_xyzw((y.x + x.y) / s, 0.25 * s, (z.y + y.z) / s, (z.x - x.z) / s)
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        Quat::from_xyzw((z.x + x.z) / s, (z.y + y.z) / s, 0.25 * s, (x.y - y.x) / s)
    };
    q.normalize()
}

fn unit(h: &mut u64) -> f64 {
    f64::from(unit24_of64(splitmix64_next(h)))
}

impl Along {
    pub fn check(&self) -> Result<(), String> {
        let ok = |v: f32, lo: f32, hi: f32| v.is_finite() && v >= lo && v <= hi;
        if !ok(self.spacing, 1e-3, 1e6) {
            return Err(format!(
                "spacing must be 0.001 to 1000000 metres, got {}",
                self.spacing
            ));
        }
        for (key, v, lo, hi) in [
            ("from", self.from, 0.0, 1e9),
            ("to", self.to, 0.0, 1e9),
            ("jitter", self.jitter, 0.0, 1e6),
            ("lateralJitter", self.lateral, 0.0, 1e6),
            ("chance", self.chance, 0.0, 1.0),
            ("lean", self.lean, 0.0, 1.0),
            ("stretch", self.stretch, 0.0, 1e6),
            ("minScale", self.scale[0], 0.0, 1e6),
            ("maxScale", self.scale[1], 0.0, 1e6),
        ] {
            if !ok(v, lo, hi) {
                return Err(format!("{key} must be {lo} to {hi}, got {v}"));
            }
        }
        if self.offsets.iter().any(|o| !o.is_finite()) {
            return Err("offsets must be finite".into());
        }
        Ok(())
    }
}

/// Lays `a` along `line`, on `ground` when it stands on it, each where `keep`
/// has it: a distance along the line and an offset.
pub fn along(
    line: &Line,
    a: &Along,
    ground: Option<Ground>,
    keep: &dyn Fn(f64, f64) -> bool,
) -> Result<Vec<Laid>, String> {
    a.check()?;
    let length = line.length();
    let to = if a.to > 0.0 {
        f64::from(a.to).min(length)
    } else {
        length
    };
    let from = f64::from(a.from);
    let spacing = f64::from(a.spacing);
    if from > to || line.stations.len() < 2 {
        return Ok(Vec::new());
    }
    let count = ((to - from) / spacing).floor() as usize;
    if count > 1 << 22 {
        return Err("a line lays at most 4194304 stations; widen the spacing".into());
    }
    let offsets: &[f32] = if a.offsets.is_empty() {
        &[0.0]
    } else {
        &a.offsets
    };
    let seed = mix64(u64::from(a.seed) ^ GOLDEN64);
    // Where a station's offset stands: x, ground (or line) y, z, and the
    // ground's normal leant by `lean`.
    let stand = |s: &Station, o: f64| {
        let r = s.right();
        let (x, z) = (s.at[0] + r[0] * o, s.at[2] + r[1] * o);
        let g = ground.filter(|_| a.on_ground).and_then(|g| g.at(x, z));
        let (y, [dx, dz]) = g.map_or((s.at[1], [0.0; 2]), |a| (f64::from(a.height), a.slope));
        let n = Vec3::new(-dx, 1.0, -dz).normalize();
        let up = Vec3::Y.lerp(n, a.lean).normalize_or(Vec3::Y);
        ([x, y, z], up)
    };
    let mut out = Vec::new();
    let last = if a.stretch > 0.0 { count } else { count + 1 };
    for k in 0..last {
        for (j, &o) in offsets.iter().enumerate() {
            let mut h = mix64(seed ^ mix64((k as u64) << 16 | j as u64));
            if unit(&mut h) >= f64::from(a.chance) && a.chance < 1.0 {
                continue;
            }
            let d = from + spacing * k as f64;
            let jit = (unit(&mut h) - 0.5) * f64::from(a.jitter);
            let lat = (unit(&mut h) - 0.5) * f64::from(a.lateral);
            let o = f64::from(o) + lat;
            let (t, s) = (a.scale[0], a.scale[1]);
            let scale = f64::from(t) + f64::from(s - t) * unit(&mut h);
            let d = (d + jit).clamp(from, to);
            if inside(&a.skip, d).is_some() || !keep(d, o) {
                continue;
            }
            let st = line.at(d);
            let (at, up) = stand(&st, o);
            let (at, rotation, scale) = if a.stretch > 0.0 {
                let next = line.at((d + spacing).min(to));
                if inside(&a.skip, next.distance).is_some() {
                    continue;
                }
                let (end, _) = stand(&next, o);
                let chord = Vec3::new(
                    (end[0] - at[0]) as f32,
                    (end[1] - at[1]) as f32,
                    (end[2] - at[2]) as f32,
                );
                let mid = [0, 1, 2].map(|i| (at[i] + end[i]) * 0.5);
                (
                    mid,
                    basis(chord, up),
                    Vec3::new(scale as f32, scale as f32, chord.length() / a.stretch),
                )
            } else {
                let f = Vec3::new(st.forward[0] as f32, 0.0, st.forward[1] as f32);
                let r = Vec3::new(-f.z, 0.0, f.x);
                let side = if o >= 0.0 { r } else { -r };
                let face = match a.facing {
                    Facing::Along => f,
                    Facing::Outward => side,
                    Facing::Inward => -side,
                    Facing::Random => loop {
                        let (u, v) = (unit(&mut h) * 2.0 - 1.0, unit(&mut h) * 2.0 - 1.0);
                        let l = u * u + v * v;
                        if l > 1e-4 && l <= 1.0 {
                            break Vec3::new(u as f32, 0.0, v as f32);
                        }
                    },
                };
                // Upright facing `face`, then leant to `up`.
                let turn = basis(face, Vec3::Y);
                let lean = og_core::math::quat_from_rotation_arc(Vec3::Y, up);
                (at, lean * turn, Vec3::splat(scale as f32))
            };
            out.push(Laid {
                at,
                rotation,
                scale,
                kind: a.kind,
                tags: a.tags,
            });
        }
    }
    Ok(out)
}

/// `laid` stored about `origin` (metres), 32 bytes each.
pub fn pack(laid: &[Laid], origin: [f64; 3]) -> InstanceSet {
    InstanceSet {
        origin,
        instances: laid
            .iter()
            .map(|p| {
                let local = [0, 1, 2].map(|k| (p.at[k] - origin[k]) as f32);
                Instance::new(local.into(), p.rotation, p.scale, p.kind, p.tags)
            })
            .collect(),
    }
}

// ── ribbon ───────────────────────────────────────────────────────────────

/// A cross-section swept along a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Ribbon {
    /// The section's points, left to right seen along the line: metres to
    /// the right and up. A point given twice is a hard edge (a kerb).
    pub profile: Vec<[f32; 2]>,
    /// Each point's u (empty: metres across from the first, over `u_scale`).
    pub u: Vec<f32>,
    pub u_scale: f32,
    /// Metres along the line per unit of v.
    pub v_scale: f32,
    /// The distances along the line swept between (`to` 0: its end): that
    /// stretch of the whole ribbon, bit for bit, so two that end and begin
    /// at one of the line's stations share its points and normals there.
    pub from: f64,
    pub to: f64,
    /// Lay each point on the ground (plus its height and `lift`), else at
    /// the line's height.
    pub drape: bool,
    /// The points that meet the ground though the ribbon is not draped
    /// (empty: none): such a point lies on the ground's own triangles plus
    /// its height and `lift`, and the faces either side of it are split at
    /// half the ground's spacing, easing from the line's heights to the
    /// ground's, so the ribbon's edge runs into the ground instead of
    /// standing over it as an edge of its own at a grazing view.
    pub grounded: Vec<bool>,
    pub lift: f32,
    /// Distance ranges that keep the line's heights though draped (a
    /// bridge's deck).
    pub follow: Vec<[f64; 2]>,
    /// The profile's scale across along the line: [distance, scale] keys
    /// in order, linear between them and held past the ends (empty: 1). A
    /// river widening down its course.
    pub widths: Vec<[f64; 2]>,
    /// Each station's v as [distance, v] keys in order, linear between
    /// them (empty: distance over `v_scale`). A flow map's rows laid where
    /// the course needs them.
    pub v: Vec<[f64; 2]>,
}

/// The value `keys` ([distance, value], in order) give at `d`: linear
/// between them, held past the ends.
fn keyed(keys: &[[f64; 2]], d: f64) -> f64 {
    let k = keys.partition_point(|k| k[0] <= d);
    match (k.checked_sub(1).map(|j| keys[j]), keys.get(k)) {
        (Some(a), Some(b)) if b[0] > a[0] => a[1] + (b[1] - a[1]) * (d - a[0]) / (b[0] - a[0]),
        (Some(a), _) => a[1],
        (None, Some(b)) => b[1],
        (None, None) => 1.0,
    }
}

/// A swept mesh, as og.render.bufferGeometry takes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    pub indices: Vec<u32>,
}

/// Sweeps `r` along `line` over `ground`.
pub fn ribbon(line: &Line, r: &Ribbon, ground: Option<Ground>) -> Result<Mesh, String> {
    raised(line, r, ground, &|_, q| q, &|_, _, _, _| 0.0)
}

/// [`ribbon`] with its profile's points moved, no further out than its
/// widest, to where `bend` lays them at a distance along the line, and the
/// line's heights raised at each point by what `raise` gives for its x and
/// z, the line's height beside it, how far right of the line it is and the
/// distance along it.
pub(crate) fn raised(
    line: &Line,
    r: &Ribbon,
    ground: Option<Ground>,
    bend: &dyn Fn(f64, [f64; 2]) -> [f64; 2],
    raise: &dyn Fn([f64; 2], f64, f64, f64) -> f64,
) -> Result<Mesh, String> {
    let m = r.profile.len();
    if m < 2 {
        return Err("a ribbon's profile needs at least two points".into());
    }
    if r.profile.iter().flatten().any(|v| !v.is_finite()) {
        return Err("a ribbon's profile must be finite".into());
    }
    if !r.u.is_empty() && r.u.len() != m {
        return Err(format!(
            "a ribbon's u gives {} values for {m} profile points",
            r.u.len()
        ));
    }
    for (key, v) in [("uScale", r.u_scale), ("vScale", r.v_scale)] {
        if !(v.is_finite() && v > 0.0) {
            return Err(format!("a ribbon's {key} must be above 0, got {v}"));
        }
    }
    if !(r.lift.is_finite() && r.from.is_finite() && r.to.is_finite()) {
        return Err("a ribbon's lift, from and to must be finite".into());
    }
    for (key, keys) in [("widths", &r.widths), ("v", &r.v)] {
        if keys.iter().flatten().any(|v| !v.is_finite())
            || keys.windows(2).any(|w| w[1][0] < w[0][0])
        {
            return Err(format!(
                "a ribbon's {key} must be finite keys in order of distance"
            ));
        }
    }
    let length = line.length();
    let to = if r.to > 0.0 { r.to.min(length) } else { length };
    let from = r.from.max(0.0);
    if line.stations.len() < 2 || to <= from {
        return Ok(Mesh::default());
    }
    // A draped ribbon lies on the ground between its points too: its
    // points and stations are no further apart than half the ground's
    // spacing, so the ground's own slopes and bumps never cross it.
    if !r.grounded.is_empty() && r.grounded.len() != m {
        return Err(format!(
            "a ribbon's grounded gives {} flags for {m} profile points",
            r.grounded.len()
        ));
    }
    let meets = r.grounded.iter().any(|&g| g);
    let step = ground
        .filter(|_| r.drape || meets)
        .map(|g| g.lattice.spacing[0].min(g.lattice.spacing[1]) / 2.0);
    // The whole line's stations with both ends among them, and the rows
    // swept: one more either side, for the normals at the ends.
    let mut whole = line.stations.clone();
    for d in [from, to] {
        let k = whole.partition_point(|s| s.distance < d);
        if whole.get(k).is_none_or(|s| s.distance != d) {
            whole.insert(k, line.at(d));
        }
    }
    let mut stations = vec![whole[0]];
    for w in whole.windows(2) {
        if let Some(step) = step {
            let (a, b) = (w[0].distance, w[1].distance);
            let parts = ((b - a) / step).ceil().max(1.0) as usize;
            stations.extend((1..parts).map(|k| line.at(a + (b - a) * k as f64 / parts as f64)));
        }
        stations.push(w[1]);
    }
    let first = stations.partition_point(|s| s.distance < from);
    let end = stations.partition_point(|s| s.distance <= to);
    let rows = first.saturating_sub(1)..(end + 1).min(stations.len());
    let given: Vec<f32> = if r.u.is_empty() {
        let mut acc = 0.0f32;
        (0..m)
            .map(|j| {
                if j > 0 {
                    let (a, b) = (r.profile[j - 1], r.profile[j]);
                    acc += ((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1])).sqrt();
                }
                acc / r.u_scale
            })
            .collect()
    } else {
        r.u.clone()
    };
    // The profile, its faces split across at the same step.
    // Widths scale the section across, so split it at the widest.
    let widest = r.widths.iter().map(|w| w[1]).fold(1.0f64, f64::max);
    // Each point's share of the ground's height (1 where it meets it).
    let met = |j: usize| f32::from(u8::from(r.grounded.get(j).copied().unwrap_or(false)));
    let mut profile = vec![r.profile[0]];
    let mut u = vec![given[0]];
    let mut on = vec![met(0)];
    for j in 1..m {
        let (a, b) = (r.profile[j - 1], r.profile[j]);
        // Only the faces that drape or ease onto the ground are split.
        let split = r.drape || met(j - 1) != met(j) || met(j) > 0.0;
        let parts = step.filter(|_| split).map_or(1, |step| {
            (f64::from((b[0] - a[0]).abs()) * widest / step)
                .ceil()
                .max(1.0) as usize
        });
        for k in 1..=parts {
            let t = k as f32 / parts as f32;
            profile.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            u.push(given[j - 1] + (given[j] - given[j - 1]) * t);
            on.push(met(j - 1) + (met(j) - met(j - 1)) * t);
        }
    }
    let m = profile.len();
    let mut mesh = Mesh::default();
    // How far each station's section runs to its right and to its left
    // before the ground is another station's: the radius of the largest
    // circle that touches the line at the station on that side and holds
    // no other station (its centre is as near that station as this one).
    // Round a smooth bend that is the bend's radius; at a corner the
    // sections either side stop on the corner's bisector; where two
    // stretches of the line pass closer than the ribbon's width, halfway
    // between them. A point further out would lie over another station's
    // section and fold the ribbon over itself, so it is held there: the
    // inside of a bend pinches to the bend's centre and covers the ground
    // once. (A circle that touches the line at c on the side n and passes
    // through q, u = q - c, has the radius u·u / 2n·u.)
    let widest_at = profile
        .iter()
        .map(|q| f64::from(q[0].abs()))
        .fold(0.0, f64::max)
        * widest;
    let reach: Vec<[f64; 2]> = {
        // Only a station within twice the widest offset can hold a
        // section in: the stations by the square of that size they are in.
        let cell = (2.0 * widest_at).max(1e-6);
        let key = |s: &Station| {
            [
                (s.at[0] / cell).floor() as i64,
                (s.at[2] / cell).floor() as i64,
            ]
        };
        let mut near: std::collections::BTreeMap<[i64; 2], Vec<usize>> =
            std::collections::BTreeMap::new();
        for (i, s) in stations.iter().enumerate() {
            near.entry(key(s)).or_default().push(i);
        }
        stations[rows.clone()]
            .iter()
            .map(|s| {
                let (right, [kx, kz]) = (s.right(), key(s));
                let mut reach = [f64::INFINITY; 2];
                for other in (-1..=1)
                    .flat_map(|dx| (-1..=1).map(move |dz| [kx + dx, kz + dz]))
                    .filter_map(|k| near.get(&k))
                    .flatten()
                {
                    let q = &stations[*other];
                    let u = [q.at[0] - s.at[0], q.at[2] - s.at[2]];
                    let (uu, side) = (u[0] * u[0] + u[1] * u[1], right[0] * u[0] + right[1] * u[1]);
                    // A station at this one's place, or dead ahead or
                    // behind, holds neither side in.
                    if uu > 1e-12 && side.abs() > 1e-9 * uu.sqrt() {
                        let k = usize::from(side < 0.0);
                        reach[k] = reach[k].min(uu / (2.0 * side.abs()));
                    }
                }
                reach
            })
            .collect()
    };
    let mut p = Vec::with_capacity(rows.len() * m);
    // The points held in: their neighbours along and across are where
    // they are, so they take the line's and the section's own directions.
    let stations = &stations[rows.clone()];
    let n = stations.len();
    let (first, end) = (first - rows.start, end - rows.start);
    let mut held = Vec::with_capacity(n * m);
    let mut scales = Vec::with_capacity(n);
    for (i, s) in stations.iter().enumerate() {
        let right = s.right();
        let follow = inside(&r.follow, s.distance).is_some();
        let v = if r.v.is_empty() {
            ((s.distance - from) / f64::from(r.v_scale)) as f32
        } else {
            keyed(&r.v, s.distance) as f32
        };
        let scale = if r.widths.is_empty() {
            1.0
        } else {
            keyed(&r.widths, s.distance)
        };
        scales.push(scale as f32);
        for (j, q) in profile.iter().enumerate() {
            let [wide, up] = bend(s.distance, q.map(f64::from));
            let wide = wide * scale;
            let across = wide.signum() * wide.abs().min(reach[i][usize::from(wide < 0.0)]);
            held.push(across != wide);
            let (x, z) = (s.at[0] + right[0] * across, s.at[2] + right[1] * across);
            let share = if r.drape { 1.0 } else { f64::from(on[j]) };
            let line = s.at[1] + up + raise([x, z], s.at[1], across, s.distance);
            let y = match ground
                .filter(|_| share > 0.0 && !follow)
                .and_then(|g| g.at(x, z))
            {
                Some(g) => {
                    let laid = f64::from(g.height) + up + f64::from(r.lift);
                    line + (laid - line) * share
                }
                None => line,
            };
            p.push(Vec3::new(x as f32, y as f32, z as f32));
            mesh.uvs.extend([u[j], v]);
        }
    }
    let same = |a: usize, b: usize| profile[a] == profile[b];
    for i in first..end {
        let (i0, i1) = (i.saturating_sub(1), (i + 1).min(n - 1));
        for j in 0..m {
            let j0 = if j > 0 && !same(j - 1, j) { j - 1 } else { j };
            let j1 = if j + 1 < m && !same(j + 1, j) {
                j + 1
            } else {
                j
            };
            let (along, across) = if held[i * m + j] {
                let at = |k: usize| Vec3::from(stations[k].at.map(|v| v as f32));
                let right = stations[i].right().map(|v| v as f32);
                let (dx, dy) = (
                    (profile[j1][0] - profile[j0][0]) * scales[i],
                    profile[j1][1] - profile[j0][1],
                );
                (at(i1) - at(i0), Vec3::new(right[0] * dx, dy, right[1] * dx))
            } else {
                (p[i1 * m + j] - p[i0 * m + j], p[i * m + j1] - p[i * m + j0])
            };
            let normal = across.cross(along).normalize_or(Vec3::Y);
            mesh.normals.extend(normal.to_array());
        }
    }
    p.truncate(end * m);
    mesh.positions = p[first * m..].iter().flat_map(|v| v.to_array()).collect();
    mesh.uvs.truncate(end * m * 2);
    mesh.uvs.drain(..first * m * 2);
    let n = end - first;
    if (n * m) as u64 > u64::from(u32::MAX) {
        return Err("a ribbon holds at most 4294967295 vertices".into());
    }
    for i in 0..n - 1 {
        for j in 0..m - 1 {
            if same(j, j + 1) {
                continue;
            }
            let a = (i * m + j) as u32;
            let (b, c, d) = (a + 1, a + m as u32, a + m as u32 + 1);
            mesh.indices.extend([a, b, c, b, d, c]);
        }
    }
    Ok(mesh)
}
