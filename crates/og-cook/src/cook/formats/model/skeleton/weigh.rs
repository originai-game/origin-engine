//! Skin weights. A vertex follows the bones of its own limb and no other: the
//! trunk no arm, a hand and the head one bone, a coat's cloth the thighs under
//! it. Where a limb grows out of the trunk the skin between shares the two
//! out; where they only touch they are cut apart.
use super::solid::Solid;
use super::{Bone, Limb, Person, Rig, Surface, TRUNK};
use glam::DVec3;
use og_core::math::smoothstep01;
use std::collections::BTreeMap;

/// How much of the cloth over the legs the thighs turn; a hem bone has the
/// rest.
const FOLLOW: f64 = 0.8;
/// How far past a limb's root, over its thickness, it still grows out of the
/// trunk; further on the two only touch.
const GROWN: f64 = 1.9;
/// Where a limb is its own bones' alone, past that.
const OWN: f64 = 2.4;
/// The trunk's skin an arm pulls on, round its shoulder, over its thickness.
const PULLED: f64 = 2.4;

type Row = Vec<(u16, f64)>;

/// A drawn vertex: a source one as one part's.
#[derive(Clone)]
pub(super) struct Corner {
    pub piece: usize,
    pub source: u32,
    /// The vertex its texture coordinates are, for a closed cut.
    pub paint: u32,
    pub normal: Option<DVec3>,
    pub part: u8,
    pub joints: [u16; 4],
    pub weights: [f32; 4],
}

pub(super) struct Skin {
    pub corners: Vec<Corner>,
    /// Per piece, its triangles over `corners`.
    pub triangles: Vec<Vec<[u32; 3]>>,
}

fn step(t: f64) -> f64 {
    f64::from(smoothstep01(t.clamp(0.0, 1.0) as f32))
}

/// How far a joint's handover reaches either way.
fn half(limb: &Limb, k: usize, share: f64) -> f64 {
    let before = limb.line[k].distance(limb.line[k - 1]);
    let after = limb.line[k + 1].distance(limb.line[k]);
    (share * limb.thick).min(0.45 * before.min(after))
}

/// What a place follows: the trunk's bones, a limb's, or one bone alone.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Follows {
    Trunk,
    Limb(usize),
    Bone(usize),
}

type Shares = Vec<(Follows, f64)>;

struct Rules<'a> {
    solid: &'a Solid,
    rig: &'a Rig,
    person: Option<Clothed>,
}

/// What a person's trunk and clothes go by.
struct Clothed {
    body: Person,
    middle: f64,
    neck: f64,
    /// The first hem bone and how many there are.
    hem: (usize, usize),
    /// Half the cloth's width at the crotch.
    wide: f64,
    /// It is open in front.
    open: bool,
    /// The points under the head joint whose skin is the face's: a jaw.
    jaw: Vec<bool>,
}

