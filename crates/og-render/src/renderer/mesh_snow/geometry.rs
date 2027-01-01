//! What is small and uneven (a rock, a scanned prop) carries a bed its snow
//! settled into (bed.rs, settle.rs). Everything else is draped: its upward faces, welded
//! into one surface (top.rs), are split as finely as the eye is near, and
//! carry a skirt down where that surface ends.

use super::bed::{Beds, Carried, Lies, Lying, upright};
use super::settle::{Bed, FULL};
use super::top::Top;
use super::*;
use rustc_hash::FxHashMap;
use std::collections::hash_map::Entry;
use std::sync::Arc;

pub(super) type Point = [[f32; 4]; 3];
const RADIUS: f32 = 24.0;
pub(super) const MAX_POINTS: usize = 131_072;
/// The most of them surfaces are draped with. The rest is for beds alone:
/// given what a wide ground left, they came and went as the eye walked.
const DRAPED: usize = 65536;
/// What is kept free of them, for beds that thin out as others come near.
const SPARE: usize = MAX_POINTS / 8;
/// How far a frame moves the distance beds are laid out to (m).
const BEDS_SPREAD: f32 = 0.05;
/// How finely a draped surface is split (m): at the eye, and a metre of
/// distance from it.
const SPLIT: f32 = 0.1;
const SPLIT_PER_METRE: f32 = 0.04;
/// How many times as coarsely one may be split where points run short.
const COARSEST: f32 = 3.0;
/// How far the eye goes before a surface near it is split anew (m).
const STRIDE: f32 = 0.5;
/// How far it may go before that split is done: what was draped for where it
/// stood serves until then, and thins out nearer by as far as it has gone.
const LAG: f32 = 4.0 * STRIDE;
/// How much further out a frame then lets it lie again (m).
const SPREAD: f32 = 0.02;
/// How much draping a frame does for an eye that walks, some 2 ms of it: a
/// face looked at is 1, and one split or laid is `LAID`.
const WORK: usize = 150_000;
const LAID: usize = 12;

#[derive(Default)]
pub(super) struct Shell {
    pub points: Vec<Point>,
    pub indices: Vec<u32>,
    pub casting: u32,
    pub beds: Beds,
    /// How much nearer than [`RADIUS`] beds end, there being points for no
    /// more (m).
    short: f32,
    /// Where in the world the eye last was, and whether what lies round it has
    /// yet to settle since it came there at once.
    stood: Option<Vec3>,
    arrived: bool,
    /// The surfaces draped lately, by the instance that carries them.
    draped: FxHashMap<usize, Draped>,
    /// How much draping this frame has left to do.
    work: usize,
}

/// A surface as it was draped, kept while the object and the eye stay.
struct Draped {
    whole: Draping,
    /// The same for where the eye has gone since, on its way.
    next: Option<Draping>,
    /// How far out from the eye it lies: all of `whole`'s radius once the eye
    /// has stood a while.
    reach: f32,
    /// Whether this frame drew it.
    used: bool,
}

/// What a surface is draped for.
#[derive(Clone)]
struct Lie {
    top: Arc<Top>,
    turned: glam::Mat3,
    origin: Vec3,
    amount: f32,
    /// The points it may take.
    room: usize,
}

/// Snow being draped over a surface.
struct Draping {
    lie: Lie,
    eye: Vec3,
    /// How far out from the eye it reaches for its points.
    radius: f32,
    /// How many times as coarsely it is split for them.
    coarse: f32,
    points: Vec<Point>,
    indices: Vec<u32>,
    /// The surface's own points, the middles of edges split and the feet of
    /// skirts, by where they are among `points`.
    placed: Vec<u32>,
    middles: FxHashMap<(u32, u32), u32>,
    feet: FxHashMap<u32, u32>,
    /// The next of the surface's faces, and what is left of the one before.
    face: usize,
    left: Vec<([u32; 3], u8)>,
}

/// Where the eye stands for how finely instance `k` is split: the middle of
/// its cell of a grid [`STRIDE`] wide, which lies elsewhere for each, so that
/// a walk past many splits them one after another.
fn stand(eye: Vec3, k: usize) -> Vec3 {
    let part = |by: f32| STRIDE * (k as f32 * by).fract();
    let off = Vec3::new(part(0.754_877_7), part(0.569_840_3), part(0.380_967_1));
    ((eye - off) / STRIDE).round() * STRIDE + off
}

