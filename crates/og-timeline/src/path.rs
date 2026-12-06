//! Paths: a spline through (or controlled by) points, measured by arc
//! length so `t` 0..1 moves along it at an even speed whatever the spacing
//! of its points.
//!
//! - `catmullRom`: through every point, as three.js's `CatmullRomCurve3`
//!   with `curveType "catmullrom"`: a cardinal spline whose `tension` (0.5
//!   is Catmull-Rom) scales the tangents; an open path's ends are
//!   extrapolated as three.js does.
//! - `bezier`: cubic Bezier segments, `p0 c0 c1 p1 c2 c3 p2 ...` (3n + 1
//!   points open; 3n closed, the last segment returning to `p0`), as
//!   three.js's `CubicBezierCurve3` chained in a `CurvePath`.
//! - `linear`: straight segments, as three.js's `LineCurve3` in a `CurvePath`.
//!
//! All cubic polynomial coefficients, arc-length LUT samples, and Wang et al.
//! Double-Reflection Rotation-Minimizing Frames (Parallel Transport RMF `up`)
//! are precomputed once into [`BakedPath`] at construction — zero per-frame
//! polynomial recomputation and zero 180° gimbal flip on vertical loops.

use og_core::glam::Vec3;

/// Chords per segment in the arc-length / RMF table.
pub const SAMPLES: usize = 32;

/// How the points make the curve.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PathKind {
    #[default]
    CatmullRom,
    Bezier,
    Linear,
}

impl PathKind {
    /// The IDL name (`catmullRom`, `bezier`, `linear`).
    pub fn name(self) -> &'static str {
        match self {
            PathKind::CatmullRom => "catmullRom",
            PathKind::Bezier => "bezier",
            PathKind::Linear => "linear",
        }
    }

    pub fn from_name(name: &str) -> Option<PathKind> {
        Some(match name {
            "catmullRom" => PathKind::CatmullRom,
            "bezier" => PathKind::Bezier,
            "linear" => PathKind::Linear,
            _ => return None,
        })
    }

    /// The code (the IDL enum's variant index).
    pub fn code(self) -> u32 {
        self as u32
    }

    pub fn from_code(code: u32) -> Option<PathKind> {
        [PathKind::CatmullRom, PathKind::Bezier, PathKind::Linear]
            .get(code as usize)
            .copied()
    }
}

/// What makes a path.
#[derive(Clone, Debug, PartialEq)]
pub struct PathDesc {
    pub points: Vec<Vec3>,
    /// The last point joins the first.
    pub closed: bool,
    pub kind: PathKind,
    /// Catmull-Rom's tangent scale (three.js's `tension`, 0.5).
    pub tension: f32,
}

impl Default for PathDesc {
    fn default() -> Self {
        PathDesc {
            points: Vec::new(),
            closed: false,
            kind: PathKind::CatmullRom,
            tension: 0.5,
        }
    }
}

/// A point of a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathSample {
    pub position: Vec3,
    /// The unit direction of travel.
    pub tangent: Vec3,
    /// Rotation-minimizing unit `up` perpendicular to `tangent` (Parallel
    /// Transport RMF: smooth through vertical tangents with zero gimbal flip).
    pub up: Vec3,
}

/// The path's point nearest another point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nearest {
    /// Its arc-length parameter, 0..1.
    pub t: f32,
    pub position: Vec3,
    pub distance: f32,
}

/// Precomputed cubic polynomial `c0 + c1*u + c2*u^2 + c3*u^3` for one segment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicSegment {
    pub c0: Vec3,
    pub c1: Vec3,
    pub c2: Vec3,
    pub c3: Vec3,
}

impl CubicSegment {
    #[inline]
    pub fn position(&self, u: f32) -> Vec3 {
        og_core::math::cubic_at([self.c0, self.c1, self.c2, self.c3], u)
    }

    #[inline]
    pub fn derivative(&self, u: f32) -> Vec3 {
        self.c1 + (self.c2 * 2.0 + self.c3 * (3.0 * u)) * u
    }

    #[inline]
    pub fn second_derivative(&self, u: f32) -> Vec3 {
        self.c2 * 2.0 + self.c3 * (6.0 * u)
    }
}