impl Rules<'_> {
    fn at(&self, point: usize, p: DVec3, shares: &Shares) -> Row {
        let mut out: BTreeMap<u16, f64> = BTreeMap::new();
        for &(follows, share) in shares {
            match follows {
                Follows::Trunk => match &self.person {
                    Some(c) => c.trunk(self.solid, self.rig, point, p, share, &mut out),
                    None => self.limb(&self.rig.trunk, p, share, &mut out),
                },
                Follows::Limb(l) => self.limb(&self.rig.limbs[l], p, share, &mut out),
                Follows::Bone(b) => *out.entry(b as u16).or_default() += share,
            }
        }
        out.into_iter().filter(|w| w.1 > 1e-6).collect()
    }

    /// Whether a limb still grows out of its part at a place, not only
    /// touches what is beside it.
    fn grown(&self, limb: usize, p: DVec3) -> bool {
        let limb = &self.rig.limbs[limb];
        match (limb.root, &self.person) {
            (Some(_), _) => self.rig.given || limb.start(p) < GROWN * limb.thick,
            (None, Some(c)) => p.y > c.body.parted(),
            (None, None) => true,
        }
    }

    /// Whether two parts are one skin at a place: a limb and what it grows
    /// out of, or two limbs beside each other where they do.
    fn joined(&self, a: u8, b: u8, p: DVec3) -> bool {
        let on = |l: u8| (l != TRUNK).then(|| self.rig.limbs[usize::from(l) - 1].on);
        let grown = |l: u8| self.grown(usize::from(l) - 1, p);
        a == b
            || on(a) == Some(b) && grown(a)
            || on(b) == Some(a) && grown(b)
            || on(a).is_some() && on(a) == on(b) && grown(a) && grown(b)
    }

    /// What a place follows for sure; none where a limb joins its part, for
    /// the skin between to share out.
    fn sure(&self, p: DVec3, part: u8) -> Option<Shares> {
        let pulled = self
            .rig
            .limbs
            .iter()
            .any(|l| l.on == part && l.off_root(p).is_some_and(|d| d < PULLED * l.thick));
        if part != TRUNK {
            let l = usize::from(part) - 1;
            let limb = &self.rig.limbs[l];
            let own = match (limb.root, &self.person) {
                (None, Some(c)) => p.y < c.body.parted() - 0.07 * c.body.size,
                _ => limb.start(p) > OWN * limb.thick,
            };
            return (own && !pulled).then(|| vec![(Follows::Limb(l), 1.0)]);
        }
        if let Some(c) = &self.person {
            if p.y < c.body.parted() {
                return c.cloth(self.rig, p);
            }
            let legs = &self.rig.limbs[2..4];
            let hip = 0.5 * (legs[0].line[0].y + legs[1].line[0].y);
            if p.y < hip + 0.06 * c.body.size {
                return None;
            }
        }
        (!pulled).then(|| vec![(Follows::Trunk, 1.0)])
    }

    /// Along a limb's own bones, each handing over across its joint.
    fn limb(&self, limb: &Limb, p: DVec3, share: f64, out: &mut BTreeMap<u16, f64>) {
        let mut past = 1.0;
        let n = limb.bones.len();
        for k in 0..n {
            let next = if k + 1 < n {
                let j = limb.line[k + 1];
                let a = (j - limb.line[k]).normalize_or_zero();
                let b = (limb.line[k + 2] - j).normalize_or_zero();
                let way = (a + b).normalize_or(a);
                let last = limb.rigid && k + 2 == n;
                let h = half(limb, k + 1, if last { 0.7 } else { 1.0 });
                // A hand is one piece from the wrist on.
                let shift = if last { 1.0 } else { 0.5 };
                step((p - j).dot(way) / (2.0 * h) + shift).min(past)
            } else {
                0.0
            };
            *out.entry(limb.bones[k] as u16).or_default() += share * (past - next);
            past = next;
        }
    }
}

impl Person {
    /// Where the legs are apart for good.
    fn parted(&self) -> f64 {
        self.crotch - 0.03 * self.size
    }
}

impl Clothed {
    /// Cloth over the legs: the thighs', by the side, and the hem's. A skirt
    /// goes over from one thigh to the other evenly; what hangs between them
    /// of a coat open in front is for the cloth to share out, as its two
    /// fronts hold together only behind.
    fn cloth(&self, rig: &Rig, p: DVec3) -> Option<Shares> {
        let size = self.body.size;
        let loose = step((self.body.parted() - p.y) / (0.18 * size));
        let width = 0.03 * size + (self.wide - 0.03 * size).max(0.0) * loose;
        let left = ((p.x - self.middle) / (2.0 * width) + 0.5).clamp(0.0, 1.0);
        if self.open && left > 0.0 && left < 1.0 {
            return None;
        }
        let follow = if self.hem.1 > 0 {
            1.0 - (1.0 - FOLLOW) * loose
        } else {
            1.0
        };
        let mut out: BTreeMap<Follows, f64> = BTreeMap::new();
        out.insert(Follows::Bone(rig.limbs[2].bones[0]), follow * left);
        out.insert(Follows::Bone(rig.limbs[3].bones[0]), follow * (1.0 - left));
        if follow < 1.0 {
            let away = DVec3::new(p.x - self.middle, 0.0, p.z - rig.trunk.line[0].z);
            self.round(away, |b, w| {
                *out.entry(Follows::Bone(b)).or_default() += (1.0 - follow) * w;
            });
        }
        Some(out.into_iter().filter(|w| w.1 > 0.0).collect())
    }

