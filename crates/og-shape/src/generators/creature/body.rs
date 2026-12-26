//! A description laid out in space: the skeleton, and each limb's
//! centreline with its sections resolved along it, on both sides.

use super::blade::quills;
use super::desc::{Creature, Limb, Mass, MassKind};
use super::field::blob;
use glam::DVec3;
use og_core::rng::Rng;

/// Centreline steps per bone.
pub(super) const STEPS: usize = 8;

/// How round a centreline turns at a joint: 1 is an even curve through it.
/// A thin limb runs straight along its bones and turns near the joint; one
/// about as thick as its bones are long (a trunk) curves all along, and so
/// does one described to.
fn ease(radius: f64, bone: f64, curve: f64) -> f64 {
    (0.4 + 1.2 * radius / bone).min(1.0).max(curve)
}

/// A bone at rest. Its axes are the creature's, so its rest rotation is
/// none and a hinge reads the same in either frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    /// The description's name, with `.L` or `.R` on a mirrored limb.
    pub name: String,
    pub parent: Option<usize>,
    /// Its joint, and where it ends (m).
    pub head: DVec3,
    pub tail: DVec3,
    /// As described; a reflected one bends the same way seen from its side.
    pub hinge: DVec3,
    pub min: f64,
    pub max: f64,
    pub swing: f64,
}

/// One point of a centreline.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ring {
    /// The section's middle.
    pub at: DVec3,
    pub tangent: DVec3,
    pub side: DVec3,
    pub up: DVec3,
    /// Metres from the limb's root.
    pub arc: f64,
    pub width: f64,
    pub height: f64,
    pub coat: f64,
    pub density: f64,
    pub stand: f64,
    /// The way its coat lies, as long as the limb's lay is strong.
    pub flow: DVec3,
    /// How far its middle stands off the bones' own line, along `up`.
    pub lift: f64,
    /// How far its flesh runs into its parent's here.
    pub blend: f64,
    /// How far the flesh reaches past here, at either end of a limb, and how
    /// it closes: 0 as half an ellipsoid, 1 a paraboloid, 2 a cone.
    pub end: f64,
    pub taper: f64,
}

/// An ellipsoid placed.
#[derive(Clone, Debug)]
pub(super) struct Blob {
    pub at: DVec3,
    /// Across, through and along.
    pub axes: [DVec3; 3],
    pub radius: DVec3,
    pub mass: Mass,
    /// The bone it moves with.
    pub bone: usize,
}

/// A limb placed, on one side.
#[derive(Clone, Debug)]
pub(super) struct Strand {
    pub limb: usize,
    pub reflected: bool,
    pub part: String,
    /// The most any of its rings runs into its parent.
    pub blend: f64,
    /// Its sections' sizes over the description's.
    pub girth: f64,
    /// The bone it hangs from.
    pub parent: Option<usize>,
    pub first_bone: usize,
    pub bones: usize,
    pub rings: Vec<Ring>,
    pub blobs: Vec<Blob>,
    /// The first of each of its rows of blades' own bones.
    pub quills: Vec<Option<usize>>,
    /// The box its flesh stays in.
    pub low: DVec3,
    pub high: DVec3,
}

/// A creature laid out.
#[derive(Clone, Debug)]
pub(super) struct Body {
    pub joints: Vec<Joint>,
    pub strands: Vec<Strand>,
}

/// Monotone cubic through `(x, y)` at `at` (Fritsch and Butland 1984), level
/// at both ends so a limb runs into its round caps without a crease.
pub(super) fn along(points: &[(f64, f64)], at: f64) -> f64 {
    along_from(points, at, [false; 2])
}

/// [`along`], but running on at the ends that are `open` instead of level.
fn along_from(points: &[(f64, f64)], at: f64, open: [bool; 2]) -> f64 {
    let n = points.len();
    if at <= points[0].0 {
        return points[0].1;
    }
    if at >= points[n - 1].0 {
        return points[n - 1].1;
    }
    let k = points.partition_point(|p| p.0 <= at) - 1;
    let slope = |i: usize| (points[i + 1].1 - points[i].1) / (points[i + 1].0 - points[i].0);
    let tangent = |i: usize| {
        if i == 0 {
            return if open[0] { slope(0) } else { 0.0 };
        }
        if i == n - 1 {
            return if open[1] { slope(n - 2) } else { 0.0 };
        }
        let (a, b) = (slope(i - 1), slope(i));
        if a * b <= 0.0 {
            0.0
        } else {
            2.0 * a * b / (a + b)
        }
    };
    let (x0, y0) = points[k];
    let (x1, y1) = points[k + 1];
    let h = x1 - x0;
    let t = (at - x0) / h;
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * y0
        + (t3 - 2.0 * t2 + t) * h * tangent(k)
        + (3.0 * t2 - 2.0 * t3) * y1
        + (t3 - t2) * h * tangent(k + 1)
}

