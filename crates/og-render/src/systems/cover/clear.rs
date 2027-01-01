//! What clears a terrain of its cover, as the placement kernel (og-cover)
//! reads it in the terrain's cover frame (`cover/ground.rs`): the scene's
//! clearings (og.CoverClearing) as the kernel's boxes, every one, and its
//! waters as one raster of their resting levels with an endless sea's
//! level beside it. The copies' placement, the blades and the cover field
//! read the same [`Clear`], so each keeps out of the same water and the
//! same clearings.
//!
//! **The water raster.** Over the waters' bounds on the terrain, texels as
//! wide as the terrain's cells (twice as wide while it, or all the ground
//! of a terrain with a halo, would pass [`MAX_TEXELS`]), one texel of dry border round it. A texel holds the
//! highest resting level of any surface over its square (sampled at its
//! corners, the middles of its sides and its centre), then the highest of
//! its eight neighbours': a surface reaches a texel past its own, and the
//! ground's height, which the kernel compares the level with, draws the
//! shore. The dry texels within [`REACH`] of those take the nearest one's
//! level, [`FALL`] lower for each metre from it and marked as beside the
//! water: a bank's plants stand by their height over a brook as by a sea.
//! A river is its course's level at each point (its slope
//! followed), a lake its outline's, a pond or a bounded sea its plane; the
//! water running in a river, an og.WaterSurface's moving heights and a
//! sea's waves are not read, so a cover is placed once.
//!
//! **Standing trees.** What an instance set stands on the terrain (a
//! file.scatter's wood) follows no rule, so its trees' crowns are drawn
//! into a raster of the sky they shut, [`SHADE`] metres a texel: the shade
//! the covers grow by. So is how near its roads run ([`Terrain::roads`]).
//!
//! [`Terrain::roads`]: crate::Terrain::roads
//!
//! [`of`] builds a terrain's when its waters, clearings, trees, roads or
//! place change and keeps the last few, so every reader in a frame shares one build.

use super::canopy::Trees;
use super::ground::CoverFrame;
use super::shade::{Changes, Shade, Sheet};
use crate::terrain_tiles::TerrainLayout;
use glam::{Mat4, Vec2, Vec3};
use og_cover::fixed::UNITS;
use og_cover::raster::{FORMAT_BYTE, FORMAT_HEIGHT, Raster, height_of};
use og_cover::rules::{BESIDE, Box, DRY, Laid, ROAD_REACH, Water, nearness};
use std::sync::{Arc, Mutex};

/// The most texels a terrain's water raster holds.
pub(crate) const MAX_TEXELS: u64 = 512 * 512;

/// How far beside a water its level is told (m), and how much lower each
/// metre from it counts: past it the ground has no water, 3 m above it by
/// then at least, so the bands a bank grows in run out before it ends.
const REACH: f32 = 24.0;
const FALL: f32 = 0.125;

/// A texel of the standing trees' raster and of the roads' (m): a bush under
/// a crown's edge knows it, a kilometre of either takes a quarter of a
/// megabyte.
const SHADE: f32 = 2.0;

/// What clears one terrain of its cover, in its cover frame.
#[derive(Debug, PartialEq)]
pub(crate) struct Clear {
    pub clearings: Vec<Box>,
    pub water: Water,
    pub road: Laid,
    /// A digest of those: a cover placed by them keys its chunks by it.
    pub key: u64,
    /// The sky its trees shut, how thick what each species of them shed
    /// lies, and what of either changed: a cover that reads one places again
    /// only what grows there (`cover/edits.rs`).
    pub standing: Laid,
    pub fallen: Vec<Laid>,
    pub shade: Changes,
}