    fn trunk(
        &self,
        solid: &Solid,
        rig: &Rig,
        point: usize,
        p: DVec3,
        share: f64,
        out: &mut BTreeMap<u16, f64>,
    ) {
        let size = self.body.size;
        let t = &rig.trunk;
        let mut add = |b: usize, w: f64| *out.entry(b as u16).or_default() += share * w;
        // Along the spine.
        let mut past = 1.0;
        for k in 0..6 {
            let next = if k < 5 {
                let j = t.line[k + 1];
                let gap = (t.line[k + 1].y - t.line[k].y).min(t.line[k + 2].y - t.line[k + 1].y);
                let (way, h, shift) = match k {
                    // The chin goes with the head, the nape with the neck.
                    4 => (DVec3::new(0.0, 0.9, 0.45), 0.018 * size, 0.6),
                    3 => {
                        // A collar stands on the chest.
                        let own = on_neck(self.neck, j, p);
                        let y = step((p.y - j.y) / (0.05 * size) + 0.5) * own;
                        let y = y.max(step((p.y - t.line[5].y) / (0.03 * size))).min(past);
                        // A jaw stands out as far, with the head over it or,
                        // where the mouth is hollow, in one skin with the face.
                        let high = t.line[5].y + 0.02 * size - p.y;
                        let under = p + (j - p).with_y(0.0).normalize_or_zero() * 1.5 * solid.cell;
                        let jaw = if self.jaw[point]
                            || high > 0.0 && solid.reach(under, DVec3::Y, high) >= high
                        {
                            ((1.0 - own) * past).min(past - y)
                        } else {
                            0.0
                        };
                        add(t.bones[5], jaw);
                        add(t.bones[k], past - y - jaw);
                        past = y;
                        continue;
                    }
                    _ => (DVec3::Y, 0.5 * gap, 0.5),
                };
                step((p - j).dot(way) / (2.0 * h) + shift).min(past)
            } else {
                0.0
            };
            add(t.bones[k], past - next);
            past = next;
        }
        // The collarbones take the shoulders from the chest.
        for (l, side) in [(0, 1.0), (1, -1.0)] {
            let joint = rig.limbs[l].line[0];
            let out_by = (p.x - self.middle) * side / ((joint.x - self.middle) * side).max(1e-6);
            let high = step((p.y - (joint.y - 0.09 * size)) / (0.09 * size));
            let w = 0.75 * step((out_by - 0.3) / 0.6) * high;
            let from = t.bones[3] as u16;
            let have = out.get(&from).copied().unwrap_or(0.0);
            let give = have.min(share * w);
            if give > 0.0 {
                out.insert(from, have - give);
                let collar = rig.bones[rig.limbs[l].bones[0]]
                    .parent
                    .expect("an arm hangs from its collarbone");
                *out.entry(collar as u16).or_default() += give;
            }
        }
    }

    /// Shares a place round the hips between the hem bones beside it.
    fn round(&self, out: DVec3, mut add: impl FnMut(usize, f64)) {
        let (first, n) = self.hem;
        let turn = og_core::math::double::atan2(out.x, out.z) / std::f64::consts::TAU;
        let at = (turn + 1.0).fract() * n as f64;
        let k = at.floor();
        let t = step(at - k);
        add(first + k as usize % n, 1.0 - t);
        add(first + (k as usize + 1) % n, t);
    }
}

/// How much a place beside the neck is the neck's own skin.
fn on_neck(neck: f64, joint: DVec3, p: DVec3) -> f64 {
    let off = (p - joint).with_y(0.0).length();
    1.0 - step((off - 1.15 * neck) / (0.9 * neck))
}

