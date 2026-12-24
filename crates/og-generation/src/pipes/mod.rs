//! `og.procgen.pipes`: pipes, ducts and cables from port to port, round
//! what stands in their way and clear of each other, held by supports.

mod route;

use crate::machine::{append, part, solid, tube};
use og_api::wire::{self, PipeSpan, PipeSupport, PipeWay, PipesDesc, PipesResult, ShapePoints};
use og_core::glam::{DMat3, DVec2, DVec3, Vec3};
use og_core::math::double;
use og_shape::generators::Mesh;
use route::{Block, EPS, Region, Run, chords, way, way_of};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Rings round a bend.
const RINGS: u32 = 8;

fn size(name: &str, v: f64, least: f64) -> Result<f64, String> {
    match v.is_finite() && v >= least {
        true => Ok(v),
        false => Err(format!("{name} is at least {least}, not {v}")),
    }
}

fn runs(d: &PipesDesc) -> Result<Vec<Run>, String> {
    let mut out: Vec<Run> = Vec::new();
    for (i, r) in d.runs.iter().enumerate() {
        let port = |p: &wire::PipePort, which: &str| {
            if !p.at.is_finite() {
                return Err(format!("run {i}'s {which} is not at a finite place"));
            }
            way_of(p.out.as_dvec3())
                .ok_or_else(|| format!("run {i}'s {which} leaves along x, y or z, not {}", p.out))
        };
        let radius = size(&format!("run {i}'s radius"), r.radius, 1e-4)?;
        let at = [r.from.at.as_dvec3(), r.to.at.as_dvec3()];
        let out_by = [port(&r.from, "start")?, port(&r.to, "end")?];
        let run = Run {
            at,
            out: out_by,
            far: std::array::from_fn(|k| {
                let least = match out_by[k] % 2 {
                    0 => d.min,
                    _ => d.max,
                };
                (least.as_dvec3() - at[k]).dot(way(out_by[k])).max(0.0)
            }),
            radius,
            bend: size(&format!("run {i}'s bend"), r.bend, radius)?,
            clear: size(&format!("run {i}'s room"), r.clear, 0.0)?,
        };
        size(&format!("run {i}'s spacing"), r.spacing, 0.0)?;
        for (j, o) in out.iter().enumerate() {
            let need = run.radius + o.radius + run.clear.max(o.clear);
            let near = (run.at.iter().flat_map(|a| o.at.map(|b| a.distance(b))))
                .fold(f64::INFINITY, f64::min);
            if near < need - EPS {
                return Err(format!(
                    "runs {j} and {i} end {near:.3} m apart, nearer than the {need:.3} m their radii and room take"
                ));
            }
        }
        out.push(run);
    }
    Ok(out)
}

fn obstacles(d: &PipesDesc) -> Result<Vec<Block>, String> {
    (d.obstacles.iter().enumerate())
        .map(|(i, o)| {
            size(&format!("obstacle {i}'s room"), o.clear, 0.0)?;
            let q = o.quaternion.as_dquat();
            let fine = o.position.is_finite() && q.is_finite() && q.length() > EPS;
            if !fine || !(o.size.min_element() > 0.0 && o.size.is_finite()) {
                return Err(format!("obstacle {i} is not a box with a size and a place"));
            }
            Ok(Block {
                at: o.position.as_dvec3(),
                axes: DMat3::from_quat(q.normalize()),
                half: o.size.as_dvec3() / 2.0,
                clear: o.clear,
                rod: None,
            })
        })
        .collect()
}

fn region(d: &PipesDesc) -> Result<Region, String> {
    let (min, max) = (d.min.as_dvec3(), d.max.as_dvec3());
    if !(min.is_finite() && max.is_finite() && min.cmple(max).all()) {
        return Err(format!(
            "runs go from min to max, not {} to {}",
            d.min, d.max
        ));
    }
    let lanes = (d.lanes.iter().enumerate())
        .map(|(i, l)| match (0.05..=1.0).contains(&l.cost) {
            true => Ok((l.min.as_dvec3(), l.max.as_dvec3(), l.cost)),
            false => Err(format!("a metre in lane {i} costs 0.05..1, not {}", l.cost)),
        })
        .collect::<Result<_, _>>()?;
    Ok(Region {
        min,
        max,
        cell: size("the lines' spacing", d.cell, 1e-3)?,
        turn: size("a bend's cost", d.turn, 0.0)?,
        lanes,
    })
}