fn flip(v: DVec3) -> DVec3 {
    DVec3::new(-v.x, v.y, v.z)
}

/// How much longer the way round a bend is, at least, than the inside of its
/// flesh needs for its sections not to cross there.
const ROOM: f64 = 1.25;

/// Spreads the turn of sections `ways` faces along a line through `points`
/// where it bends too fast for how far each reaches (`reach`): sections that
/// cross would leave a ledge on the inside of the bend.
fn fan(ways: &mut [DVec3], points: &[DVec3], reach: &[f64]) {
    const ROUNDS: usize = 800;
    let step: Vec<f64> = points.windows(2).map(|p| (p[1] - p[0]).length()).collect();
    let tight = |ways: &[DVec3], i: usize| {
        (ways[i + 1] - ways[i]).length() * reach[i].max(reach[i + 1]) * ROOM > step[i]
    };
    for _ in 0..ROUNDS {
        let mut most: f64 = 0.0;
        for i in 1..ways.len() - 1 {
            if tight(ways, i - 1) || tight(ways, i) {
                let t = step[i - 1] / (step[i - 1] + step[i]).max(1e-12);
                let way = ways[i - 1].lerp(ways[i + 1], t).normalize_or(ways[i]);
                most = most.max((way - ways[i]).length());
                ways[i] = way;
            }
        }
        if most < 1e-5 {
            return;
        }
    }
}