/// One precomputed arc-length + Parallel Transport RMF sample along a [`BakedPath`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcSample {
    pub seg: u32,
    pub u: f32,
    /// Cumulative arc length from path start.
    pub s: f32,
    pub position: Vec3,
    pub tangent: Vec3,
    /// Rotation-minimizing up vector propagated via Double-Reflection RMF.
    pub rmf_up: Vec3,
}

/// Precomputed cubic segments, arc-length LUT, and RMF frames for a [`Path`].
#[derive(Clone, Debug, PartialEq)]
pub struct BakedPath {
    pub segments: Vec<CubicSegment>,
    pub arc_lut: Vec<ArcSample>,
    pub total_length: f32,
    pub closed: bool,
}

/// A path with its precomputed [`BakedPath`] (cubic coefficients, arc-length LUT, and RMF frames).
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    desc: PathDesc,
    baked: BakedPath,
}

impl Path {
    /// Checks the points against the kind, caches cubic coefficients, tabulates
    /// arc length, and propagates Parallel Transport RMF `up` vectors.
    pub fn new(desc: PathDesc) -> Result<Path, String> {
        let n = desc.points.len();
        if desc.points.iter().any(|p| !p.is_finite()) {
            return Err("a path's points must be finite".into());
        }
        if !desc.tension.is_finite() {
            return Err("a path's tension must be finite".into());
        }
        let seg_count = match desc.kind {
            PathKind::CatmullRom | PathKind::Linear => {
                if n < 2 {
                    return Err(format!(
                        "a {} path needs at least 2 points (it has {n})",
                        desc.kind.name()
                    ));
                }
                if desc.closed { n } else { n - 1 }
            }
            PathKind::Bezier => {
                if desc.closed {
                    if n < 3 || !n.is_multiple_of(3) {
                        return Err(format!(
                            "a closed bezier path has 3 points per segment (p0 c0 c1, p1 c2 c3, ...; it has {n})"
                        ));
                    }
                    n / 3
                } else {
                    if n < 4 || !(n - 1).is_multiple_of(3) {
                        return Err(format!(
                            "an open bezier path has 3n + 1 points (p0 c0 c1 p1 c2 c3 p2 ...; it has {n})"
                        ));
                    }
                    (n - 1) / 3
                }
            }
        };

        let at = |k: isize| -> Vec3 { desc.points[k.rem_euclid(n as isize) as usize] };
        let mut segments = Vec::with_capacity(seg_count);
        for i in 0..seg_count {
            let coeffs = match desc.kind {
                PathKind::CatmullRom => {
                    let ii = i as isize;
                    let pts = if desc.closed {
                        [at(ii - 1), at(ii), at(ii + 1), at(ii + 2)]
                    } else {
                        let p0 = if ii > 0 {
                            at(ii - 1)
                        } else {
                            desc.points[0] * 2.0 - desc.points[1]
                        };
                        let p3 = if (ii + 2) < n as isize {
                            at(ii + 2)
                        } else {
                            desc.points[n - 1] * 2.0 - desc.points[n - 2]
                        };
                        [p0, at(ii), at(ii + 1), p3]
                    };
                    og_core::math::cardinal_cubic(pts, desc.tension)
                }
                PathKind::Bezier => {
                    let b = 3 * i as isize;
                    let (a, c0, c1, d) = (at(b), at(b + 1), at(b + 2), at(b + 3));
                    [
                        a,
                        (c0 - a) * 3.0,
                        (a - c0 * 2.0 + c1) * 3.0,
                        d - a + (c0 - c1) * 3.0,
                    ]
                }
                PathKind::Linear => {
                    let (a, b) = (at(i as isize), at(i as isize + 1));
                    [a, b - a, Vec3::ZERO, Vec3::ZERO]
                }
            };
            segments.push(CubicSegment {
                c0: coeffs[0],
                c1: coeffs[1],
                c2: coeffs[2],
                c3: coeffs[3],
            });
        }

        let eval_tangent = |seg: &CubicSegment, u: f32, pos: Vec3| -> Vec3 {
            let d = seg.derivative(u).normalize_or_zero();
            if d != Vec3::ZERO {
                return d;
            }
            let du = 1.0 / SAMPLES as f32;
            let (a, b) = if u < 0.5 {
                (pos, seg.position((u + du).min(1.0)))
            } else {
                (seg.position((u - du).max(0.0)), pos)
            };
            (b - a).normalize_or(Vec3::Z)
        };

        let total_samples = seg_count * SAMPLES + 1;
        let mut arc_lut = Vec::with_capacity(total_samples);
        let p0 = segments[0].position(0.0);
        let t0 = eval_tangent(&segments[0], 0.0, p0);
        let r0 = up_of(t0);
        arc_lut.push(ArcSample {
            seg: 0,
            u: 0.0,
            s: 0.0,
            position: p0,
            tangent: t0,
            rmf_up: r0,
        });

        let mut total = 0.0f32;
        let mut prev_pos = p0;
        let mut prev_tan = t0;
        let mut prev_up = r0;
        for (i, seg) in segments.iter().enumerate() {
            for k in 1..=SAMPLES {
                let u = k as f32 / SAMPLES as f32;
                let pos = seg.position(u);
                let tan = eval_tangent(seg, u, pos);
                total += pos.distance(prev_pos);
                // Wang et al. Double-Reflection Parallel Transport RMF.
                let v1 = pos - prev_pos;
                let c1 = v1.length_squared();
                let (r_l, t_l) = if c1 > 1e-10 {
                    let s1 = 2.0 / c1;
                    (
                        prev_up - s1 * v1.dot(prev_up) * v1,
                        prev_tan - s1 * v1.dot(prev_tan) * v1,
                    )
                } else {
                    (prev_up, prev_tan)
                };
                let v2 = tan - t_l;
                let c2 = v2.length_squared();
                let r_raw = if c2 > 1e-10 {
                    r_l - (2.0 / c2) * v2.dot(r_l) * v2
                } else {
                    r_l
                };
                let rmf_up = (r_raw - tan * r_raw.dot(tan)).normalize_or_zero();
                let rmf_up = if rmf_up == Vec3::ZERO {
                    up_of(tan)
                } else {
                    rmf_up
                };
                arc_lut.push(ArcSample {
                    seg: i as u32,
                    u,
                    s: total,
                    position: pos,
                    tangent: tan,
                    rmf_up,
                });
                prev_pos = pos;
                prev_tan = tan;
                prev_up = rmf_up;
            }
        }

        let baked = BakedPath {
            segments,
            arc_lut,
            total_length: total,
            closed: desc.closed,
        };
        Ok(Path { desc, baked })
    }