/// A box of the terrain's space (`to_box` maps it to the box's frame,
/// centred at its origin, `half` its half extents there) as the kernel's.
pub(crate) fn box_of(to_box: Mat4, half: Vec3, frame: &CoverFrame) -> Box {
    let from = to_box.inverse();
    let centre = from.transform_point3(Vec3::ZERO);
    let axis = from.transform_vector3(Vec3::X);
    let along = Vec2::new(axis.x, axis.z);
    let turn = along.normalize_or(Vec2::X);
    let scale = Vec3::new(
        along.length(),
        from.transform_vector3(Vec3::Y).length(),
        from.transform_vector3(Vec3::Z).length(),
    );
    let [x, z] = frame.units(Vec2::new(centre.x, centre.z));
    let units = |v: f32| (v * UNITS as f32).clamp(0.0, (1 << 30) as f32) as i32;
    Box {
        centre: [x, height_of(centre.y), z],
        turn: [(turn.x * 32767.0) as i32, (turn.y * 32767.0) as i32],
        half: [
            units(half.x * scale.x),
            height_of((half.y * scale.y).min(1e6)),
            units(half.z * scale.z),
        ],
    }
}

/// What a terrain's [`Clear`] is built from: compared, not hashed, so a
/// change anywhere builds it again.
#[derive(Clone, Debug, PartialEq)]
struct Inputs {
    /// The terrain's space to the frame's and how it is laid out.
    model: Mat4,
    layout: TerrainLayout,
    /// Each water's place and form (its moving parts left out).
    waters: Vec<(Mat4, RestingWater)>,
    clearings: Vec<crate::ScatterClearing>,
    roads: Arc<[crate::TerrainRoad]>,
}

impl Inputs {
    /// How far past the terrain's edges its halo's ground is laid (m).
    fn past(&self) -> Vec2 {
        self.layout.cell() * self.layout.halo as f32 + SHADE
    }

    /// Those of `trees` whose crowns may reach its ground.
    fn near(&self, trees: &[Trees]) -> Vec<Trees> {
        let to_terrain = self.model.inverse();
        let edge = self.layout.size * 0.5 + self.past();
        let over = |t: &&Trees| {
            let place = to_terrain * t.transform;
            let (lo, hi) = (t.stood.lo, t.stood.hi);
            let at = place.transform_point3((lo + hi) * 0.5);
            let half = (hi - lo) * 0.5;
            let reach = place.x_axis.abs() * half.x
                + place.y_axis.abs() * half.y
                + place.z_axis.abs() * half.z;
            // A crown's litter lies past its radius (`Shade`).
            let wide = super::shade::REACH * reach;
            at.x.abs() < edge.x + wide.x && at.z.abs() < edge.y + wide.z
        };
        trees.iter().filter(over).cloned().collect()
    }
}

/// Only the shape that sets the resting level, never waves or seabed data.
#[derive(Clone, Debug)]
enum RestingWater {
    Plane(Option<Vec2>),
    Mesh(Arc<og_env::WaterMesh>),
    River(Arc<og_env::river::River>),
}

impl PartialEq for RestingWater {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Plane(a), Self::Plane(b)) => a == b,
            (Self::Mesh(a), Self::Mesh(b)) => Arc::ptr_eq(a, b) || a == b,
            (Self::River(a), Self::River(b)) => Arc::ptr_eq(a, b) || a.same_course(b),
            _ => false,
        }
    }
}

/// The builds kept beside one for each of the scene's terrains: a frame's
/// readers of each share one.
const KEPT: usize = 8;
static BUILT: Mutex<Vec<Built>> = Mutex::new(Vec::new());

struct Built {
    inputs: Inputs,
    /// The frame's trees it was last asked for under, and those near it.
    trees: Arc<[Trees]>,
    near: Vec<Trees>,
    shade: Shade,
    clear: Arc<Clear>,
}