/// The centreline through a limb's joints: straight along each bone, eased
/// round the joints, with an even frame along it.
fn centreline(limb: &Limb, root: DVec3, length: f64, girth: f64, fill: f64) -> Vec<Ring> {
    let mut knots = vec![root];
    for b in &limb.bones {
        knots.push(knots[knots.len() - 1] + b.reach * length);
    }
    let bones = limb.bones.len();
    let bone = |i: usize| knots[i + 1] - knots[i];
    let heading = |i: usize| {
        if i == 0 {
            return bone(0).normalize();
        }
        if i == bones {
            return bone(bones - 1).normalize();
        }
        let (a, b) = (bone(i - 1), bone(i));
        (a.normalize() * b.length() + b.normalize() * a.length()).normalize_or(b.normalize())
    };
    let channel = |f: fn(&super::desc::Section) -> f64| -> Vec<(f64, f64)> {
        limb.sections.iter().map(|s| (s.at, f(s))).collect()
    };
    let width = channel(|s| s.width);
    let height = channel(|s| s.height);
    let open = limb.ends.map(|e| e > 0.0);
    let mut points: Vec<DVec3> = Vec::with_capacity(bones * STEPS + 1);
    let mut ways: Vec<DVec3> = Vec::with_capacity(bones * STEPS + 1);
    for k in 0..=bones * STEPS {
        let i = (k / STEPS).min(bones - 1);
        let t = (k - i * STEPS) as f64 / STEPS as f64;
        let l = bone(i).length();
        let round = |i: usize| {
            let r = 0.5 * (along(&width, i as f64) + along(&height, i as f64)) * girth;
            heading(i) * l * ease(r, l, limb.curve)
        };
        let (m0, m1) = (round(i), round(i + 1));
        let (t2, t3) = (t * t, t * t * t);
        let at = knots[i] * (2.0 * t3 - 3.0 * t2 + 1.0)
            + m0 * (t3 - 2.0 * t2 + t)
            + knots[i + 1] * (3.0 * t2 - 2.0 * t3)
            + m1 * (t3 - t2);
        let tangent = (knots[i] * (6.0 * t2 - 6.0 * t)
            + m0 * (3.0 * t2 - 4.0 * t + 1.0)
            + knots[i + 1] * (6.0 * t - 6.0 * t2)
            + m1 * (3.0 * t2 - 2.0 * t))
            .normalize_or(bone(i).normalize());
        points.push(at);
        ways.push(tangent);
    }
    // Sections run on evenly by the metre: by the bone, a short one after a
    // long one would crease the flesh at their joint.
    let mut arcs = vec![0.0];
    for p in points.windows(2) {
        arcs.push(arcs[arcs.len() - 1] + (p[1] - p[0]).length());
    }
    let metres = |at: f64| {
        let x = at * STEPS as f64;
        let k = (x as usize).min(arcs.len() - 2);
        arcs[k] + (arcs[k + 1] - arcs[k]) * (x - k as f64)
    };
    let channel = |f: fn(&super::desc::Section) -> f64| -> Vec<(f64, f64)> {
        limb.sections.iter().map(|s| (metres(s.at), f(s))).collect()
    };
    let width = channel(|s| s.width);
    let height = channel(|s| s.height);
    let lift = channel(|s| s.lift);
    let coat = channel(|s| s.coat);
    let density = channel(|s| s.density);
    let stand = channel(|s| s.stand);
    if limb.curve > 0.0 {
        let reach = |k: usize| {
            let u = arcs[k];
            along_from(&width, u, open).max(along_from(&height, u, open)) * girth
        };
        fan(
            &mut ways,
            &points,
            &(0..points.len()).map(reach).collect::<Vec<_>>(),
        );
    }
    let mut rings: Vec<Ring> = Vec::with_capacity(points.len());
    for (k, (&at, &tangent)) in points.iter().zip(&ways).enumerate() {
        let side = limb.side.normalize();
        let side =
            (side - tangent * side.dot(tangent)).normalize_or(tangent.any_orthonormal_vector());
        let up = tangent.cross(side);
        let u = arcs[k];
        rings.push(Ring {
            at: at + up * along_from(&lift, u, open) * girth,
            tangent,
            side,
            up,
            arc: u,
            width: along_from(&width, u, open) * girth,
            height: along_from(&height, u, open) * girth,
            coat: along(&coat, u) * girth,
            density: along(&density, u),
            stand: along(&stand, u),
            flow: DVec3::ZERO,
            lift: along_from(&lift, u, open) * girth,
            blend: 0.0,
            end: 0.0,
            taper: 0.0,
        });
    }
    let arc = arcs[arcs.len() - 1];
    for r in &mut rings {
        // Hair laid towards the tip closes to a point there; laid the other
        // way it stands out evenly.
        let left = ((arc - r.arc) / (3.0 * r.coat).max(1e-9)).min(1.0);
        let closed = 1.0 - (1.0 - left) * (1.0 - left) * limb.lay.max(0.0);
        let grown = r.coat * fill * closed;
        r.width += grown;
        r.height += grown;
    }
    let last = bones * STEPS;
    for (k, next, end) in [(0, 1, limb.ends[0]), (last, last - 1, limb.ends[1])] {
        let step = (rings[next].arc - rings[k].arc).abs();
        let wide = |r: &Ring| r.width + r.height;
        let slope = (wide(&rings[next]) - wide(&rings[k])) / step;
        let r = &mut rings[k];
        (r.end, r.taper) = if end > 0.0 {
            let end = end * girth;
            (end, (2.0 * end * slope / wide(r)).clamp(0.0, 2.0))
        } else {
            ((r.width * r.height).sqrt(), 0.0)
        };
    }
    rings
}

/// How far a limb runs into its parent at each ring: all its blend while its
/// middle is inside the parent's flesh, none once its own flesh stands clear,
/// and none again after, so two limbs side by side stay two.
fn sink(strand: &mut Strand, parent: &Strand) {
    let mut most = strand.blend;
    for r in &mut strand.rings {
        let deep = parent
            .blobs
            .iter()
            .filter(|b| b.mass.kind == MassKind::Flesh && b.mass.part == parent.part)
            .map(|b| blob(b, r.at))
            .fold(parent.hit(r.at).distance, f64::min);
        let room = 0.5 * (r.width + r.height) + strand.blend;
        let t = (deep / room.max(1e-9)).clamp(0.0, 1.0);
        most = most.min(strand.blend * (1.0 - t * t * (3.0 - 2.0 * t)));
        r.blend = most;
    }
}

/// Lays a limb's coat: along the limb, but the way its parent's lies (`over`)
/// as far as it is sunk in it, so a trunk's coat runs on over a shoulder and
/// turns down the leg instead of parting round it.
fn comb(strand: &mut Strand, lay: f64, over: DVec3) {
    for r in &mut strand.rings {
        let sunk = if strand.blend > 0.0 {
            r.blend / strand.blend
        } else {
            0.0
        };
        r.flow = (r.tangent * lay).lerp(over, sunk);
    }
}

impl Strand {
    /// The ring at `at` bones along.
    pub fn ring(&self, at: f64) -> Ring {
        let x = (at * STEPS as f64).clamp(0.0, (self.rings.len() - 1) as f64);
        let k = (x as usize).min(self.rings.len() - 2);
        self.between(k, x - k as f64)
    }