/// What a run fills: its straights between corners, then its bends, which
/// cut those.
fn filled(run: &Run, corners: &[DVec3]) -> Vec<Block> {
    let straights = (corners.windows(2)).map(|c| Block::rod([c[0], c[1]], run.radius, run.clear));
    let bends = corners.windows(3).flat_map(|c| {
        let (d, e) = ((c[1] - c[0]).normalize(), (c[2] - c[1]).normalize());
        chords(c[1], d, e, run.bend).map(|c| Block::rod(c, run.radius, run.clear))
    });
    straights.chain(bends).collect()
}

/// Every run's corners, and whether they are those it had: those that still
/// hold first, then the others in their order. One that finds no way past
/// the others goes before them.
fn lay(d: &PipesDesc, runs: &[Run], solid: Vec<Block>) -> Result<Vec<(Vec<DVec3>, bool)>, String> {
    let region = region(d)?;
    let n = solid.len();
    let mut blocks = solid;
    let mut ways: Vec<Option<(Vec<DVec3>, bool)>> = vec![None; runs.len()];
    for (i, r) in runs.iter().enumerate() {
        let had: Vec<DVec3> = d.runs[i].way.iter().map(|p| p.as_dvec3()).collect();
        if r.holds(&had, &blocks, n) {
            blocks.extend(filled(r, &had));
            ways[i] = Some((had, true));
        }
    }
    let mut order: Vec<usize> = (0..runs.len()).filter(|i| ways[*i].is_none()).collect();
    let mut kept = blocks.len();
    let mut tries = 0;
    'all: loop {
        blocks.truncate(kept);
        for k in 0..order.len() {
            let i = order[k];
            if let Some(way) = region.lay(&runs[i], &blocks, n)? {
                blocks.extend(filled(&runs[i], &way));
                ways[i] = Some((way, false));
                continue;
            }
            let name = |p: usize| format!("{:.2}", runs[i].at[p].as_vec3());
            if k == 0 && kept == n || region.lay(&runs[i], &blocks[..n], n)?.is_none() {
                return Err(format!(
                    "run {i} finds no way from {} to {} clear of the obstacles, with room to bend",
                    name(0),
                    name(1)
                ));
            }
            tries += 1;
            if tries > runs.len() {
                return Err(format!(
                    "the other runs leave run {i} no way from {} to {}",
                    name(0),
                    name(1)
                ));
            }
            if k == 0 {
                // What was kept is in its way: lay all anew.
                order.extend((0..runs.len()).filter(|j| matches!(ways[*j], Some((_, true)))));
                ways.fill(None);
                kept = n;
            } else {
                order.remove(k);
                order.insert(0, i);
            }
            continue 'all;
        }
        return Ok(ways.into_iter().map(|w| w.expect("laid")).collect());
    }
}

/// A straight of a run's middle: its ends, its way and how far along the run
/// it starts. Between two bends it may have no length.
struct Straight {
    a: DVec3,
    b: DVec3,
    along: DVec3,
    s: f64,
}

/// A run's middle, bent round its corners: straights and quarter turns.
struct Middle {
    straights: Vec<Straight>,
    bend: f64,
    length: f64,
}

impl Middle {
    fn of(corners: &[DVec3], bend: f64) -> Middle {
        let n = corners.len();
        let (mut straights, mut s) = (Vec::new(), 0.0);
        for i in 1..n {
            let along = (corners[i] - corners[i - 1]).normalize();
            let a = corners[i - 1] + if i > 1 { along * bend } else { DVec3::ZERO };
            let b = corners[i] - if i + 1 < n { along * bend } else { DVec3::ZERO };
            straights.push(Straight { a, b, along, s });
            s += a.distance(b) + if i + 1 < n { bend * FRAC_PI_2 } else { 0.0 };
        }
        Middle {
            straights,
            bend,
            length: s,
        }
    }