/// What clears `terrain` laid out
/// as `layout` in `scene`, its halo's ground too, under `trees`.
pub(crate) fn of(
    scene: &crate::RenderScene,
    terrain: &crate::Terrain,
    layout: &TerrainLayout,
    trees: &Arc<[Trees]>,
) -> Arc<Clear> {
    let model = terrain.transform;
    let inputs = Inputs {
        model,
        layout: *layout,
        waters: scene
            .world
            .water
            .iter()
            .map(|w| {
                (
                    w.transform,
                    match &w.form {
                        crate::WaterForm::Sea(s) => {
                            RestingWater::Plane((!s.endless).then_some(s.size))
                        }
                        crate::WaterForm::Lake(l) => match &l.outline {
                            crate::LakeOutline::Rect(s) => RestingWater::Plane(Some(*s)),
                            crate::LakeOutline::Mesh { field, .. } => {
                                RestingWater::Mesh(field.clone())
                            }
                        },
                        crate::WaterForm::River(r) => RestingWater::River(r.course.clone()),
                    },
                )
            })
            .collect(),
        clearings: scene.world.scatter_clearings.clone(),
        roads: terrain.roads.clone(),
    };
    let mut built = BUILT.lock().unwrap_or_else(|e| e.into_inner());
    let kept = KEPT + scene.world.terrains.len();
    let (at, near) = match built.iter().position(|b| b.inputs == inputs) {
        Some(i) if Arc::ptr_eq(&built[i].trees, trees) => (Some(i), None),
        at => (at, Some(inputs.near(trees))),
    };
    let next = match (at, near) {
        // Its trees are the last frame's, or one far off came or went.
        (Some(i), near) if near.as_ref().is_none_or(|n| *n == built[i].near) => {
            let mut hit = built.remove(i);
            hit.trees = trees.clone();
            hit
        }
        // Trees come and go over water and roads that stay.
        (Some(i), near) => built.remove(i).under(trees, near.unwrap_or_default()),
        (None, near) => {
            let near = near.unwrap_or_default();
            // What fell keeps lying as the wind lay when it was first seen.
            let drift = built.last().map_or_else(|| drift(scene), |b| b.shade.drift);
            let mut new = build(inputs, trees, near, drift);
            // A frame's origin or its water moved: the shade may be the same.
            let laid =
                |b: &&Built| b.shade.laid == new.shade.laid && b.shade.fallen == new.shade.fallen;
            if let Some(was) = built.iter().rev().find(laid).or(built.last()) {
                new.shade.follow(&was.shade);
                new.clear = new.shaded();
            }
            if built.len() >= kept {
                let over = built.len() + 1 - kept;
                built.drain(..over);
            }
            new
        }
    };
    let clear = next.clear.clone();
    built.push(next);
    clear
}

impl Built {
    /// It with `near` for its trees, of the frame's `trees`.
    fn under(mut self, trees: &Arc<[Trees]>, near: Vec<Trees>) -> Built {
        (self.shade).change(self.inputs.model.inverse(), &self.near, &near);
        (self.trees, self.near) = (trees.clone(), near);
        self.clear = self.shaded();
        self
    }

    /// What clears it, under its shade as it is now.
    fn shaded(&self) -> Arc<Clear> {
        let Clear {
            clearings,
            water,
            road,
            key,
            ..
        } = &*self.clear;
        Arc::new(Clear {
            clearings: clearings.clone(),
            water: water.clone(),
            road: road.clone(),
            key: *key,
            standing: self.shade.laid.clone(),
            fallen: self.shade.fallen.clone(),
            shade: self.shade.changes.clone(),
        })
    }
}

/// Which way and how far the wind carries what a tree sheds, in its crown's
/// radii (the frame's x and z).
fn drift(scene: &crate::RenderScene) -> Vec2 {
    let Some(w) = scene.atmosphere.wind else {
        return Vec2::ZERO;
    };
    let air = w.strength / crate::Wind::LEAN_PER_MPS;
    let along = Vec2::new(w.direction.x, w.direction.z);
    along.normalize_or_zero() * (0.16 * air).clamp(0.0, super::shade::DRIFT)
}

