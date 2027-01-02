//! The water at a point: one answer for every kind (a lake, a sea, a river, a height field, a line).

use super::{LineState, SurfaceState, WaterBody};
use crate::schema::WaterSurface;
use og_core::IdMap;
use og_core::glam::{Vec2, Vec3};
use og_ecs::Entity;
use og_env::ocean::SurfacePoint;

/// A single merged water volume enclosing a vertical sample interval.
pub(crate) struct Volume {
    pub surface: SurfacePoint,
    pub bottom: f32,
    pub river: Option<(u64, u32)>,
    /// The waves things raise that are in it there.
    pub raised: super::waves::Raised,
}

/// Highest enclosing level at a world point, expanded by the sample's
/// vertical half-height. Surface fields lift at rest level so a body's
/// own splash does not pump its buoyancy.
pub(crate) fn level(
    surfaces: &[(Entity, Vec3, WaterSurface)],
    lines: &[(Entity, Vec3, crate::schema::WaterLine)],
    waters: &[WaterBody],
    point: Vec3,
    half: f32,
    seconds: f64,
) -> Option<Volume> {
    let (x, y, z) = (point.x, point.y, point.z);
    let mut level: Option<Volume> = None;
    let mut selected = (u64::MAX, u32::MAX);
    let mut take = |key: (u64, u32),
                    height: f32,
                    depth: f32,
                    (p, raised): (SurfacePoint, super::waves::Raised),
                    body: Option<&WaterBody>| {
        if depth > 0.0
            && y + half >= height - depth
            && y - half <= height
            && level.as_ref().is_none_or(|l| {
                height > l.surface.height || (height == l.surface.height && key < selected)
            })
        {
            selected = key;
            level = Some(Volume {
                surface: SurfacePoint { height, ..p },
                bottom: height - depth,
                river: body
                    .filter(|b| matches!(&b.shape, super::WaterShape::River(r) if r.evolves()))
                    .map(WaterBody::key),
                raised,
            });
        }
    };
    let (x64, z64) = (f64::from(x), f64::from(z));
    for (e, position, surface) in surfaces {
        let half = surface.size * 0.5;
        if (x - position.x).abs() > half || (z - position.z).abs() > half {
            continue;
        }
        let key = e.to_bits();
        let sample = waters
            .iter()
            .find(|w| w.entity == key)
            .and_then(|w| w.lifted(x64, z64, seconds).map(|p| (w, p)));
        let sea = sample.map(|(_, p)| p).unwrap_or_default();
        take(
            (key, 0),
            position.y + sea.0.height,
            surface.depth,
            sea,
            sample.map(|(w, _)| w),
        );
    }
    for w in waters {
        if surfaces.iter().any(|s| s.0.to_bits() == w.entity) {
            continue;
        }
        if let Some(p) = w.lifted(x64, z64, seconds) {
            let depth = w.depth_at(p.0.height, x64, z64);
            take(w.key(), w.position.y + p.0.height, depth, p, Some(w));
        }
    }
    for (e, position, line) in lines {
        if (x - position.x).abs() <= line.width * 0.5 {
            take(
                (e.to_bits(), 0),
                position.y,
                line.depth,
                Default::default(),
                None,
            );
        }
    }
    level
}

/// How far the waves bodies raised on `entity`'s water stand over its own
/// surface at world point (`x`, `z`): its og.WaterSurface's height field,
/// its og.WaterLine's springs (`x` alone) and `scale` of its og.Water's
/// [`super::Waves`], the entity at `centre`; 0 outside them. `None` for an entity
/// with none of them (or not stepped yet).
#[allow(clippy::too_many_arguments)]
pub(crate) fn ripple(
    waves: &IdMap<u64, super::Waves>,
    surfaces: &IdMap<u64, SurfaceState>,
    lines: &IdMap<u64, LineState>,
    entity: u64,
    centre: Vec3,
    scale: f32,
    x: f32,
    z: f32,
) -> Option<f32> {
    let field = surfaces.get(&entity).map(|s| s.height_at(centre, x, z));
    let line = || {
        let l = lines.get(&entity)?;
        Some(l.height_at(Vec2::new(centre.x, centre.y), x))
    };
    let at = Vec2::new(x - centre.x, z - centre.z);
    let raised = waves.get(&entity).map(|w| w.at(at).height * scale);
    match (field.or_else(line), raised) {
        (Some(a), Some(b)) => Some(a + b),
        (a, b) => a.or(b),
    }
}

/// `waters` with the `waves` things raised on them.
pub(crate) fn stirred<'a>(
    waters: &'a [WaterBody],
    waves: &IdMap<u64, super::Waves>,
) -> std::borrow::Cow<'a, [WaterBody]> {
    if !waters.iter().any(|w| waves.contains_key(&w.entity)) {
        return waters.into();
    }
    let mut waters = waters.to_vec();
    for w in &mut waters {
        w.stirred.waves = waves.get(&w.entity).cloned().unwrap_or_default();
    }
    waters.into()
}

/// The water at a point ([`at`]): whose it is, where its surface stands
/// over the point and how it moves there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterAt {
    /// The water's entity.
    pub water: u64,
    /// The surface over the point (world y), as it is drawn.
    pub height: f32,
    /// How far the enclosing point is under the surface.
    pub depth: f32,
    /// How much of `height` is the waves things raise.
    pub raised: f32,
    /// The water's velocity and acceleration at the surface there.
    pub velocity: Vec3,
    pub acceleration: Vec3,
    /// The surface's unit normal there (up on still water).
    pub normal: Vec3,
}

/// How far apart the surface is read for its slope (m).
const SLOPE: f32 = 0.05;