/// The points between the neck and the head joint that the skin leads to from
/// the face without passing the neck. A collar is as high, but its cloth leads
/// to the face only by the neck or not at all.
fn jaw(s: &Surface, rig: &Rig, label: &[u8], neck: f64, size: f64) -> Vec<bool> {
    let (low, joint) = (rig.trunk.line[4], rig.trunk.line[5]);
    let face = joint.y + 0.02 * size;
    let beside = |i: usize| {
        let p = s.points[i];
        label[i] == TRUNK && p.y > low.y && on_neck(neck, low, p) < 1.0
    };
    let mut met: Vec<bool> = (0..s.points.len())
        .map(|i| s.points[i].y > face && beside(i))
        .collect();
    let mut open: Vec<usize> = (0..met.len()).filter(|&i| met[i]).collect();
    while let Some(i) = open.pop() {
        for &j in &s.around[i] {
            let j = j as usize;
            if !met[j] && beside(j) {
                met[j] = true;
                open.push(j);
            }
        }
    }
    // Teeth and a tongue are pieces of their own, none lower than the jaw.
    let under = (0..met.len())
        .filter(|&i| met[i])
        .map(|i| s.points[i].y)
        .fold(f64::INFINITY, f64::min);
    let mut seen = met.clone();
    for first in 0..met.len() {
        if seen[first] || s.points[first].y <= under {
            continue;
        }
        seen[first] = true;
        let mut piece = vec![first];
        let mut next = 0;
        let mut apart = true;
        while let Some(&i) = piece.get(next) {
            next += 1;
            apart &= !met[i] && s.points[i].y > under && label[i] == TRUNK;
            for &j in &s.around[i] {
                if !std::mem::replace(&mut seen[j as usize], true) {
                    piece.push(j as usize);
                }
            }
        }
        if apart {
            for i in piece {
                met[i] = s.points[i].y <= face || beside(i);
            }
        }
    }
    met
}

/// Finds a person's hanging cloth and gives it its hem bones.
fn clothed(
    s: &Surface,
    rig: &mut Rig,
    body: Person,
    label: &[u8],
    hem: Option<u32>,
    notes: &mut Vec<String>,
) -> Result<Clothed, String> {
    let low = s.points.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let Person { crotch, size } = body;
    let middle = rig.trunk.line[0].x;
    // Cloth: the trunk's surface that hangs below where the legs part.
    let mut cloth: Vec<f64> = (0..s.points.len())
        .filter(|&i| label[i] == TRUNK && s.points[i].y < crotch)
        .map(|i| s.points[i].y)
        .collect();
    cloth.sort_by(f64::total_cmp);
    let mut wide: f64 = 0.03 * size;
    for (i, p) in s.points.iter().enumerate() {
        if label[i] == TRUNK && (crotch - 0.12 * size..crotch).contains(&p.y) {
            wide = wide.max((p.x - middle).abs());
        }
    }
    let bottom = cloth.get(cloth.len() / 50).copied().unwrap_or(crotch);
    let long = cloth.len() > 200 && bottom < crotch - 0.1 * size;
    // Whether its lower half meets in front, in most of a few bands.
    let half = 0.5 * (crotch + bottom);
    let meets = (0..8)
        .filter(|k| {
            let y = bottom + (half - bottom) * (f64::from(*k) + 0.5) / 8.0;
            (0..s.points.len()).any(|i| {
                let p = s.points[i];
                label[i] == TRUNK
                    && (p.y - y).abs() < (half - bottom) / 8.0
                    && (p.x - middle).abs() < 0.02 * size
                    && p.z > rig.trunk.line[0].z
            })
        })
        .count();
    let open = long && meets < 4;
    let count = hem.unwrap_or(if long { 4 } else { 0 }) as usize;
    let first = rig.bones.len();
    if count > 0 && !long {
        return Err(format!(
            "skeleton.hem: no cloth hangs below the hips at {:.2} m; remove hem, or give the cloth to the torso with parts",
            crotch - low
        ));
    }
    let hips = rig.trunk.line[0];
    for k in 0..count {
        let (sin, cos) =
            og_core::math::double::sin_cos(std::f64::consts::TAU * k as f64 / count as f64);
        let y = crotch - 0.02 * size;
        let near: Vec<DVec3> = (0..s.points.len())
            .filter(|&i| label[i] == TRUNK && (s.points[i].y - y).abs() < 0.02 * size)
            .map(|i| s.points[i])
            .collect();
        let way = DVec3::new(sin, 0.0, cos);
        let far = |c: DVec3| near.iter().map(|p| (*p - c).dot(way)).fold(0.0, f64::max);
        let from = DVec3::new(middle, y, hips.z);
        rig.bones.push(Bone {
            name: format!("hem{}", k + 1),
            parent: Some(rig.trunk.bones[0]),
            head: from + way * far(from),
            tail: None,
        });
    }
    if long {
        notes.push(format!(
            "skeleton: cloth hangs to {:.2} m: it follows the thighs{}",
            bottom - low,
            if count > 0 {
                format!(", and hem1 to hem{count} by the rest for an og.SpringBone to swing")
            } else {
                String::new()
            }
        ));
    }
    let neck_y = 0.5 * (rig.trunk.line[4].y + rig.trunk.line[5].y);
    let mut round: Vec<f64> = s
        .points
        .iter()
        .filter(|p| (p.y - neck_y).abs() < 0.012 * size)
        .map(|p| (*p - rig.trunk.line[4]).with_y(0.0).length())
        .collect();
    round.sort_by(f64::total_cmp);
    let neck = round
        .get(round.len() / 3)
        .copied()
        .unwrap_or(0.035 * size)
        .clamp(0.02 * size, 0.06 * size);
    Ok(Clothed {
        body,
        middle,
        neck,
        jaw: jaw(s, rig, label, neck, size),
        hem: (first, count),
        wide,
        open,
    })
}