fn build(i: Inputs, trees: &Arc<[Trees]>, near: Vec<Trees>, drift: Vec2) -> Built {
    let frame = CoverFrame::of(&i.layout);
    let clearings: Vec<Box> = i
        .clearings
        .iter()
        .filter_map(|c| c.local())
        .map(|(m, half)| box_of(m * i.model, half, &frame))
        .collect();
    let water = water(&i);
    let road = road(&i);
    let mut h = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(&format!("{clearings:?}"), &mut h);
    std::hash::Hash::hash(&water.sea, &mut h);
    std::hash::Hash::hash(&*water.levels, &mut h);
    std::hash::Hash::hash(bytemuck::bytes_of(&water.raster), &mut h);
    std::hash::Hash::hash(&*road.shares, &mut h);
    std::hash::Hash::hash(bytemuck::bytes_of(&road.raster), &mut h);
    let clear = Clear {
        clearings,
        water,
        road,
        key: std::hash::Hasher::finish(&h),
        standing: Laid::default(),
        fallen: Vec::new(),
        shade: Changes::default(),
    };
    let bare = Built {
        shade: Shade::new(sheet(&i).unwrap_or_default(), drift),
        inputs: i,
        trees: trees.clone(),
        near: Vec::new(),
        clear: Arc::new(clear),
    };
    bare.under(trees, near)
}

/// Where the shade of the terrain's trees is laid: over all of its ground
/// and its halo, so its texels stay where they are as trees come and go.
fn sheet(i: &Inputs) -> Option<Sheet> {
    let grid = Shares::over(i, Vec2::MIN, Vec2::MAX)?;
    Some(Sheet {
        raster: grid.raster(),
        step: grid.step,
        from: grid.first.as_vec2() * grid.step - grid.into - i.layout.size * 0.5,
    })
}

/// How near the terrain's roads run.
fn road(i: &Inputs) -> Laid {
    let half = i.layout.size * 0.5;
    let reach = |r: &crate::TerrainRoad| r.width * 0.5 + ROAD_REACH[1];
    let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
    for r in i.roads.iter() {
        for p in r.line.iter() {
            lo = lo.min(*p + half - reach(r));
            hi = hi.max(*p + half + reach(r));
        }
    }
    let Some(grid) = Shares::over(i, lo, hi) else {
        return Laid::default();
    };
    let n = grid.n;
    let mut near = vec![0.0f32; (n.x * n.y) as usize];
    for r in i.roads.iter() {
        for s in r.line.windows(2) {
            let [a, b] = [grid.texel(s[0] + half), grid.texel(s[1] + half)];
            let wide = Vec2::splat(reach(r) / grid.step);
            let from = (a.min(b) - wide).ceil().max(Vec2::ONE);
            let to = (a.max(b) + wide).floor().min(n.as_vec2() - 2.0);
            if from.x > to.x || from.y > to.y {
                continue;
            }
            let (from, to) = (from.as_uvec2(), to.as_uvec2());
            for row in from.y..=to.y {
                for c in from.x..=to.x {
                    let p = Vec2::new(c as f32, row as f32);
                    let along =
                        ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
                    let past = p.distance(a.lerp(b, along)) * grid.step - r.width * 0.5;
                    let at = &mut near[(row * n.x + c) as usize];
                    *at = at.max(nearness(past));
                }
            }
        }
    }
    grid.laid(near.into_iter())
}

/// The texels a share is laid on: the world's grid of `step` squares, as the
/// water's, with a rim of nothing round what it holds.
struct Shares {
    step: f32,
    n: glam::UVec2,
    first: glam::IVec2,
    square: [i32; 2],
    into: Vec2,
}

impl Shares {
    /// Over what lies in `lo`..`hi` (metres from the terrain's -x, -z
    /// corner) of the ground and its halo; `None`: nothing does.
    fn over(i: &Inputs, lo: Vec2, hi: Vec2) -> Option<Shares> {
        let size = i.layout.size;
        let past = i.past();
        let (lo, hi) = (lo.max(-past), hi.min(size + past));
        if !(lo.x < hi.x && lo.y < hi.y) {
            return None;
        }
        let mut step = SHADE;
        let whole = size + 2.0 * past;
        while f64::from(whole.x / step) * f64::from(whole.y / step) > (4 * MAX_TEXELS) as f64 {
            step *= 2.0;
        }
        let (square, into) = CoverFrame::of(&i.layout).grid(Vec2::splat(step));
        let first = ((lo + into) / step).floor().as_ivec2() - 1;
        let last = ((hi + into) / step).floor().as_ivec2() + 1;
        Some(Shares {
            step,
            n: (last - first + 1).as_uvec2(),
            first,
            square,
            into,
        })
    }

