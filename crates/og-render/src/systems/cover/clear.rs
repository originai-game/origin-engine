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
//! [`of`] builds a terrain's when its waters, clearings or place change and
//! keeps the last few, so every reader in a frame shares one build.

use super::ground::CoverFrame;
use crate::terrain_tiles::TerrainLayout;
use glam::{Mat4, Vec2, Vec3};
use og_cover::fixed::UNITS;
use og_cover::raster::{FORMAT_HEIGHT, Raster, height_of};
use og_cover::rules::{BESIDE, Box, DRY, Water};
use std::sync::{Arc, Mutex};

/// The most texels a terrain's water raster holds.
pub(crate) const MAX_TEXELS: u64 = 512 * 512;

/// How far beside a water its level is told (m), and how much lower each
/// metre from it counts: past it the ground has no water, 3 m above it by
/// then at least, so the bands a bank grows in run out before it ends.
const REACH: f32 = 24.0;
const FALL: f32 = 0.125;

/// What clears one terrain of its cover, in its cover frame.
#[derive(Debug, PartialEq)]
pub(crate) struct Clear {
    pub clearings: Vec<Box>,
    pub water: Water,
    /// A digest of both: a cover placed by them keys its chunks by it.
    pub key: u64,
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
static BUILT: Mutex<Vec<(Inputs, Arc<Clear>)>> = Mutex::new(Vec::new());

/// What clears the terrain at `model` (its space to the frame's) laid out
/// as `layout` in `scene`, its halo's ground too.
pub(crate) fn of(scene: &crate::RenderScene, model: Mat4, layout: &TerrainLayout) -> Arc<Clear> {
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
    };
    let mut built = BUILT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = built.iter().position(|(k, _)| *k == inputs) {
        let hit = built.remove(i);
        let clear = hit.1.clone();
        built.push(hit);
        return clear;
    }
    let clear = Arc::new(build(&inputs));
    let kept = KEPT + scene.world.terrains.len();
    if built.len() >= kept {
        let over = built.len() + 1 - kept;
        built.drain(..over);
    }
    built.push((inputs, clear.clone()));
    clear
}

fn build(i: &Inputs) -> Clear {
    let frame = CoverFrame::of(&i.layout);
    let clearings: Vec<Box> = i
        .clearings
        .iter()
        .filter_map(|c| c.local())
        .map(|(m, half)| box_of(m * i.model, half, &frame))
        .collect();
    let water = water(i);
    let mut h = std::hash::DefaultHasher::new();
    std::hash::Hash::hash(&format!("{clearings:?}"), &mut h);
    std::hash::Hash::hash(&water.sea, &mut h);
    std::hash::Hash::hash(&*water.levels, &mut h);
    std::hash::Hash::hash(bytemuck::bytes_of(&water.raster), &mut h);
    Clear {
        clearings,
        water,
        key: std::hash::Hasher::finish(&h),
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
    };
    let (first, second) = (inputs(river), inputs(later));
    assert_eq!(first, second);
    let clear = build(&first);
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
    assert_eq!(clear, build(&second));
}