    pub fn between(&self, k: usize, t: f64) -> Ring {
        let (a, b) = (&self.rings[k], &self.rings[k + 1]);
        let mix = |x: f64, y: f64| x + (y - x) * t;
        Ring {
            at: a.at.lerp(b.at, t),
            tangent: a.tangent.lerp(b.tangent, t).normalize_or(a.tangent),
            side: a.side.lerp(b.side, t).normalize_or(a.side),
            up: a.up.lerp(b.up, t).normalize_or(a.up),
            arc: mix(a.arc, b.arc),
            width: mix(a.width, b.width),
            height: mix(a.height, b.height),
            coat: mix(a.coat, b.coat),
            density: mix(a.density, b.density),
            stand: mix(a.stand, b.stand),
            flow: a.flow.lerp(b.flow, t),
            lift: mix(a.lift, b.lift),
            blend: mix(a.blend, b.blend),
            end: if t < 0.5 { a.end } else { b.end },
            taper: if t < 0.5 { a.taper } else { b.taper },
        }
    }

    fn reflect(&mut self) {
        self.reflected = true;
        for r in &mut self.rings {
            for v in [
                &mut r.at,
                &mut r.tangent,
                &mut r.side,
                &mut r.up,
                &mut r.flow,
            ] {
                *v = flip(*v);
            }
        }
        for b in &mut self.blobs {
            b.at = flip(b.at);
            b.axes = b.axes.map(flip);
        }
    }

    fn bound(&mut self) {
        self.low = DVec3::splat(f64::INFINITY);
        self.high = DVec3::splat(f64::NEG_INFINITY);
        for r in &self.rings {
            let e = DVec3::splat(r.width.max(r.height).max(r.end));
            self.low = self.low.min(r.at - e);
            self.high = self.high.max(r.at + e);
        }
        for b in self.blobs.iter().filter(|b| b.mass.part == self.part) {
            let e = DVec3::splat(b.radius.max_element());
            self.low = self.low.min(b.at - e);
            self.high = self.high.max(b.at + e);
        }
    }
}

/// The strand a joint is a bone of.
fn holder(strands: &[Strand], joint: usize) -> &Strand {
    let after = strands.partition_point(|s| s.first_bone <= joint);
    &strands[after - 1]
}

impl Body {
    /// Whether every leg reaches the level its lowest foot stands on; the
    /// reason names one that hangs over it however straight it is.
    pub fn stands(&self, c: &Creature) -> Result<(), String> {
        let legs = self
            .strands
            .iter()
            .filter(|s| c.limbs[s.limb].foot && !s.reflected);
        // Its first joint's height, how far its bones reach under that, and
        // its foot's.
        let legs: Vec<_> = legs
            .map(|s| {
                let bones = &self.joints[s.first_bone..s.first_bone + s.bones];
                let (foot, turning) = bones.split_last().expect("a leg has bones");
                let long = |j: &Joint| (j.tail - j.head).length();
                let middle = 0.5 * (foot.head.y + foot.tail.y);
                let low = middle - s.ring(s.bones as f64 - 0.5).height;
                let reach = turning.iter().map(long).sum::<f64>() + foot.head.y - low;
                (&c.limbs[s.limb].name, bones[0].head.y, reach, low)
            })
            .collect();
        let Some(lowest) = legs.iter().min_by(|a, b| a.3.total_cmp(&b.3)) else {
            return Ok(());
        };
        for (name, hip, reach, _) in &legs {
            let over = hip - lowest.3;
            if over > *reach {
                return Err(format!(
                    "limb '{name}' cannot stand beside '{}': it hangs from {over:.3} m over the ground there and reaches {reach:.3} m down",
                    lowest.0
                ));
            }
        }
        Ok(())
    }

    /// Moves everything by `d`.
    pub fn shift(&mut self, d: DVec3) {
        for j in &mut self.joints {
            j.head += d;
            j.tail += d;
        }
        for s in &mut self.strands {
            s.rings.iter_mut().for_each(|r| r.at += d);
            s.blobs.iter_mut().for_each(|b| b.at += d);
            s.low += d;
            s.high += d;
        }
    }