#[derive(Clone, Copy)]
enum Candidate {
    Field { entity: u64, centre: Vec3 },
    Body(usize),
}

impl Candidate {
    fn key(self, waters: &[WaterBody]) -> (u64, u32) {
        match self {
            Candidate::Field { entity, .. } => (entity, 0),
            Candidate::Body(i) => waters[i].key(),
        }
    }
}

/// The surface of one candidate over world (`x`, `z`), with the waves bodies
/// raised on its own height field or springs: its world height and its motion,
/// and how much of the height things raise; `None` outside it.
fn drawn(
    waters: &[WaterBody],
    surfaces: &IdMap<u64, SurfaceState>,
    lines: &IdMap<u64, LineState>,
    candidate: Candidate,
    (x, z): (f32, f32),
    seconds: f64,
) -> Option<(SurfacePoint, f32)> {
    match candidate {
        Candidate::Field { entity, centre } => {
            let body = waters.iter().find(|w| w.entity == entity);
            let sea = body.map(|w| w.lifted(f64::from(x), f64::from(z), seconds));
            if let Some(s) = surfaces.get(&entity) {
                let half = s.size * 0.5;
                if (x - centre.x).abs() > half || (z - centre.z).abs() > half {
                    return None;
                }
                let (sea, stirred) = sea.flatten().unwrap_or_default();
                let raised = s.height_at(centre, x, z);
                return Some((
                    SurfacePoint {
                        height: centre.y + sea.height + raised,
                        velocity: sea.velocity + Vec3::Y * s.velocity_at(centre, x, z),
                        ..sea
                    },
                    raised + stirred.height,
                ));
            }
            if let Some(l) = lines.get(&entity) {
                if (x - centre.x).abs() > l.width * 0.5 {
                    return None;
                }
                let flat = Vec2::new(centre.x, centre.y);
                let raised = l.height_at(flat, x);
                return Some((
                    SurfacePoint {
                        height: centre.y + raised,
                        velocity: Vec3::new(l.flow_at(flat, x), l.velocity_at(flat, x), 0.0),
                        acceleration: Vec3::ZERO,
                    },
                    raised,
                ));
            }
            None
        }
        Candidate::Body(idx) => {
            let w = &waters[idx];
            let (p, raised) = w.lifted(f64::from(x), f64::from(z), seconds)?;
            let height = w.position.y + p.height;
            Some((SurfacePoint { height, ..p }, raised.height))
        }
    }
}

/// The water at world `point`: of every og.Water (`waters`) and every
/// height field and line of springs (`places`: each one's entity and world
/// position, in entity order), the one whose surface stands highest over
/// the point, as it is drawn (a sea's waves, a river's course, the waves
/// bodies raised), with its motion and its slope there. `None` over no
/// water. A line of springs is asked at `x` alone and its normal lies in
/// xy.
pub(crate) fn at(
    waters: &[WaterBody],
    surfaces: &IdMap<u64, SurfaceState>,
    lines: &IdMap<u64, LineState>,
    places: &[(u64, Vec3)],
    point: Vec3,
    seconds: f64,
) -> Option<WaterAt> {
    let read =
        |cand: Candidate, x: f32, z: f32| drawn(waters, surfaces, lines, cand, (x, z), seconds);
    let fields = places
        .iter()
        .filter(|p| surfaces.contains_key(&p.0) || lines.contains_key(&p.0))
        .map(|&(entity, centre)| Candidate::Field { entity, centre });
    let alone = waters
        .iter()
        .enumerate()
        .filter(|(_, w)| !surfaces.contains_key(&w.entity) && !lines.contains_key(&w.entity))
        .map(|(idx, _)| Candidate::Body(idx));
    let mut best: Option<(Candidate, SurfacePoint, f32)> = None;
    for cand in fields.chain(alone) {
        let Some((p, raised)) = read(cand, point.x, point.z) else {
            continue;
        };
        let depth = match cand {
            Candidate::Field { entity, .. } => surfaces
                .get(&entity)
                .map(|s| s.depth)
                .or_else(|| lines.get(&entity).map(|l| l.depth))
                .unwrap_or(0.0),
            Candidate::Body(idx) => {
                let w = &waters[idx];
                w.depth_at(
                    p.height - w.position.y,
                    f64::from(point.x),
                    f64::from(point.z),
                )
            }
        };
        if depth <= 0.0 || point.y < p.height - depth || point.y > p.height {
            continue;
        }
        let key = cand.key(waters);
        if best.is_none_or(|(b, bp, _)| {
            p.height > bp.height || (p.height == bp.height && key < b.key(waters))
        }) {
            best = Some((cand, p, raised));
        }
    }
    let (cand, p, raised) = best?;
    let entity = cand.key(waters).0;
    // The slope by central differences; a side off the water reads the middle.
    let rise = |dx: f32, dz: f32| {
        let high = read(cand, point.x + dx, point.z + dz).map_or(p.height, |s| s.0.height);
        let low = read(cand, point.x - dx, point.z - dz).map_or(p.height, |s| s.0.height);
        (high - low) / (2.0 * SLOPE)
    };
    let along = rise(SLOPE, 0.0);
    let across = if matches!(cand, Candidate::Field { entity, .. } if lines.contains_key(&entity)) {
        0.0
    } else {
        rise(0.0, SLOPE)
    };
    Some(WaterAt {
        water: entity,
        height: p.height,
        depth: p.height - point.y,
        raised,
        velocity: p.velocity,
        acceleration: p.acceleration,
        // Level water's normal is (0, 1, 0), not (-0, 1, -0).
        normal: Vec3::new(0.0 - along, 1.0, 0.0 - across).normalize(),
    })
}