/// How far out beds, each its distance and its points, can lie with `room`
/// for so many: to the nearest that finds none, which is as thin as nothing
/// there.
fn reach_of(beds: &mut [(f32, usize)], room: usize) -> f32 {
    beds.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut taken = 0;
    let full = beds.iter().find(|(_, points)| {
        taken += points;
        taken > room
    });
    full.map_or(RADIUS, |bed| bed.0.clamp(1.0, RADIUS))
}

impl Shell {
    pub fn build(&mut self, scene: &RenderScene, eye: Vec3, meshes: &[GpuMesh]) {
        self.points.clear();
        self.indices.clear();
        self.casting = 0;
        self.work = WORK;
        self.beds.turn();
        self.draped
            .retain(|_, d| std::mem::replace(&mut d.used, false));
        let objects = &scene.objects;
        let history = objects.previous_transforms.len() == objects.instances.len();
        let world = eye + scene.frame.origin;
        let stood = self.stood.replace(world);
        self.arrived |= stood.is_none_or(|was| was.distance(world) > LAG);
        let mut wanted = Vec::new();
        // The supporting surfaces come before detailed props. The latter use
        // their full-resolution topology, independent of LOD.
        let mut candidates = Vec::new();
        for (k, instance) in objects.instances.iter().enumerate() {
            if !instance.receive_shadows
                || instance.fx.reveal < 1.0
                || instance.fx.sightlines != 0
                || instance.sway != 0.0
                || instance.fx.worn != 0
                || objects.instance_layers.get(k).copied().unwrap_or(1) & scene.frame.camera_layers
                    == 0
                || scene.mesh_simulated(instance.mesh.index())
                || scene.mesh_foliage(instance.mesh).is_some()
                || scene.material_shader(instance.material).is_some()
            {
                continue;
            }
            let Some(m) = scene.standard_material(instance.material) else {
                continue;
            };
            if m.unlit != 0
                || m.is_transparent()
                || m.transmission > 0.0
                || m.alphaTest > 0.0
                || m.wireframe != 0
                || m.weathering <= 0.0
                || m.side != 0
            {
                continue;
            }
            let model = instance.transform;
            let mut distance = 0.0;
            let mut snow = None;
            if let Some((centre, half)) = meshes.get(instance.mesh.index()).and_then(|m| m.bounds) {
                let centre = model.transform_point3(centre);
                let span = glam::Mat3::from_mat4(model).abs() * half;
                distance = eye
                    .clamp(centre - span, centre + span)
                    .distance_squared(eye);
                if distance >= RADIUS * RADIUS {
                    continue;
                }
                if let Some(mesh) = scene.mesh(instance.mesh) {
                    let revision = scene.mesh_revisions()[instance.mesh.index()];
                    let clustered = scene.meshlet_drawable(instance.mesh, instance.material);
                    let turn = glam::Mat3::from_mat4(model);
                    let lean = upright(turn);
                    let lying = Lying {
                        instance: k,
                        mesh: (instance.mesh.index(), revision),
                        data: mesh,
                        turn,
                        lean,
                        span: 2.0 * (lean.abs() * half),
                        distance,
                        dense: clustered,
                        flat: m.flatShading != 0,
                    };
                    snow = self.beds.under(lying, &mut wanted);
                }
            }
            if let Some(snow) = snow {
                candidates.push((distance.sqrt(), k, m, snow));
            }
        }
        // One prefix for the shadow draws; a non-caster still receives snow.
        candidates.sort_by(|a, b| {
            let bed = |snow: &Carried| matches!(snow.lies, Lies::InBed(..));
            let still = |k: usize| !objects.instances[k].cast_shadows;
            let first = (still(a.1), bed(&a.3)).cmp(&(still(b.1), bed(&b.3)));
            first.then_with(|| a.0.total_cmp(&b.0))
        });
        let mut room = DRAPED;
        let mut lain = Vec::new();
        for (distance, k, m, snow) in &candidates {
            match &snow.lies {
                Lies::InBed(bed, _) => lain.push((*distance, bed.points.len())),
                Lies::OnTop(_) if snow.left <= 0.0 => {}
                Lies::OnTop(top) => {
                    let origin = objects.instances[*k].transform.w_axis.truncate();
                    let lie = Lie {
                        top: top.clone(),
                        turned: snow.turned,
                        origin,
                        amount: m.weathering.clamp(0.0, 1.0) * snow.left,
                        // A single landscape must leave room for nearby props:
                        // one that asks for more is draped less far out.
                        room: room.min(DRAPED / 2),
                    };
                    room -= self.drape(*k, lie, eye);
                }
            }
        }
        let settles = !wanted.is_empty() || self.beds.settles();
        self.end_beds(&mut lain, MAX_POINTS - (DRAPED - room));
        self.arrived &= settles;
        let beds_to = RADIUS - self.short;
        for (distance, k, m, snow) in candidates {
            let model = objects.instances[k].transform;
            let before = if history {
                objects.previous_transforms[k]
            } else {
                model
            };
            let prev = before * model.inverse();
            let Carried { lies, turned, left } = snow;
            match lies {
                Lies::InBed(bed, low) => {
                    // (It thins away over the last fifth, as a draped surface does.)
                    let fade = (5.0 * (1.0 - distance / beds_to)).clamp(0.0, 1.0);
                    if fade * left > 0.0 {
                        let place = (model.w_axis.truncate(), turned, low);
                        let amount = m.weathering.clamp(0.0, 1.0);
                        self.lay(&bed, place, prev, amount, fade * left);
                    }
                }
                Lies::OnTop(_) if left <= 0.0 => {}
                Lies::OnTop(_) => self.cover(k, prev),
            }
            if objects.instances[k].cast_shadows {
                self.casting = self.indices.len() as u32;
            }
        }
        self.beds
            .settle(wanted, scene.frame.display && !scene.frame.loading);
    }