pub(super) fn weigh(
    solid: &Solid,
    s: &Surface,
    rig: &mut Rig,
    label: &[u8],
    pins: &[Option<usize>],
    hem: Option<u32>,
    notes: &mut Vec<String>,
) -> Result<Skin, String> {
    let person = match rig.person {
        Some(body) => Some(clothed(s, rig, body, label, hem, notes)?),
        None if hem.is_some_and(|n| n > 0) => {
            return Err("skeleton.hem: only a person's clothes have a hem; add the bones of anything else with bones".into());
        }
        None => None,
    };
    let rules = Rules { solid, rig, person };

    let joined =
        |a: usize, b: usize| rules.joined(label[a], label[b], 0.5 * (s.points[a] + s.points[b]));
    let shares = share_out(
        s,
        (0..s.points.len())
            .map(|i| match pins[i] {
                Some(bone) => Some(vec![(Follows::Bone(bone), 1.0)]),
                None => rules.sure(s.points[i], label[i]),
            })
            .collect(),
        &joined,
        label,
    );

    // A triangle over two parts that only touch is one part's, with that
    // part's own copy of the other's corner.
    let mut own: Vec<u8> = Vec::with_capacity(s.triangles.len());
    let mut torn = vec![false; s.triangles.len()];
    for (t, tri) in s.triangles.iter().enumerate() {
        let l = tri.map(|i| label[i as usize]);
        own.push(if l[1] == l[2] { l[1] } else { l[0] });
        torn[t] = (0..3).any(|k| !joined(tri[k] as usize, tri[(k + 1) % 3] as usize));
    }
    let mut corners: Vec<Corner> = Vec::new();
    let mut triangles: Vec<Vec<[u32; 3]>> = Vec::new();
    let mut made: BTreeMap<(usize, u32, u8), u32> = BTreeMap::new();
    let mut copies: BTreeMap<(u32, u8), Row> = BTreeMap::new();
    let mut cuts = 0;
    let part_of = |t: usize, v: u32| {
        if torn[t] { own[t] } else { label[v as usize] }
    };
    for (n, piece) in s.pieces.iter().enumerate() {
        let mut list = Vec::with_capacity(piece.triangles.len());
        for (k, tri) in piece.triangles.iter().enumerate() {
            let t = piece.first + k;
            cuts += usize::from(torn[t]);
            list.push(tri.map(|source| {
                let point = piece.point[source as usize];
                let part = part_of(t, point);
                *made.entry((n, source, part)).or_insert_with(|| {
                    let row = copies.entry((point, part)).or_insert_with(|| {
                        let at = point as usize;
                        let shared = if part == label[at] {
                            shares[at].clone()
                        } else {
                            beside(s, &shares, label, at, part)
                        };
                        rules.at(at, s.points[at], &shared)
                    });
                    corners.push(corner(n, source, part, row));
                    corners.len() as u32 - 1
                })
            }));
        }
        triangles.push(list);
    }
    let mut skin = Skin { corners, triangles };
    if cuts > 0 {
        let closed = close(s, &mut skin, &made, &part_of);
        notes.push(format!(
            "skeleton: {cuts} triangles joined parts that only touch and were cut; {closed} openings closed"
        ));
    }
    Ok(skin)
}