    pub fn desc(&self) -> &PathDesc {
        &self.desc
    }

    /// The precomputed cubic segments, arc-length LUT, and RMF frames.
    pub fn baked(&self) -> &BakedPath {
        &self.baked
    }

    /// Its length along the curve (the chords of the table).
    pub fn length(&self) -> f32 {
        self.baked.total_length
    }

    pub fn segments(&self) -> usize {
        self.baked.segments.len()
    }

    /// Segment `i`'s point at its own parameter `s` (0..1, not arc length).
    pub fn point(&self, i: usize, s: f32) -> Vec3 {
        self.baked.segments[i].position(s)
    }

    /// Segment `i`'s derivative at `s`.
    fn derivative(&self, i: usize, s: f32) -> Vec3 {
        self.baked.segments[i].derivative(s)
    }

    /// The segment, local parameter, and LUT index pair at `distance` along the path.
    fn locate(&self, distance: f32) -> (usize, f32, usize, f32) {
        let lut = &self.baked.arc_lut;
        let last = lut.len() - 1;
        if distance <= 0.0 || self.baked.total_length <= 0.0 {
            return (0, 0.0, 0, 0.0);
        }
        if distance >= lut[last].s {
            return (self.segments() - 1, 1.0, last.saturating_sub(1), 1.0);
        }
        let split = lut.partition_point(|sample| sample.s <= distance);
        let lo = split.saturating_sub(1).min(last - 1);
        let hi = lo + 1;
        let span = lut[hi].s - lut[lo].s;
        let f = if span > 0.0 {
            ((distance - lut[lo].s) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let seg = (lo / SAMPLES).min(self.segments() - 1);
        let s = ((lo - seg * SAMPLES) as f32 + f) / SAMPLES as f32;
        (seg, s.clamp(0.0, 1.0), lo, f)
    }

    /// The arc length at segment `i`'s parameter `s`.
    fn distance_at(&self, i: usize, s: f32) -> f32 {
        let g = s * SAMPLES as f32;
        let k = (g as usize).min(SAMPLES - 1);
        let j = i * SAMPLES + k;
        let a = self.baked.arc_lut[j].s;
        let b = self.baked.arc_lut[j + 1].s;
        a + (b - a) * (g - k as f32)
    }

    fn sample_at(&self, i: usize, s: f32, lut_lo: usize, lut_f: f32) -> PathSample {
        let seg = &self.baked.segments[i];
        let position = seg.position(s);
        let mut tangent = self.derivative(i, s).normalize_or_zero();
        if tangent == Vec3::ZERO {
            let (a, b) = if s < 0.5 {
                (position, seg.position((s + 1.0 / SAMPLES as f32).min(1.0)))
            } else {
                (seg.position((s - 1.0 / SAMPLES as f32).max(0.0)), position)
            };
            tangent = (b - a).normalize_or(Vec3::Z);
        }
        let u0 = self.baked.arc_lut[lut_lo].rmf_up;
        let u1 = self.baked.arc_lut[(lut_lo + 1).min(self.baked.arc_lut.len() - 1)].rmf_up;
        let blended = u0.lerp(u1, lut_f);
        let proj = blended - tangent * blended.dot(tangent);
        let up = if proj.length_squared() > 1e-8 {
            proj.normalize()
        } else {
            up_of(tangent)
        };
        PathSample {
            position,
            tangent,
            up,
        }
    }

    /// The point at arc-length parameter `t` (0 the start, 1 the end; a
    /// closed path wraps, an open one clamps).
    pub fn sample(&self, t: f32) -> PathSample {
        let t = self.wrap(t);
        let (i, s, lo, f) = self.locate(t * self.length());
        self.sample_at(i, s, lo, f)
    }

    /// The point at `distance` along the path (wrapped or clamped as `sample`).
    pub fn sample_distance(&self, distance: f32) -> PathSample {
        let len = self.length();
        if len <= 0.0 {
            return self.sample_at(0, 0.0, 0, 0.0);
        }
        self.sample(distance / len)
    }

    fn wrap(&self, t: f32) -> f32 {
        if !t.is_finite() {
            return 0.0;
        }
        if self.desc.closed {
            let w = t - t.floor();
            // 1 is the start again; keep it the end so a lap's last tick is at the join.
            if w == 0.0 && t > 0.0 { 1.0 } else { w }
        } else {
            t.clamp(0.0, 1.0)
        }
    }

    /// The point of the path nearest `target`: scans precomputed `arc_lut`
    /// positions, then runs 4 bounded Newton-Raphson refinement iterations on
    /// the cached cubic segment (with local interval guard).
    pub fn nearest(&self, target: Vec3) -> Nearest {
        let mut best_d = f32::MAX;
        let mut best_idx = 0usize;
        for (idx, sample) in self.baked.arc_lut.iter().enumerate() {
            let d = sample.position.distance_squared(target);
            if d < best_d {
                best_d = d;
                best_idx = idx;
            }
        }
        let sample = self.baked.arc_lut[best_idx];
        let seg_i = sample.seg as usize;
        let seg = &self.baked.segments[seg_i];
        let step = 1.0 / SAMPLES as f32;
        let lo_bound = (sample.u - step).max(0.0);
        let hi_bound = (sample.u + step).min(1.0);
        let mut s = sample.u;
        let mut cur_d = best_d;
        for _ in 0..4 {
            let p = seg.position(s);
            let dp = seg.derivative(s);
            let d2p = seg.second_derivative(s);
            let diff = p - target;
            let f = diff.dot(dp);
            let df = dp.length_squared() + diff.dot(d2p);
            if df.abs() < 1e-8 {
                break;
            }
            let cand = (s - f / df).clamp(lo_bound, hi_bound);
            let cand_d = seg.position(cand).distance_squared(target);
            if cand_d <= cur_d {
                s = cand;
                cur_d = cand_d;
            } else {
                break;
            }
        }
        let position = seg.position(s);
        let len = self.length();
        Nearest {
            t: if len > 0.0 {
                (self.distance_at(seg_i, s) / len).clamp(0.0, 1.0)
            } else {
                0.0
            },
            position,
            distance: position.distance(target),
        }
    }
}

/// World +Y made perpendicular to `tangent` (world +Z when they are parallel).
pub fn up_of(tangent: Vec3) -> Vec3 {
    let up = Vec3::Y - tangent * tangent.dot(Vec3::Y);
    if up.length_squared() > 1e-6 {
        up.normalize()
    } else {
        (Vec3::Z - tangent * tangent.dot(Vec3::Z)).normalize_or(Vec3::Z)
    }
}