    /// Where `at` (metres from the corner) lies among its texels.
    fn texel(&self, at: Vec2) -> Vec2 {
        (at + self.into) / self.step - 0.5 - self.first.as_vec2()
    }

    fn raster(&self) -> Raster {
        Raster::new(
            [self.square[0] + self.first.x, self.square[1] + self.first.y],
            self.n.to_array(),
            [f64::from(self.step); 2],
            [0.5, 0.5],
            FORMAT_BYTE,
        )
    }

    fn laid(&self, shares: impl Iterator<Item = f32>) -> Laid {
        Laid {
            raster: self.raster(),
            shares: shares.map(|s| (s * 255.0).round() as u8).collect(),
        }
    }
}

/// A water's resting level (the frame's y) over frame point `at`, where
/// it covers it: a sea's and a rectangular lake's plane, a river's course,
/// a lake outline's surface.
fn level(transform: Mat4, form: &RestingWater, at: Vec2) -> Option<f32> {
    let plane = |size: Option<Vec2>| {
        let up = transform.transform_vector3(Vec3::Y).normalize_or(Vec3::Y);
        let p0 = transform.transform_point3(Vec3::ZERO);
        let y = if up.y.abs() > 1e-4 {
            p0.y - (up.x * (at.x - p0.x) + up.z * (at.y - p0.z)) / up.y
        } else {
            p0.y
        };
        let local = transform
            .inverse()
            .transform_point3(Vec3::new(at.x, y, at.y));
        size.is_none_or(|s| local.x.abs() <= s.x * 0.5 && local.z.abs() <= s.y * 0.5)
            .then_some(y)
    };
    match form {
        RestingWater::Plane(size) => plane(*size),
        RestingWater::Mesh(field) => field.level(at.x, at.y),
        RestingWater::River(course) => course.course_level(at),
    }
}

/// A water's bounds over the frame's xz (`None`: endless).
fn bounds(transform: Mat4, form: &RestingWater) -> Option<(Vec2, Vec2)> {
    let rect = |s: Vec2| {
        let corners = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)]
            .map(|(a, b)| transform.transform_point3(Vec3::new(a * s.x, 0.0, b * s.y)));
        let lo = corners
            .iter()
            .fold(Vec2::MAX, |m, p| m.min(Vec2::new(p.x, p.z)));
        let hi = corners
            .iter()
            .fold(Vec2::MIN, |m, p| m.max(Vec2::new(p.x, p.z)));
        (lo, hi)
    };
    match form {
        RestingWater::Plane(size) => size.map(rect),
        RestingWater::Mesh(field) => Some(field.bounds_xz()),
        RestingWater::River(course) => Some(course.bounds_xz()),
    }
}

