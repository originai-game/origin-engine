//! Where a body of water lies: its surface's plane and xz extent (what the
//! planar reflection mirrors in, what the probes and the vegetation keep
//! to), and its surface's height at a point as the tick floats bodies on it
//! (whether the eye is under it, whether the near plane crosses it).

use super::body::{LakeOutline, WaterBody, WaterForm};
use glam::{DVec2, Mat4, Vec2, Vec3, Vec4};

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

/// The body's surface near `eye` (the frame's coordinates): its level and
/// its xz extent's min and max, what the frame's caustics and the view from
/// below take for the one plane they have. A river is level reaches with
/// falls between them, so its plane is the reach nearest the eye
/// ([`reach`]); every other body's is [`surface`]'s. At a river's mean level
/// over its whole extent, the rock a fall drops down was lit as a river bed
/// up to half the fall's height and the bed above the fall never.
pub(crate) fn surface_near(body: &WaterBody, eye: Vec3) -> (f32, Vec2, Vec2) {
    if let WaterForm::River(r) = &body.form
        && let Some(reach) = reach(&r.course, eye)
    {
        return reach;
    }
    let (_, at, lo, hi) = surface(body);
    (at.y, lo, hi)
}

/// How far a stream's level may stand from the one plane its reach is taken
/// for (m). Taken for one plane, a whole sloping course stood metres over the
/// land beside its lower end, and a dry road there was lit as a bed.
const REACH_DROP: f32 = 0.5;