fn alone(part: u8) -> Shares {
    let follows = if part == TRUNK {
        Follows::Trunk
    } else {
        Follows::Limb(usize::from(part) - 1)
    };
    vec![(follows, 1.0)]
}

/// What a part's copy of a vertex beside it follows: what its own there do.
fn beside(s: &Surface, shares: &[Shares], label: &[u8], at: usize, part: u8) -> Shares {
    let near: Vec<usize> = s.around[at]
        .iter()
        .map(|&j| j as usize)
        .filter(|&j| label[j] == part)
        .collect();
    if near.is_empty() {
        return alone(part);
    }
    let mut sum: BTreeMap<Follows, f64> = BTreeMap::new();
    for &j in &near {
        for &(f, w) in &shares[j] {
            *sum.entry(f).or_default() += w / near.len() as f64;
        }
    }
    sum.into_iter().collect()
}

/// Shares out the skin between places that are sure what they follow, as heat
/// spreads between held ones: no fold is steeper than its way over the
/// surface asks (Laplace's equation, by conjugate gradients).
fn share_out(
    s: &Surface,
    sure: Vec<Option<Shares>>,
    joined: &dyn Fn(usize, usize) -> bool,
    label: &[u8],
) -> Vec<Shares> {
    let open: Vec<usize> = (0..sure.len()).filter(|&i| sure[i].is_none()).collect();
    let mut index = vec![usize::MAX; sure.len()];
    for (k, &i) in open.iter().enumerate() {
        index[i] = k;
    }
    let mut links: Vec<Vec<(usize, f64)>> = vec![Vec::new(); open.len()];
    let mut total = vec![0.0; open.len()];
    let mut from: BTreeMap<Follows, Vec<f64>> = BTreeMap::new();
    let mut fed = vec![false; open.len()];
    for (k, &i) in open.iter().enumerate() {
        for &j in &s.around[i] {
            let j = j as usize;
            if !joined(i, j) {
                continue;
            }
            let w = 1.0 / s.points[i].distance(s.points[j]).max(1e-9);
            total[k] += w;
            match &sure[j] {
                None => links[k].push((index[j], w)),
                Some(shares) => {
                    fed[k] = true;
                    for &(f, share) in shares {
                        from.entry(f).or_insert_with(|| vec![0.0; open.len()])[k] += w * share;
                    }
                }
            }
        }
    }
    // A piece that nothing sure touches is its part's.
    let mut queue: Vec<usize> = (0..open.len()).filter(|&k| fed[k]).collect();
    while let Some(k) = queue.pop() {
        for &(j, _) in &links[k] {
            if !std::mem::replace(&mut fed[j], true) {
                queue.push(j);
            }
        }
    }
    let mut out: Vec<Shares> = sure.into_iter().map(Option::unwrap_or_default).collect();
    for (k, &i) in open.iter().enumerate() {
        if !fed[k] {
            out[i] = alone(label[i]);
        }
    }
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    for (follows, b) in from {
        let mut x = vec![0.0; b.len()];
        let mut r = b;
        let mut z: Vec<f64> = (0..r.len()).map(|k| r[k] / total[k].max(1e-9)).collect();
        let mut p = z.clone();
        let mut rz = dot(&r, &z);
        let goal = rz * 1e-12;
        for _ in 0..4000 {
            if rz <= goal {
                break;
            }
            let ap: Vec<f64> = (0..p.len())
                .map(|k| total[k] * p[k] - links[k].iter().map(|&(j, w)| w * p[j]).sum::<f64>())
                .collect();
            let along = rz / dot(&p, &ap);
            for k in 0..x.len() {
                x[k] += along * p[k];
                r[k] -= along * ap[k];
                z[k] = r[k] / total[k].max(1e-9);
            }
            let next = dot(&r, &z);
            for k in 0..p.len() {
                p[k] = z[k] + next / rz * p[k];
            }
            rz = next;
        }
        for (k, &i) in open.iter().enumerate() {
            if fed[k] && x[k] > 1e-5 {
                out[i].push((follows, x[k].min(1.0)));
            }
        }
    }
    out
}