/// The terrain's water: its endless seas' level, and its other waters'
/// rasterised over their bounds on it.
fn water(i: &Inputs) -> Water {
    let to_terrain = i.model.inverse();
    let size = i.layout.size;
    // A frame height over terrain point (x, z) in the terrain's heights.
    let rise = i.model.transform_vector3(Vec3::Y).y;
    let height = |p: Vec3, y: f32| height_of((y - p.y) / rise.max(1e-6)) & !BESIDE;
    let mut out = Water::default();
    for (m, form) in &i.waters {
        if matches!(form, RestingWater::Plane(None))
            && let Some(y) = level(*m, form, Vec2::ZERO)
        {
            let p = i.model.transform_point3(Vec3::ZERO);
            out.sea = out.sea.max(height(p, y));
        }
    }
    // The bounded waters' extent (metres from the terrain's -x, -z
    // corner), held to the terrain's and its halo's.
    let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
    for (m, form) in &i.waters {
        let Some((a, b)) = bounds(*m, form) else {
            continue;
        };
        for c in [a, Vec2::new(b.x, a.y), Vec2::new(a.x, b.y), b] {
            let t = to_terrain.transform_point3(Vec3::new(c.x, 0.0, c.y));
            let at = Vec2::new(t.x, t.z) + size * 0.5;
            lo = lo.min(at - REACH);
            hi = hi.max(at + REACH);
        }
    }
    let mut step = i.layout.cell().max_element().max(0.25);
    // Its halo's levels are dilated like the field's own, two texels more,
    // and both know the waters beside them.
    let past = REACH
        + match i.layout.halo {
            0 => Vec2::ZERO,
            h => i.layout.cell() * h as f32 + 2.0 * step,
        };
    let lo = lo.max(-past);
    let hi = hi.min(size + past);
    if !(lo.x < hi.x && lo.y < hi.y) {
        return out;
    }
    // One of several cut from a field takes the step its whole ground
    // needs, whatever waters reach it, so that its neighbour's is the same.
    let span = match i.layout.halo {
        0 => hi - lo,
        _ => size + 2.0 * past,
    };
    let texels = |step: f32| {
        let n = (span / step).ceil() + 3.0;
        (n.x as u64) * (n.y as u64)
    };
    while texels(step) > MAX_TEXELS {
        step *= 2.0;
    }
    // The texels are the world's grid of `step` squares, the terrain's
    // corner `into` metres into square `square`. One dry texel each side
    // of the waters' bounds.
    let (square, into) = CoverFrame::of(&i.layout).grid(Vec2::splat(step));
    let first = [
        ((lo.x + into.x) / step).floor() as i32 - 1,
        ((lo.y + into.y) / step).floor() as i32 - 1,
    ];
    let last = [
        ((hi.x + into.x) / step).floor() as i32 + 1,
        ((hi.y + into.y) / step).floor() as i32 + 1,
    ];
    let texels = [
        (last[0] - first[0] + 1) as u32,
        (last[1] - first[1] + 1) as u32,
    ];
    let (w, d) = (texels[0] as usize, texels[1] as usize);
    let mut own = vec![DRY; w * d];
    for r in 1..d - 1 {
        for c in 1..w - 1 {
            let corner = Vec2::new((first[0] + c as i32) as f32, (first[1] + r as i32) as f32);
            let mut best = DRY;
            for (a, b) in [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0), (0.0, 0.5), (0.5, 0.5)]
                .into_iter()
                .chain([(1.0, 0.5), (0.0, 1.0), (0.5, 1.0), (1.0, 1.0)])
            {
                let local = (corner + Vec2::new(a, b)) * step - into - size * 0.5;
                let p = i.model.transform_point3(Vec3::new(local.x, 0.0, local.y));
                for (m, form) in &i.waters {
                    if matches!(form, RestingWater::Plane(None)) {
                        continue;
                    }
                    if let Some(y) = level(*m, form, Vec2::new(p.x, p.z)) {
                        best = best.max(height(p, y));
                    }
                }
            }
            own[r * w + c] = best;
        }
    }
    let mut levels = vec![DRY; w * d];
    for r in 1..d - 1 {
        for c in 1..w - 1 {
            let mut best = DRY;
            for rr in r - 1..=r + 1 {
                for cc in c - 1..=c + 1 {
                    best = best.max(own[rr * w + cc]);
                }
            }
            levels[r * w + c] = best;
        }
    }
    if levels.iter().all(|&l| l == DRY) {
        return out;
    }
    beside(&mut levels, w, step);
    out.raster = Raster::new(
        [square[0] + first[0], square[1] + first[1]],
        texels,
        [f64::from(step), f64::from(step)],
        [0.0, 0.0],
        FORMAT_HEIGHT,
    );
    out.levels = levels.into();
    out
}