    /// Lays `c` (checked) out, its trunk's root at the origin.
    pub fn of(c: &Creature) -> Body {
        let mut joints: Vec<Joint> = Vec::new();
        let mut strands: Vec<Strand> = Vec::new();
        // The left (or only) joint of a described bone, and its right one.
        let mut found: Vec<(&str, usize, Option<usize>)> = Vec::new();
        let rng = Rng::new(c.seed);
        for (i, l) in c.limbs.iter().enumerate() {
            let mut own = rng.fork(&l.name);
            let mut stray = || 1.0 + own.range(-c.variation, c.variation);
            let length = l.length * stray() * c.scale;
            let girth = l.girth * stray() * c.scale;
            let parent = found.iter().find(|f| f.0 == l.parent).copied();
            let mirrored = l.mirror || parent.is_some_and(|p| p.2.is_some());
            let (root, over) = parent.map_or((DVec3::ZERO, DVec3::ZERO), |(_, p, _)| {
                // On the parent's own line, which rounds its joints.
                let on: &Strand = holder(&strands, p);
                let r = on.ring((p - on.first_bone) as f64 + l.along);
                (r.at - r.up * r.lift + l.offset * c.scale, r.flow)
            });
            let first = joints.len();
            let rings = centreline(l, root, length, girth, c.fill);
            let mut strand = Strand {
                limb: i,
                reflected: false,
                part: l.part.clone(),
                blend: l.blend * girth,
                girth,
                parent: parent.map(|p| p.1),
                first_bone: first,
                bones: l.bones.len(),
                rings,
                blobs: Vec::new(),
                quills: Vec::new(),
                low: DVec3::ZERO,
                high: DVec3::ZERO,
            };
            for m in &l.masses {
                let r = strand.ring(m.at);
                let o = m.offset * girth;
                // Coated flesh and the hollows in it fill out with the limb;
                // another part keeps its size.
                let part = if m.part.is_empty() { &l.part } else { &m.part };
                let grown = if *part == l.part {
                    r.coat * c.fill
                } else {
                    0.0
                };
                strand.blobs.push(Blob {
                    at: r.at + r.side * o.x + r.up * o.y + r.tangent * o.z,
                    axes: [r.side, r.up, r.tangent],
                    radius: m.radius * girth + DVec3::splat(grown),
                    mass: Mass {
                        blend: m.blend * girth,
                        part: part.clone(),
                        ..m.clone()
                    },
                    bone: first + (m.at as usize).min(l.bones.len() - 1),
                });
            }
            if let Some((_, p, _)) = parent {
                sink(&mut strand, holder(&strands, p));
            }
            comb(&mut strand, l.lay, over);
            let mut head = root;
            for (k, b) in l.bones.iter().enumerate() {
                let tail = head + b.reach * length;
                joints.push(Joint {
                    name: if mirrored {
                        format!("{}.L", b.name)
                    } else {
                        b.name.clone()
                    },
                    parent: if k == 0 {
                        parent.map(|p| p.1)
                    } else {
                        Some(first + k - 1)
                    },
                    head,
                    tail,
                    hinge: b.hinge.normalize(),
                    min: b.min,
                    max: b.max,
                    swing: b.swing,
                });
                head = tail;
            }
            let right = mirrored.then_some(joints.len());
            if let Some(right) = right {
                let mut twin = strand.clone();
                twin.reflect();
                twin.first_bone = right;
                twin.parent = parent.map(|p| p.2.unwrap_or(p.1));
                for b in &mut twin.blobs {
                    b.bone += right - first;
                }
                for k in 0..l.bones.len() {
                    let j = joints[first + k].clone();
                    joints.push(Joint {
                        name: format!("{}.R", l.bones[k].name),
                        parent: if k == 0 {
                            parent.map(|p| p.2.unwrap_or(p.1))
                        } else {
                            Some(right + k - 1)
                        },
                        head: flip(j.head),
                        tail: flip(j.tail),
                        // A turn is reflected by reflecting its axis and
                        // turning the other way.
                        hinge: -flip(j.hinge),
                        ..j
                    });
                }
                strand.bound();
                twin.bound();
                strands.push(strand);
                strands.push(twin);
            } else {
                strand.bound();
                strands.push(strand);
            }
            for (k, b) in l.bones.iter().enumerate() {
                found.push((&b.name, first + k, right.map(|r| r + k)));
            }
        }
        // The blades' own bones, after every limb's.
        for i in 0..strands.len() {
            let l = &c.limbs[strands[i].limb];
            let sides = strands.iter().filter(|s| s.limb == strands[i].limb).count();
            let side = match (sides, strands[i].reflected) {
                (1, _) => "",
                (_, false) => ".L",
                (_, true) => ".R",
            };
            for row in &l.blades {
                let first = (!row.bones.is_empty()).then_some(joints.len());
                if first.is_some() {
                    joints.extend(quills(&strands[i], row, side));
                }
                strands[i].quills.push(first);
            }
        }
        Body { joints, strands }
    }
}