    /// How far out beds lie, each its distance and its points, with `room` for
    /// so many: a little further or less far each frame, and at once where the
    /// eye has just arrived. Never as far as one there are no points for.
    fn end_beds(&mut self, beds: &mut [(f32, usize)], room: usize) {
        let ends = RADIUS - reach_of(beds, room - SPARE);
        if self.arrived || (ends - self.short).abs() <= BEDS_SPREAD {
            self.short = ends;
        } else {
            self.short += BEDS_SPREAD.copysign(ends - self.short);
            self.short = self.short.max(RADIUS - reach_of(beds, room));
        }
        self.beds.waiting |= self.short != ends;
    }

    /// Lays `bed` on the object it settled on.
    fn lay(
        &mut self,
        bed: &Bed,
        (origin, turned, low): (Vec3, glam::Mat3, Vec3),
        prev: glam::Mat4,
        amount: f32,
        fade: f32,
    ) {
        if self.points.len() + bed.points.len() > MAX_POINTS {
            return;
        }
        let first = self.points.len() as u32;
        for &(at, n, depth) in &bed.points {
            let p = origin + turned * (low + at);
            let n = (turned * n).normalize_or(Vec3::Y);
            self.points.push([
                p.extend(amount).to_array(),
                n.extend(depth / FULL * fade).to_array(),
                prev.transform_point3(p).extend(2.0).to_array(),
            ]);
        }
        self.indices.extend(bed.indices.iter().map(|i| first + i));
    }

    /// Drapes the surface of instance `k`, anew where it or the eye has moved,
    /// and says how many points that has.
    fn drape(&mut self, k: usize, lie: Lie, view: Vec3) -> usize {
        let eye = stand(view, k);
        let d = match self.draped.entry(k) {
            Entry::Occupied(d) if d.get().whole.serves(&lie, eye) => d.into_mut(),
            mut d => {
                // An eye that outran the draping waits for the rest of it.
                let next = match &mut d {
                    Entry::Occupied(d) => d.get_mut().next.take(),
                    Entry::Vacant(_) => None,
                };
                let next = next.filter(|next| next.serves(&lie, eye));
                let mut whole = next.unwrap_or_else(|| Draping::new(lie.clone(), eye));
                whole.go_on(&mut usize::MAX.clone());
                d.insert_entry(Draped {
                    whole,
                    next: None,
                    reach: f32::INFINITY,
                    used: true,
                })
                .into_mut()
            }
        };
        d.used = true;
        let behind = d.whole.eye.distance(eye);
        if behind == 0.0 {
            d.next = None;
        } else {
            // The further behind, the more a frame does.
            let hurry = (2.0 * behind / LAG).ceil().max(1.0) as usize;
            let mut work = self.work * hurry;
            let next = d.next.get_or_insert_with(|| Draping::new(lie.clone(), eye));
            if next.go_on(&mut work) {
                // (There may be less room by now than it was begun with.)
                let next = d.next.take().filter(|next| next.serves(&lie, eye));
                d.whole = next.unwrap_or_else(|| {
                    let mut whole = Draping::new(lie, eye);
                    whole.go_on(&mut usize::MAX.clone());
                    whole
                });
            }
            self.beds.waiting |= d.whole.eye != eye;
            self.work = work / hurry;
        }
        // Past its rim there is none: it thins out before the eye can see that.
        let gone = (d.whole.eye.distance(view) - STRIDE).max(0.0);
        let reach = (d.reach + SPREAD).min(d.whole.radius - gone);
        d.reach = reach;
        self.beds.waiting |= reach < d.whole.radius;
        d.whole.points.len()
    }