    /// The place `s` along it.
    fn at(&self, s: f64) -> DVec3 {
        let i = (self.straights.iter()).rposition(|r| r.s <= s).unwrap_or(0);
        let r = &self.straights[i];
        let past = s - r.s - r.a.distance(r.b);
        match self.straights.get(i + 1) {
            Some(next) if past > 0.0 => {
                let (sn, c) = double::sin_cos(past / self.bend);
                r.b + (r.along * sn + next.along * (1.0 - c)) * self.bend
            }
            _ => r.a + r.along * (s - r.s),
        }
    }

    /// The run as a tube, its uvs in metres.
    fn mesh(&self, radius: f64, sides: u32) -> Mesh {
        let mut m = Mesh::default();
        let mut ring = |at: DVec3, along: DVec3, up: DVec3, s: f64| {
            let side = along.cross(up);
            for k in 0..=sides {
                let a = TAU * f64::from(k) / f64::from(sides);
                let (sn, c) = double::sin_cos(a);
                let n = up * c + side * sn;
                m.positions.push((at + n * radius).as_vec3().to_array());
                m.normals.push(n.as_vec3().to_array());
                m.uvs.push([(a * radius) as f32, s as f32]);
            }
        };
        let mut up = self.straights[0].along.any_orthonormal_vector();
        for (i, r) in self.straights.iter().enumerate() {
            let end = r.s + r.a.distance(r.b);
            ring(r.a, r.along, up, r.s);
            ring(r.b, r.along, up, end);
            let Some(next) = self.straights.get(i + 1).map(|n| n.along) else {
                break;
            };
            let (hinge, bent) = (r.along.cross(next), up.dot(next));
            let flat = hinge * up.dot(hinge);
            for k in 1..=RINGS {
                let angle = FRAC_PI_2 * f64::from(k) / f64::from(RINGS);
                let (sn, c) = double::sin_cos(angle);
                up = flat + (next * c - r.along * sn) * bent;
                // The next straight starts with the last.
                if k < RINGS {
                    let at = r.b + (r.along * sn + next * (1.0 - c)) * self.bend;
                    ring(at, r.along * c + next * sn, up, end + self.bend * angle);
                }
            }
        }
        let w = sides + 1;
        for r in 0..m.positions.len() as u32 / w - 1 {
            for k in 0..sides {
                let a = r * w + k;
                m.indices.extend([a, a + 1, a + w + 1, a, a + w + 1, a + w]);
            }
        }
        m
    }
}

/// What may hold a run up, and what its supports go clear of.
struct Hold<'a> {
    d: &'a PipesDesc,
    solid: &'a [Block],
    /// All that is filled, with its run and its place in [`filled`].
    laid: &'a [(usize, usize, Block)],
}