/// Gives each dry texel within [`REACH`] of a wet one the nearest's level,
/// [`FALL`] lower a metre (`w` texels a row, `step` metres each).
fn beside(levels: &mut [i32], w: usize, step: f32) {
    let wet = levels.to_vec();
    let d = wet.len() / w;
    let reach = (REACH / step) as usize;
    // Each texel's nearest wet one in its row, then the nearest of those
    // over the rows in reach.
    let mut row = vec![usize::MAX; wet.len()];
    for r in 0..d {
        let near = |cs: &mut dyn Iterator<Item = usize>, row: &mut [usize]| {
            let mut last = usize::MAX;
            for c in cs {
                if wet[r * w + c] != DRY {
                    last = c;
                }
                let kept = row[r * w + c];
                if last != usize::MAX && (kept == usize::MAX || last.abs_diff(c) < kept.abs_diff(c))
                {
                    row[r * w + c] = last;
                }
            }
        };
        near(&mut (0..w), &mut row);
        near(&mut (0..w).rev(), &mut row);
    }
    for r in 0..d {
        for c in 0..w {
            if wet[r * w + c] != DRY {
                continue;
            }
            let nearest = (r.saturating_sub(reach)..(r + reach + 1).min(d))
                .filter(|rr| row[rr * w + c] != usize::MAX)
                .map(|rr| {
                    let cc = row[rr * w + c];
                    let (x, z) = (cc.abs_diff(c), rr.abs_diff(r));
                    (x * x + z * z, rr * w + cc)
                })
                .min();
            if let Some((far, from)) = nearest
                && far <= reach * reach
            {
                let fall = height_of(FALL * step * (far as f32).sqrt());
                levels[r * w + c] = (wet[from] - fall) | BESIDE;
            }
        }
    }
}

#[cfg(test)]
fn built(i: &Inputs, trees: Vec<Trees>) -> Arc<Clear> {
    build(i.clone(), &Arc::from([]), trees, Vec2::ZERO).clear
}

/// Ways this could fail: a tree shades the whole terrain, or none of it, or
/// ground off its own place; a sapling or a trunk that lies shades too; a
/// part of the ground read by itself is shaded otherwise; a road is as near
/// as its middle, or as if it had no end.
#[test]
fn a_sets_trees_shade_the_ground_and_roads_are_near_beside_it() {
    use og_cover::fixed::ONE;
    use og_render_data::instances::{Instance, InstanceSet};
    let tree = |x: f32, scale: f32, q: glam::Quat| {
        Instance::new(Vec3::new(x, 0.0, 6.0), q, Vec3::splat(scale), 3, 0)
    };
    let up = glam::Quat::IDENTITY;
    let trees = vec![
        tree(-10.0, 1.0, up),
        tree(4.0, 0.2, up),
        tree(14.0, 1.0, glam::Quat::from_rotation_x(1.5)),
    ];
    let set = InstanceSet::new([0.0; 3], trees);
    let inputs = Inputs {
        model: Mat4::IDENTITY,
        layout: TerrainLayout {
            size: Vec2::splat(64.),
            columns: 65,
            rows: 65,
            tile: 64,
            control: 0,
            levels: 1,
            holes: false,
            pages: 1,
            tracks: false,
            halo: 0,
            halo_control: false,
            start: [0, 0],
        },
        waters: Vec::new(),
        clearings: Vec::new(),
        roads: Arc::from([crate::TerrainRoad {
            width: 6.0,
            line: Arc::from([Vec2::new(-32.0, -20.0), Vec2::new(20.0, -20.0)]),
        }]),
    };
    let crown = super::canopy::Shade {
        middle: Vec3::Y * 8.0,
        radius: 4.0,
        top: 12.0,
        opacity: 0.8,
        sheds: [None; 2],
    };
    let trees = Trees {
        transform: Mat4::IDENTITY,
        stood: Arc::new(super::canopy::Stood::of(Arc::new(set), 3, crown)),
    };
    let off = |x: f32| Trees {
        transform: Mat4::from_translation(Vec3::X * x),
        ..trees.clone()
    };
    // Those that lie wholly off the ground are not read.
    assert_eq!(
        inputs.near(&[off(200.0), trees.clone(), off(-60.0)]).len(),
        1
    );
    let Clear { standing, road, .. } = &*built(&inputs, vec![trees]);
    let at = |v: f32| ((v + 32.) * UNITS as f32) as i32;
    let over = |x: f32, z: f32| standing.at(at(x), at(z)) as f32 / ONE as f32;
    assert!(
        (over(-10.0, 6.0) - 0.8).abs() < 0.01,
        "{}",
        over(-10.0, 6.0)
    );
    assert!((0.1..0.7).contains(&over(-6.3, 6.0)), "{}", over(-6.3, 6.0));
    for (x, z) in [(-10.0, -2.0), (4.0, 6.0), (14.0, 6.0), (30.0, 30.0)] {
        assert_eq!(over(x, z), 0.0, "{x} {z}");
    }
    // From a road 6 m wide along z = -20, which ends at x = 20.
    for (x, z, past) in [
        (0.0, -17.0, 0.0),
        (3.3, -12.0, 5.0),
        (-9.0, -28.5, 5.5),
        (28.0, -20.0, 5.0),
    ] {
        let near = road.at(at(x), at(z)) as f32 / ONE as f32;
        assert!((near - nearness(past)).abs() < 0.01, "{x} {z}: {near}");
    }
    assert_eq!(road.at(at(0.0), at(4.0)), 0);
    let part = standing.crop(og_cover::grid::Area {
        lo: [at(-13.0), at(3.0)],
        hi: [at(-7.0), at(9.0)],
    });
    assert!(part.shares.len() < standing.shares.len());
    for (x, z) in [(-13.0, 3.0), (-9.1, 7.7), (-7.0, 9.0)] {
        assert_eq!(part.at(at(x), at(z)), standing.at(at(x), at(z)));
    }
}