    /// Lays what instance `k` was draped with on it.
    fn cover(&mut self, k: usize, prev: glam::Mat4) {
        let Draped {
            whole: d, reach, ..
        } = &self.draped[&k];
        let first = self.points.len() as u32;
        self.points.extend_from_slice(&d.points);
        if *reach < d.radius {
            for p in &mut self.points[first as usize..] {
                p[1][3] = *reach;
            }
        }
        if prev != glam::Mat4::IDENTITY {
            for p in &mut self.points[first as usize..] {
                let was = prev.transform_point3(Vec3::from_slice(&p[2]));
                p[2][..3].copy_from_slice(&was.to_array());
            }
        }
        self.indices.extend(d.indices.iter().map(|i| first + i));
    }
}

impl Draping {
    fn new(lie: Lie, eye: Vec3) -> Self {
        Self {
            placed: vec![u32::MAX; lie.top.points.len()],
            lie,
            eye,
            radius: RADIUS,
            coarse: 1.0,
            points: Vec::new(),
            indices: Vec::new(),
            middles: FxHashMap::default(),
            feet: FxHashMap::default(),
            face: 0,
            left: Vec::new(),
        }
    }

    /// Whether it can be drawn for `lie`, seen from `eye`.
    fn serves(&self, lie: &Lie, eye: Vec3) -> bool {
        let own = &self.lie;
        Arc::ptr_eq(&own.top, &lie.top)
            && (own.origin, own.turned, own.amount) == (lie.origin, lie.turned, lie.amount)
            && self.points.len() <= lie.room
            && (self.coarse == 1.0 || own.room == lie.room)
            && self.eye.distance(eye) <= LAG.min(0.2 * self.radius)
    }

    /// Goes on for about `work`, and takes from it what that was; `true` once
    /// done. What takes more points than there is room for is split more
    /// coarsely: ending nearer, its snow would stop short beside a neighbour's.
    /// What has too many of its own reaches less far out, and in the end
    /// nowhere.
    fn go_on(&mut self, work: &mut usize) -> bool {
        while !self.drape(work) {
            if *work == 0 {
                return false;
            }
            self.points.clear();
            self.indices.clear();
            if self.radius <= 2.0 {
                break;
            }
            if self.coarse < COARSEST {
                self.coarse *= 1.5;
            } else {
                self.radius *= 0.75;
            }
            self.placed.fill(u32::MAX);
            self.middles.clear();
            self.feet.clear();
            self.left.clear();
            self.face = 0;
        }
        (self.placed, self.middles, self.feet) = Default::default();
        true
    }