impl Hold<'_> {
    /// Run `i`'s supports, from its start each as far on as one can stand
    /// clear of `rods`, all supports' so far, and the spans over the most
    /// where none can.
    fn supports(
        &self,
        i: usize,
        m: &Middle,
        rods: &mut Vec<Block>,
    ) -> (Vec<Support>, Vec<PipeSpan>) {
        let most = self.d.runs[i].spacing;
        let (mut out, mut unheld): (Vec<Support>, Vec<PipeSpan>) = (Vec::new(), Vec::new());
        // Evenly spaced places, and the ends of the straights.
        let ends: Vec<f64> = (m.straights.iter())
            .flat_map(|r| [r.s, r.s + r.a.distance(r.b)])
            .collect();
        let mut last = 0.0;
        while most > 0.0 && m.length - last > most + EPS {
            let stand = |s: f64| {
                let (n, r) = (m.straights.iter().enumerate()).rfind(|(_, r)| r.s <= s + EPS)?;
                (s - r.s <= r.a.distance(r.b) + EPS).then(|| {
                    let ids = [i, n, m.straights.len()];
                    self.stand(ids, r.a + r.along * (s - r.s), r.along, rods)
                })?
            };
            let mut places: Vec<f64> = (0..32)
                .map(|k| last + most * (1.0 - f64::from(k) / 32.0))
                .chain((ends.iter().copied()).filter(|s| *s < last + most))
                // Two clamps need their room, and closer they hold nothing.
                .filter(|s| *s > last + 2.0 * self.d.strut)
                .collect();
            places.sort_by(|a, b| b.total_cmp(a));
            let mut found = places.into_iter().find_map(|s| Some((s, stand(s)?)));
            if found.is_none() {
                // Past the most: the first place it is held again.
                let steps = ((m.length - last) / most * 32.0) as u32;
                let mut places: Vec<f64> = (33..=steps)
                    .map(|k| last + most * f64::from(k) / 32.0)
                    .chain((ends.iter().copied()).filter(|s| *s > last + most))
                    .filter(|s| *s < m.length - EPS)
                    .collect();
                places.sort_by(f64::total_cmp);
                found = places.into_iter().find_map(|s| Some((s, stand(s)?)));
                let to = found.as_ref().map_or(m.length, |f| f.0);
                unheld.push(PipeSpan {
                    from: m.at(last).as_vec3(),
                    to: m.at(to).as_vec3(),
                    length: to - last,
                    nearest: self.nearest(m.at((last + to) / 2.0)),
                });
            }
            let Some((s, x)) = found else {
                break;
            };
            rods.push(Block::rod([x.at, x.foot], self.d.strut / 2.0, 0.0));
            out.push(x);
            last = s;
        }
        (out, unheld)
    }

    /// How far `p` is from what holds.
    fn nearest(&self, p: DVec3) -> Option<f64> {
        (self.solid.iter().zip(&self.d.obstacles))
            .filter(|(_, o)| o.holds)
            .map(|(b, _)| b.off(p))
            .min_by(f64::total_cmp)
    }

    /// The shortest support for straight `n` of run `i` at `at`.
    fn stand(
        &self,
        [i, n, straights]: [usize; 3],
        at: DVec3,
        along: DVec3,
        rods: &[Block],
    ) -> Option<Support> {
        let (radius, thick) = (self.d.runs[i].radius, self.d.strut / 2.0);
        let square = double::cos(self.d.lean.to_radians()) - EPS;
        // Its own bends run on from its straights' ends.
        let mut best: Option<(f64, Support)> = None;
        // From below first, then from above and from the sides; then the
        // shortest way to each face that looks another way.
        let ways = [3, 2, 0, 1, 4, 5].map(way).into_iter();
        let ways = (ways.filter(|u| u.dot(along).abs() < 0.5)).map(|u| (u, None));
        let faces = (self.solid.iter().enumerate()).flat_map(|(k, b)| {
            (0..6).filter_map(move |f| {
                let out = b.axes * way(f);
                let u = along * out.dot(along) - out;
                (u.length() >= square && way_of(u).is_none()).then(|| (u.normalize(), Some(k)))
            })
        });
        for (u, only) in ways.chain(faces) {
            for (k, b) in self.solid.iter().enumerate() {
                if !self.d.obstacles[k].holds || only.is_some_and(|o| o != k) {
                    continue;
                }
                let Some([t, _]) = b.hit(at, at + u * self.d.reach, 0.0) else {
                    continue;
                };
                let far = t * self.d.reach;
                let foot = at + u * far;
                let face = b.face(foot);
                if -u.dot(face) < square
                    || far <= radius
                    || best.as_ref().is_some_and(|(x, _)| *x <= far + EPS)
                {
                    continue;
                }
                let from = at + u * radius;
                let others = (self.solid.iter().enumerate())
                    .filter(|(j, _)| *j != k)
                    .map(|(_, b)| b)
                    .chain(
                        (self.laid.iter())
                            .filter(|l| l.0 != i || l.1 != n && l.1 < straights)
                            .map(|l| &l.2),
                    )
                    .chain(rods);
                // What is level with the foot beside it, but for rounding, is
                // not in its way.
                let end = foot - u * (thick + 1e-4).min(far - radius);
                if { others }.all(|o| o.hit(from, end, thick).is_none()) {
                    let x = Support {
                        at,
                        foot,
                        along,
                        face,
                    };
                    best = Some((far, x));
                }
            }
        }
        best.map(|(_, s)| s)
    }
}

