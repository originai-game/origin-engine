//! Where a body of water lies: its surface's plane and xz extent (what the
//! planar reflection mirrors in, what the probes and the vegetation keep
//! to), and its surface's height at a point as the tick floats bodies on it
//! (whether the eye is under it, whether the near plane crosses it).

use super::body::{LakeOutline, WaterBody, WaterForm};
use glam::{DVec2, Vec2, Vec3};

/// The scene's clock for the water, in f64 seconds: its tick over its rate,
/// as the simulation's `og.physics.waterHeight` reads it, and on a display
/// frame between ticks ([`crate::RenderScene::interpolation`]) the time
/// between the last two ticks the blended transforms are drawn at, so the
/// sea moves at the display's rate under floaters drawn in step with it.
pub(crate) fn seconds(scene: &crate::RenderScene) -> f64 {
    let rate = if scene.frame.tick_rate > 0.0 {
        scene.frame.tick_rate
    } else {
        60.0
    };
    let ticks = match scene.frame.interpolation {
        Some(a) if scene.frame.tick > 0 => {
            scene.frame.tick as f64 - 1.0 + f64::from(a.clamp(0.0, 1.0))
        }
        _ => scene.frame.tick as f64,
    };
    ticks / f64::from(rate)
}

/// The body's surface at rest: (its unit normal, up out of the water, a
/// point on it at the middle of its extent, its xz extent's min and max).
/// A sea to the horizon spans the whole plane; a river and a lake's outline
/// span their records' extent at their mean level.
pub(crate) fn surface(body: &WaterBody) -> (Vec3, Vec3, Vec2, Vec2) {
    let up = body
        .transform
        .transform_vector3(Vec3::Y)
        .normalize_or(Vec3::Y);
    let origin = body.transform.transform_point3(Vec3::ZERO);
    let rect = |size: Vec2| {
        let h = size * 0.5;
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for (x, z) in [(-h.x, -h.y), (h.x, -h.y), (-h.x, h.y), (h.x, h.y)] {
            let w = body.transform.transform_point3(Vec3::new(x, 0.0, z));
            lo = lo.min(Vec2::new(w.x, w.z));
            hi = hi.max(Vec2::new(w.x, w.z));
        }
        (up, origin, lo, hi)
    };
    match &body.form {
        WaterForm::Sea(s) if s.endless => (up, origin, Vec2::splat(-1e9), Vec2::splat(1e9)),
        WaterForm::Sea(s) => rect(s.size),
        WaterForm::Lake(l) => match &l.outline {
            LakeOutline::Rect(size) => rect(*size),
            LakeOutline::Mesh { field, .. } => {
                let (lo, hi) = field.bounds_xz();
                let mid = (lo + hi) * 0.5;
                (up, Vec3::new(mid.x, field.mean_y(), mid.y), lo, hi)
            }
        },
        WaterForm::River(r) => {
            let (lo, hi) = r.course.bounds_xz();
            let mid = (lo + hi) * 0.5;
            (Vec3::Y, Vec3::new(mid.x, r.course.mean_y(), mid.y), lo, hi)
        }
    }
}

/// The half extent along its frame's x and z of a body whose surface is a
/// level rectangle about its frame's origin (a sea, endless: 1e30 each; a
/// rectangular lake), what the vegetation keeps clear of with a box test;
/// `None` for a lake's outline and a river (their records' own shapes).
pub(crate) fn rect_half(body: &WaterBody) -> Option<Vec2> {
    match &body.form {
        WaterForm::Sea(s) if s.endless => Some(Vec2::splat(1e30)),
        WaterForm::Sea(s) => Some(s.size * 0.5),
        WaterForm::Lake(l) => match l.outline {
            LakeOutline::Rect(size) => Some(size * 0.5),
            LakeOutline::Mesh { .. } => None,
        },
        WaterForm::River(_) => None,
    }
}

/// The surface's height (world y) at frame xz `at` where the body covers
/// it, as the tick floats bodies on it (`og_env::WaterShape`): a river's
/// level, a lake outline's, a lake's plane with og.WaterSurface's heights
/// over it, a sea's waves over its seabed; `None` outside its shape or over
/// dry shore. `seconds` and the frame's `origin` (absolute world) place a
/// sea's waves.
pub(crate) fn surface_height(
    body: &WaterBody,
    at: Vec2,
    seconds: f64,
    origin: Vec3,
) -> Option<f32> {
    let (up, p0) = (
        body.transform
            .transform_vector3(Vec3::Y)
            .normalize_or(Vec3::Y),
        body.transform.transform_point3(Vec3::ZERO),
    );
    let plane_y = if up.y.abs() > 1e-4 {
        p0.y - (up.x * (at.x - p0.x) + up.z * (at.y - p0.z)) / up.y
    } else {
        p0.y
    };
    let local = body
        .transform
        .inverse()
        .transform_point3(Vec3::new(at.x, plane_y, at.y));
    let inside = |size: Vec2| local.x.abs() <= size.x * 0.5 && local.z.abs() <= size.y * 0.5;
    match &body.form {
        WaterForm::River(r) => r.course.at(at).map(|p| p.level),
        WaterForm::Lake(l) => match &l.outline {
            LakeOutline::Mesh { field, .. } => field.level(at.x, at.y),
            LakeOutline::Rect(size) => {
                inside(*size).then(|| plane_y + local_height(body, Vec2::new(local.x, local.z)))
            }
        },
        WaterForm::Sea(s) => {
            if !s.endless && !inside(s.size) {
                return None;
            }
            let coast = s.shore.as_ref().map(|shore| og_env::ocean::Coast {
                shore: &shore.field,
                trains: shore.trains,
                zero: DVec2::new(f64::from(origin.x), f64::from(origin.z))
                    + (shore.origin - shore.field.origin).as_dvec2(),
            });
            if let Some(shore) = &s.shore
                && let Some(sp) = shore.field.sample(at - (shore.origin - shore.field.origin))
                && sp.depth <= 0.0
            {
                return None;
            }
            let waves = og_env::ocean::Ocean::of(&s.state).map_or(0.0, |sea| {
                let a = DVec2::new(f64::from(at.x + origin.x), f64::from(at.y + origin.z));
                sea.surface_near(a, seconds, coast.as_ref()).height
            });
            Some(plane_y + waves)
        }
    }
}

/// og.WaterSurface's height over the body's rest plane at its local xz
/// (bilinear; 0 without heights or off them).
fn local_height(body: &WaterBody, local: Vec2) -> f32 {
    let Some(f) = body.heights.as_ref().filter(|f| {
        f.resolution >= 2
            && f.size > 0.0
            && f.heights.len() == (f.resolution * f.resolution) as usize
    }) else {
        return 0.0;
    };
    let n = f.resolution as usize;
    let cell = f.size / (n - 1) as f32;
    let g = (local + Vec2::splat(f.size * 0.5)) / cell;
    if g.min_element() < 0.0 || g.max_element() > (n - 1) as f32 {
        return 0.0;
    }
    let i = g.floor().min(Vec2::splat((n - 2) as f32));
    let t = g - i;
    let (x, z) = (i.x as usize, i.y as usize);
    let h = |x: usize, z: usize| f.heights[z * n + x];
    let lo = h(x, z) + (h(x + 1, z) - h(x, z)) * t.x;
    let hi = h(x, z + 1) + (h(x + 1, z + 1) - h(x, z + 1)) * t.x;
    lo + (hi - lo) * t.y
}