fn corner(piece: usize, source: u32, part: u8, row: &Row) -> Corner {
    let kept = og_shape::mesh::Weights::from_raw(row.iter().map(|&(b, w)| (u32::from(b), w)));
    Corner {
        piece,
        source,
        paint: source,
        normal: None,
        part,
        joints: kept.bones.map(|b| b as u16),
        weights: kept.weights.map(|w| w as f32),
    }
}

/// Closes what cutting two parts apart opened, on both sides: their rims run
/// along the same line, so at rest nothing shows.
fn close(
    s: &Surface,
    skin: &mut Skin,
    made: &BTreeMap<(usize, u32, u8), u32>,
    part_of: &dyn Fn(usize, u32) -> u8,
) -> usize {
    // A side of a triangle as its part has it; the whole surface has another
    // triangle on it, that part has not.
    let mut sides: BTreeMap<(u32, u32), Vec<(u8, u8)>> = BTreeMap::new();
    for (t, tri) in s.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            sides
                .entry((a, b))
                .or_default()
                .push((part_of(t, a), part_of(t, b)));
        }
    }
    // By part: the way round each opening.
    let mut rims: BTreeMap<u8, BTreeMap<u32, u32>> = BTreeMap::new();
    for (&(a, b), ways) in &sides {
        let Some(back) = sides.get(&(b, a)) else {
            continue;
        };
        for &(pa, pb) in ways {
            if pa == pb && !back.iter().any(|&(qb, qa)| qa == pa && qb == pb) {
                rims.entry(pa).or_default().insert(b, a);
            }
        }
    }
    let mut source: BTreeMap<(u32, u8), (usize, u32)> = BTreeMap::new();
    for &(piece, v, part) in made.keys() {
        let point = s.pieces[piece].point[v as usize];
        source.entry((point, part)).or_insert((piece, v));
    }
    let mut closed = 0;
    for (part, mut next) in rims {
        while let Some(&start) = {
            // An open rim from its first vertex, then the round ones.
            let ends: std::collections::BTreeSet<u32> = next.values().copied().collect();
            next.keys()
                .find(|k| !ends.contains(k))
                .or_else(|| next.keys().next())
        } {
            let mut rim = vec![start];
            let mut at = start;
            while let Some(to) = next.remove(&at) {
                if to == start {
                    break;
                }
                rim.push(to);
                at = to;
            }
            if rim.len() < 3 {
                continue;
            }
            let points: Vec<DVec3> = rim.iter().map(|&i| s.points[i as usize]).collect();
            let normal = (0..points.len())
                .map(|k| points[k].cross(points[(k + 1) % points.len()]))
                .sum::<DVec3>()
                .normalize_or_zero();
            if normal == DVec3::ZERO {
                continue;
            }
            let across = normal.any_orthonormal_vector();
            let up = normal.cross(across);
            let flat: Vec<f64> = points
                .iter()
                .flat_map(|p| [p.dot(across), p.dot(up)])
                .collect();
            let fill = og_shape::generators::earcut::earcut(&flat, &[]);
            let Some(&(piece, _)) = source.get(&(rim[0], part)) else {
                continue;
            };
            let from: Option<Vec<u32>> = rim
                .iter()
                .map(|&i| source.get(&(i, part)).filter(|o| o.0 == piece).map(|o| o.1))
                .collect();
            let Some(from) = from else { continue };
            // One colour, the rim's middling one.
            let mut by_light: Vec<(f64, u32)> = rim
                .iter()
                .zip(&from)
                .map(|(&i, &v)| (s.colours[i as usize].element_sum(), v))
                .collect();
            by_light.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let paint = by_light[by_light.len() / 2].1;
            let first = skin.corners.len() as u32;
            for &v in &from {
                let like = skin.corners[made[&(piece, v, part)] as usize].clone();
                skin.corners.push(Corner {
                    paint,
                    normal: Some(normal),
                    ..like
                });
            }
            for t in fill.as_chunks::<3>().0 {
                let t = t.map(|i| first + i as u32);
                let [a, b, c] = t.map(|i| points[(i - first) as usize]);
                let facing = (b - a).cross(c - a).dot(normal) >= 0.0;
                skin.triangles[piece].push(if facing { t } else { [t[0], t[2], t[1]] });
            }
            closed += 1;
        }
    }
    closed
}