    /// Drapes snow over the surface out to its radius from the eye; `false`
    /// where the `work` ran out (it is 0) or the room did.
    fn drape(&mut self, work: &mut usize) -> bool {
        let Self {
            eye,
            radius,
            coarse,
            ..
        } = *self;
        let apart = |away: f32| (SPLIT_PER_METRE * away).max(SPLIT) * coarse;
        let Lie {
            top,
            turned,
            origin,
            amount,
            room,
        } = self.lie.clone();
        let Self {
            points,
            indices,
            placed,
            middles,
            feet,
            left,
            ..
        } = self;
        let near = |corners: &[Vec3]| {
            let lo = corners.iter().copied().fold(Vec3::INFINITY, Vec3::min);
            let hi = corners.iter().copied().fold(Vec3::NEG_INFINITY, Vec3::max);
            // (As far past it as the eye may stand from `eye`, in its cell.)
            eye.clamp(lo, hi).distance(eye) < radius + STRIDE
        };
        let point = |p: Vec3, n: Vec3| -> Point {
            let away = p.distance(eye);
            [
                p.extend(amount).to_array(),
                n.extend(radius).to_array(),
                // Past a cap's 1, how far apart its points lie.
                p.extend(1.0 + apart(away).min(0.9)).to_array(),
            ]
        };
        loop {
            while let Some((face, rim)) = left.pop() {
                if *work == 0 {
                    left.push((face, rim));
                    return false;
                }
                if points.len() + 6 > room || indices.len() + 21 > room * 6 {
                    return false;
                }
                *work = work.saturating_sub(LAID);
                let at = face.map(|i| Vec3::from_slice(&points[i as usize][0]));
                if !near(&at) {
                    continue;
                }
                // Whether an edge splits follows from the edge alone, so the
                // faces on both its sides agree. One long for how near what
                // it bounds may come to the eye splits.
                let long = [0, 1, 2].map(|k| {
                    let (a, b) = (at[k], at[(k + 1) % 3]);
                    let along = b - a;
                    let long = along.length();
                    let t = ((eye - a).dot(along) / (long * long).max(1e-12)).clamp(0.0, 1.0);
                    let away = (eye.distance(a + along * t) - long).max(0.0);
                    let splits = long > apart(away);
                    if splits { long } else { 0.0 }
                });
                let edge = |k: usize| rim & (1 << (k % 3)) != 0;
                let longest = (0..3).fold(0, |a, b| if long[b] > long[a] { b } else { a });
                if long[longest] > 0.0 {
                    // The longest first, and it alone: halved all at once, the
                    // two sides of a long narrow face left ever narrower ones,
                    // and a road took so many points that its snow ended at
                    // the eye's feet, beside a meadow's that did not.
                    let [a, b, c] = [0, 1, 2].map(|k| face[(k + longest) % 3]);
                    let middle = *middles.entry((a.min(b), a.max(b))).or_insert_with(|| {
                        let [p, q] = [a, b].map(|i| points[i as usize]);
                        let of = |row: usize| Vec3::from_slice(&p[row]) + Vec3::from_slice(&q[row]);
                        points.push(point(of(0) * 0.5, of(1).normalize_or(Vec3::Y)));
                        points.len() as u32 - 1
                    });
                    let [ab, bc, ca] = [0, 1, 2].map(|k| u8::from(edge(longest + k)));
                    left.push(([a, middle, c], ab | ca << 2));
                    left.push(([middle, b, c], ab | bc << 1));
                    continue;
                }
                indices.extend(face);
                for k in (0..3).filter(|&k| edge(k)) {
                    let (a, b) = (face[k], face[(k + 1) % 3]);
                    // Tuck the skirt into its own triangle. On stacked
                    // meshes a vertical skirt would fight the next
                    // object's coplanar wall.
                    let centre = (at[0] + at[1] + at[2]) / 3.0;
                    let [c, d] = [a, b].map(|i| {
                        *feet.entry(i).or_insert_with(|| {
                            let mut foot = points[i as usize];
                            let p = Vec3::from_slice(&foot[0]);
                            let inset = (centre - p).clamp_length_max(0.001);
                            for row in [0, 2] {
                                foot[row][0] += inset.x;
                                foot[row][2] += inset.z;
                                foot[row][3] = 0.0;
                            }
                            points.push(foot);
                            points.len() as u32 - 1
                        })
                    });
                    indices.extend([a, c, d, a, d, b]);
                }
            }
            let Some((face, rim)) = top.faces.get(self.face) else {
                return true;
            };
            if *work == 0 {
                return false;
            }
            *work -= 1;
            self.face += 1;
            if !near(&face.map(|i| origin + turned * top.points[i as usize].0)) {
                continue;
            }
            let corners = face.map(|i| {
                let at = &mut placed[i as usize];
                if *at == u32::MAX {
                    let (p, n) = top.points[i as usize];
                    *at = points.len() as u32;
                    let n = (turned * n).normalize_or(Vec3::Y);
                    points.push(point(origin + turned * p, n));
                }
                *at
            });
            left.push((corners, *rim));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draped_surface_is_closed_but_for_its_skirts_feet() {
        // Two long faces over a fold, the eye close to one end of it: splits
        // of every size meet along the fold.
        let p = [
            Vec3::new(-9.0, 0.0, -9.0),
            Vec3::new(9.0, 0.5, 9.0),
            Vec3::new(12.0, 0.0, -10.0),
            Vec3::new(-8.0, -0.3, 11.0),
        ];
        let top = Arc::new(Top::weld(&[
            ([p[0], p[1], p[2]], [Vec3::Y; 3]),
            ([p[1], p[0], p[3]], [Vec3::Y; 3]),
        ]));
        let eye = Vec3::new(-7.0, 1.5, -7.5);
        let lie = |room| Lie {
            top: top.clone(),
            turned: glam::Mat3::IDENTITY,
            origin: Vec3::ZERO,
            amount: 1.0,
            room,
        };
        let mut shell = Draping::new(lie(DRAPED), eye);
        assert!(shell.go_on(&mut usize::MAX.clone()));
        // A part at a time it comes out the same.
        let mut parts = Draping::new(lie(DRAPED), eye);
        let mut frames = 1;
        while !parts.go_on(&mut 1000) {
            frames += 1;
        }
        assert!(frames > 5, "{frames}");
        assert!(parts.points == shell.points && parts.indices == shell.indices);
        let mut edges = std::collections::BTreeMap::new();
        for &[a, b, c] in shell.indices.as_chunks::<3>().0 {
            for (i, j) in [(a, b), (b, c), (c, a)] {
                *edges.entry((i.min(j), i.max(j))).or_insert(0) += 1;
            }
        }
        for ((i, j), count) in edges {
            let foot = |k: u32| shell.points[k as usize][0][3] == 0.0;
            if count == 1 {
                assert!(foot(i) || foot(j));
            } else {
                assert_eq!(count, 2);
            }
        }
        // Near the eye no edge is longer than the split.
        for &[a, b, _] in shell.indices.as_chunks::<3>().0 {
            let [a, b] = [a, b].map(|i| Vec3::from_slice(&shell.points[i as usize][0]));
            if a.distance(eye) < 1.8 {
                assert!(a.distance(b) <= SPLIT + 0.01, "{}", a.distance(b));
            }
        }
        // Too little room draws nothing.
        let mut shell = Draping::new(lie(100), eye);
        assert!(shell.go_on(&mut usize::MAX.clone()));
        assert!(shell.points.is_empty() && shell.indices.is_empty());
    }

    #[test]
    fn a_long_road_is_draped_as_far_as_the_ground_beside_it() {
        // Two faces 166 m long and 7 m wide, looked along from on them.
        let [a, b] = [-142.0, 24.0].map(|z| [-3.6, 3.6].map(|x| Vec3::new(x, 0.0, z)));
        let faces = [[a[0], b[1], a[1]], [a[0], b[0], b[1]]];
        let reach = |room| {
            let lie = Lie {
                top: Arc::new(Top::weld(&faces.map(|p| (p, [Vec3::Y; 3])))),
                turned: glam::Mat3::IDENTITY,
                origin: Vec3::ZERO,
                amount: 1.0,
                room,
            };
            let mut shell = Draping::new(lie, Vec3::new(1.5, 1.6, 4.0));
            assert!(shell.go_on(&mut usize::MAX.clone()));
            assert!(shell.points.len() <= room);
            let along = shell.points.iter().map(|p| p[0][2]);
            along.fold(f32::INFINITY, f32::min)
        };
        // With little room too: it is split more coarsely.
        for room in [DRAPED / 2, DRAPED / 8] {
            assert!(reach(room) < 4.0 - 0.9 * RADIUS, "{room}: {}", reach(room));
        }
    }

    #[test]
    fn beds_past_what_there_are_points_for_thin_out_from_the_furthest() {
        let mut beds = vec![(9.0, 500), (2.0, 400), (5.0, 300)];
        assert_eq!(reach_of(&mut beds, 1200), RADIUS);
        assert_eq!(reach_of(&mut beds, 1199), 9.0);
        assert_eq!(reach_of(&mut beds, 699), 5.0);
    }
}