/// Where a support holds a run, where it stands, the run's way there and the
/// way the face it stands on looks.
struct Support {
    at: DVec3,
    foot: DVec3,
    along: DVec3,
    face: DVec3,
}

impl Support {
    /// A clamp round the run, a rod and the plate it stands on.
    fn mesh(&self, radius: f64, strut: f64, sides: u32) -> Mesh {
        let up = (self.at - self.foot).normalize();
        let square = |half: f64, z: [f64; 2]| {
            let shape = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, y): (f64, f64)| (DVec2::new(x, y) * half).as_vec2())
                .to_vec();
            solid(
                &ShapePoints {
                    shape,
                    holes: Vec::new(),
                },
                z,
            )
        };
        let band = strut / 2.0;
        let ring = tube(DVec2::ZERO, [radius, radius + band], sides, [-strut, strut]);
        let mut m = Mesh::default();
        append(&mut m, &stood(ring, self.at, self.along, up));
        let far = self.at.distance(self.foot);
        // From within the plate, which it may lean from.
        let rod = square(strut / 2.0, [0.0, (far - radius - band / 2.0).max(band)]);
        append(&mut m, &stood(rod, self.foot, up, self.along));
        let plate = square(2.0 * strut, [0.0, band]);
        append(&mut m, &stood(plate, self.foot, self.face, self.along));
        m
    }
}

/// `m` from `at`, its z along `up` and its x as near `side` as that leaves.
fn stood(mut m: Mesh, at: DVec3, up: DVec3, side: DVec3) -> Mesh {
    let x = side.reject_from_normalized(up).normalize();
    let turn = DMat3::from_cols(x, up.cross(x), up);
    for p in &mut m.positions {
        *p = (at + turn * Vec3::from_array(*p).as_dvec3())
            .as_vec3()
            .to_array();
    }
    for n in &mut m.normals {
        *n = (turn * Vec3::from_array(*n).as_dvec3())
            .as_vec3()
            .to_array();
    }
    m
}

pub fn og_procgen_pipes(desc: Option<&[u8]>) -> Result<PipesResult, String> {
    let d: PipesDesc = wire::decode(desc, "desc")?;
    size("a support's reach", d.reach, 1e-3)?;
    size("a support's rod", d.strut, 1e-4)?;
    if !(0.0..=75.0).contains(&d.lean) {
        return Err(format!("a support leans 0 to 75 degrees, not {}", d.lean));
    }
    if !(3..=64).contains(&d.sides) {
        return Err(format!("a run has 3 to 64 sides, not {}", d.sides));
    }
    let runs = runs(&d)?;
    let ways = lay(&d, &runs, obstacles(&d)?)?;
    let solid = obstacles(&d)?;
    let laid: Vec<(usize, usize, Block)> = (runs.iter().zip(&ways).enumerate())
        .flat_map(|(i, (r, w))| {
            (filled(r, &w.0).into_iter().enumerate()).map(move |(n, b)| (i, n, b))
        })
        .collect();
    let hold = Hold {
        d: &d,
        solid: &solid,
        laid: &laid,
    };
    let mut rods = Vec::new();
    let runs = (runs.iter().zip(&ways).enumerate())
        .map(|(i, (r, (way, kept)))| {
            let m = Middle::of(way, r.bend);
            let (supports, unheld) = hold.supports(i, &m, &mut rods);
            let mut parts = vec![part("pipe", &m.mesh(r.radius, d.sides))];
            let mut held = Mesh::default();
            for s in &supports {
                append(&mut held, &s.mesh(r.radius, d.strut, d.sides));
            }
            if !held.indices.is_empty() {
                parts.push(part("support", &held));
            }
            PipeWay {
                way: way.iter().map(|p| p.as_vec3()).collect(),
                kept: *kept,
                length: m.length,
                supports: (supports.iter())
                    .map(|s| PipeSupport {
                        at: s.at.as_vec3(),
                        foot: s.foot.as_vec3(),
                        face: s.face.as_vec3(),
                    })
                    .collect(),
                unheld,
                parts,
            }
        })
        .collect();
    Ok(PipesResult { runs })
}