/// The reach of `course` nearest `eye`: the water's level at its nearest
/// point and the reach's xz extent, half its width about its points. A
/// reach runs both ways from there to a fall, to where the water stands
/// [`REACH_DROP`] higher or lower, or to the course's end. `None` for a
/// course that is falls alone.
fn reach(course: &og_env::river::River, eye: Vec3) -> Option<(f32, Vec2, Vec2)> {
    let (points, widths) = (course.points(), course.widths());
    let lips: Vec<usize> = course.falls().iter().map(|f| f.point).collect();
    let (segment, level) = points
        .windows(2)
        .enumerate()
        .filter(|(i, _)| !lips.contains(i))
        .map(|(i, w)| {
            let ab = w[1] - w[0];
            let t = ((eye - w[0]).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
            let at = w[0] + ab * t;
            (i, at.y, at.distance_squared(eye))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(i, level, _)| (i, level))?;
    // On from the nearest stretch, to a fall or to where the water stands at another level.
    let level_with = |i: &usize| (points[*i].y - level).abs() <= REACH_DROP;
    let first = (0..segment)
        .rev()
        .take_while(|i| !lips.contains(i) && level_with(i))
        .last()
        .unwrap_or(segment);
    let last = (segment + 2..points.len())
        .take_while(|i| !lips.contains(&(i - 1)) && level_with(i))
        .last()
        .unwrap_or(segment + 1);
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for i in first..=last {
        let (at, half) = (
            Vec2::new(points[i].x, points[i].z),
            Vec2::splat(widths[i] * 0.5),
        );
        lo = lo.min(at - half);
        hi = hi.max(at + half);
    }
    Some((level, lo, hi))
}

#[test]
fn a_river_with_a_fall_is_the_reach_by_the_eye() {
    // 40 m at 12 m, a fall, 40 m at the foot's level.
    let course = og_env::river::River::new(
        &[
            Vec3::new(0.0, 12.0, -70.0),
            Vec3::new(0.0, 12.0, -30.0),
            Vec3::new(0.0, 0.0, -29.8),
            Vec3::new(0.0, 0.0, 10.0),
        ],
        4.0,
        1.5,
    )
    .unwrap();
    let below = reach(&course, Vec3::new(6.0, 2.0, -20.0)).unwrap();
    assert_eq!(below, (0.0, Vec2::new(-2.0, -31.8), Vec2::new(2.0, 12.0)));
    // Over the lip, as near the foot across the ground as the eye below was.
    let above = reach(&course, Vec3::new(1.0, 13.5, -31.0)).unwrap();
    assert_eq!(above, (12.0, Vec2::new(-2.0, -72.0), Vec2::new(2.0, -28.0)));
}

#[test]
fn a_sloping_stream_is_level_only_near_the_eye() {
    // A metre down in every 20, bending east on its way.
    let points: Vec<Vec3> = (0..=20)
        .map(|i| Vec3::new((i * i) as f32, 20.0 - i as f32 * 0.25, i as f32 * 5.0))
        .collect();
    let course = og_env::river::River::new(&points, 4.0, 1.5).unwrap();
    let (level, lo, hi) = reach(&course, Vec3::new(0.0, 21.0, 0.0)).unwrap();
    assert_eq!(level, 20.0);
    // Two points down it stands half a metre lower; the land past that is not under it.
    assert_eq!((lo, hi), (Vec2::splat(-2.0), Vec2::new(6.0, 12.0)));
}

/// The waterline finds the river it cuts where the tick has it, all over the
/// near plane and not at the eye alone.
#[test]
fn a_rivers_surface_at_the_lens_lies_down_its_slope() {
    let (from, to) = (Vec3::new(0.0, 4.0, 0.0), Vec3::new(30.0, 1.0, 10.0));
    let course = og_env::river::River::new(&[from, to], 4.0, 1.0).unwrap();
    let body = WaterBody {
        form: WaterForm::River(super::body::RiverForm {
            course: std::sync::Arc::new(course),
            mist: 0.0,
            fluids: Vec::new(),
            air: Vec::new(),
        }),
        ..Default::default()
    };
    let eye = Vec2::new(15.0, 5.0);
    let [level, x, z, near] = lens(&body, eye, 0.0);
    assert!(near > 0.0);
    for off in [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::new(-1.0, 0.5)] {
        let off = off * 0.05;
        let is = rest_height(&body, eye + off).unwrap();
        let said = level + off.dot(Vec2::new(x, z));
        assert!((said - is).abs() < 1e-4, "{off}: {said} for {is}");
    }
}

/// World-space bounding box of `body` for frustum culling (in view checks for
/// `WaterPrepass` and planar reflections). Accounts for river elevation range,
/// ocean storm crests, and tilted lake surfaces.
pub(crate) fn bounds(body: &WaterBody) -> (Vec3, Vec3) {
    let (n, at, lo, hi) = surface(body);
    match &body.form {
        WaterForm::River(r) => {
            let pts = r.course.points();
            let (min_y, max_y) = if pts.is_empty() {
                (at.y, at.y)
            } else {
                pts.iter()
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| {
                        (a.min(p.y), b.max(p.y))
                    })
            };
            (
                Vec3::new(lo.x, min_y - 0.5, lo.y),
                Vec3::new(hi.x, max_y + 0.5, hi.y),
            )
        }
        WaterForm::Sea(s) => {
            let crest = 2.0
                * og_env::ocean::SeaSpectrum::of(&s.state)
                    .significant_height()
                    .max(0.0);
            let rise = 0.5 + crest + (hi - lo).length() * 0.5 * (1.0 - n.y * n.y).max(0.0).sqrt();
            (
                Vec3::new(lo.x, at.y - rise, lo.y),
                Vec3::new(hi.x, at.y + rise, hi.y),
            )
        }
        WaterForm::Lake(_) => {
            let rise = 0.5 + (hi - lo).length() * 0.5 * (1.0 - n.y * n.y).max(0.0).sqrt();
            (
                Vec3::new(lo.x, at.y - rise, lo.y),
                Vec3::new(hi.x, at.y + rise, hi.y),
            )
        }
    }
}

/// Whether a camera of `view_proj` can see `body`: its [`bounds`] touch the
/// view's planes, and the view does not lie wholly past one of their faces.
/// The planes alone never leave out a sea, kilometres across, for an eye over
/// it that looks up.
pub(crate) fn in_view(body: &WaterBody, view_proj: Mat4) -> bool {
    let (lo, hi) = bounds(body);
    if !crate::frame::Frustum::from_view_proj(view_proj).intersects_box(lo, hi) {
        return false;
    }
    // The view's corners, homogeneous: one at infinity (w 0) is a direction.
    let to_world = view_proj.inverse();
    let corners: [Vec4; 8] = std::array::from_fn(|i| {
        let end = |bit: usize| if i >> bit & 1 == 1 { 1.0 } else { -1.0 };
        to_world * Vec4::new(end(0), end(1), (i >> 2) as f32, 1.0)
    });
    (0..3).all(|k| {
        !corners.iter().all(|c| c[k] > hi[k] * c.w) && !corners.iter().all(|c| c[k] < lo[k] * c.w)
    })
}

#[test]
fn a_lake_is_in_view_until_the_whole_view_leaves_it() {
    let lake = WaterBody {
        form: WaterForm::Lake(super::body::LakeForm {
            outline: LakeOutline::Rect(Vec2::splat(4000.0)),
            ..Default::default()
        }),
        ..Default::default()
    };
    // From 5 m over it, a view 50 degrees tall about `pitch`.
    let seen = |height: f32, pitch: f32| {
        let position = Vec3::new(30.0, height, -14.0);
        let (y, z) = pitch.to_radians().sin_cos();
        let camera = crate::Camera {
            position,
            target: position + Vec3::new(0.0, y, z),
            projection: crate::Projection::Perspective {
                fov_y_degrees: 50.0,
            },
            near: 0.025,
            ..Default::default()
        };
        in_view(
            &lake,
            crate::frame::camera_frame(&camera, 16.0 / 9.0, Vec2::ZERO).view_proj,
        )
    };
    for (height, pitch, is) in [
        (5.0, -80.0, true),
        (5.0, 24.0, true),
        (5.0, 26.0, false),
        (5.0, 80.0, false),
        (-5.0, 80.0, true),
        (-5.0, -24.0, true),
        (-5.0, -26.0, false),
    ] {
        assert_eq!(seen(height, pitch), is, "{pitch} degrees up at {height} m");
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
    let level = rest_height(body, at)?;
    let WaterForm::Sea(s) = &body.form else {
        return Some(level);
    };
    let coast = s.shore.as_ref().map(|shore| og_env::ocean::Coast {
        shore: &shore.field,
        trains: shore.trains,
        zero: DVec2::new(f64::from(origin.x), f64::from(origin.z))
            + (shore.origin - shore.field.origin).as_dvec2(),
    });
    let waves = og_env::ocean::Ocean::of(&s.state).map_or(0.0, |sea| {
        let a = DVec2::new(f64::from(at.x + origin.x), f64::from(at.y + origin.z));
        sea.surface_near(a, seconds, coast.as_ref()).height
    });
    Some(level + waves)
}

/// The surface of `body` as it lies at the lens at `at` (the frame's xz;
/// `BodyBlock::lens` in water_surface.wgsl): over a mesh its level there and
/// its slopes along x and z; then how far from the eye it is drawn as the tick
/// has it, without the relief only the renderer knows: past the triangles the
/// near plane can cut, whose edges are `cell` metres in a clipmap.
pub(super) fn lens(body: &WaterBody, at: Vec2, cell: f32) -> [f32; 4] {
    let cell = match &body.form {
        WaterForm::River(r) => super::river::cell(&r.course),
        _ => cell,
    };
    let near = 1.5 * cell + 0.1;
    if super::prepare::clip_drawn(body) {
        return [0.0, 0.0, 0.0, near];
    }
    let Some(level) = rest_height(body, at) else {
        return [0.0, 0.0, 0.0, near];
    };
    let along = |axis: Vec2| {
        let [a, b] = [-1.0, 1.0].map(|way| rest_height(body, at + axis * (way * cell)));
        let run = cell * (u8::from(a.is_some()) + u8::from(b.is_some())) as f32;
        (b.unwrap_or(level) - a.unwrap_or(level)) / run.max(1e-3)
    };
    [level, along(Vec2::X), along(Vec2::Y), near]
}

/// Wet surface before the ocean spectrum, for local wind stress.
pub(super) fn rest_height(body: &WaterBody, at: Vec2) -> Option<f32> {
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
            if let Some(shore) = &s.shore
                && let Some(sp) = shore.field.sample(at - (shore.origin - shore.field.origin))
                && sp.depth <= 0.0
            {
                return None;
            }
            Some(plane_y)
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