/// A river runs on every tick, and the cover beside it stays as it is.
#[test]
fn a_running_river_clears_what_its_course_does() {
    use og_env::river::River;
    let points = [Vec3::ZERO, Vec3::X * 8., Vec3::new(12., -0.4, 6.)];
    let river = River::new(&points, 3., 2.).unwrap();
    let mut later = river.clone();
    for _ in 0..60 {
        later.advance(1. / 60.);
    }
    assert_ne!(later, river);
    let inputs = |river| Inputs {
        model: Mat4::IDENTITY,
        layout: TerrainLayout {
            size: Vec2::splat(32.),
            columns: 65,
            rows: 65,
            tile: 64,
            control: 0,
            levels: 1,
            holes: false,
            pages: 1,
            tracks: false,
            halo: 0,
            halo_control: false,
            start: [0, 0],
        },
        waters: vec![(Mat4::IDENTITY, RestingWater::River(Arc::new(river)))],
        clearings: Vec::new(),
        roads: Arc::from([]),
    };
    let (first, second) = (inputs(river), inputs(later));
    assert_eq!(first, second);
    let clear = built(&first, Vec::new());
    assert!(clear.water.levels.iter().any(|l| *l != DRY));
    // The bank knows the river past its edge, and stands above it: the
    // river is 3 m wide along x here.
    let water = &clear.water;
    // The kernel counts from the terrain's corner.
    let at = |v: f32| ((v + 16.) * UNITS as f32) as i32;
    let (over, bank, far) = (
        water.depth(at(4.), height_of(-1.), at(0.)),
        water.depth(at(4.), height_of(1.), at(-10.)),
        water.depth(at(4.), height_of(-9.), at(-10.)),
    );
    assert!(over > 0, "{over}");
    assert!((height_of(-2.5)..height_of(-1.5)).contains(&bank), "{bank}");
    // Low ground beside the river is dry all the same.
    assert_eq!(far, -1);
    assert_eq!(clear, built(&second, Vec::new()));
}
