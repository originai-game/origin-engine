//! The weather occlusion maps: where a roof keeps the rain and snow off, and
//! where walls keep out what the wind blows along.
//!
//! What falls is kept off by what stands over a point ([`shelter_view`]).
//! Dust and sand blow in under a roof, so a second map looks along the wind
//! ([`SceneAtmosphere::lee`]), and they thin out only where something stands
//! both over a point and upwind of it (weather_lee.wgsl `blown_in`): in a
//! room, not in an open shed, under a bridge or behind a wall. It follows
//! the steady wind, not its gusts, and is drawn while dust blows alone.
//!
//! What it takes as shut though some dust would get in:
//! - A shed open on its lee side alone: no dust eddies back into it.
//! - The far end of a long shed: the wind is taken to come down one metre
//!   in ten, so eaves 3 m high shut out what lies 1 m high more than some
//!   20 m in.
//!
//! Trees let the wind through and are left out of it. A thing that moves, a
//! door or a mill's wheel, is held where it last stood until it rests, so
//! that it does not have the maps drawn again every frame.

use crate::scene::SceneAtmosphere;
use glam::{DVec3, Vec3};

/// What roofs (or walls) keep off, and how far round the eye they are looked
/// at.
#[derive(Clone, Copy)]
pub(crate) struct Shelter {
    /// The side of the detailed map's square, in metres.
    pub side: f32,
    /// Which way it falls (or blows).
    pub fall: Vec3,
    /// How far along that way the map reaches from the eye's cell, both
    /// ways (m).
    pub reach: f32,
    /// Whether what moves is held where it last stood, not drawn anew every
    /// frame until it rests.
    pub still: bool,
}

impl SceneAtmosphere {
    /// The weather on the scene's surfaces, or what falls on dry ones.
    pub(crate) fn weather(&self) -> Option<super::SurfaceWeather> {
        self.surface_weather.or(self.falling)
    }

    /// The shelter this scene draws: what lies on its surfaces is laid by it,
    /// and what falls is kept off by it whether any of it lies or not.
    pub(crate) fn shelter(&self) -> Option<Shelter> {
        let w = match self.weather() {
            None if self.blown.is_none() => return None,
            w => w.unwrap_or_default(),
        };
        (w.shelter > 0.0).then_some(Shelter {
            side: w.shelter,
            fall: w.fall,
            reach: SHELTER_REACH,
            // (Rain runs off a moving roof; dust round it hardly shows.)
            still: self.falling.is_none() && w.dry(),
        })
    }

    /// What walls keep out, while the wind blows dust or sand along: the way
    /// it blows, the one looked along `last` as long as the wind stays
    /// within [`LEE_TURN`] of it.
    pub(crate) fn lee(&self, last: Option<Vec3>) -> Option<Shelter> {
        let side = self.shelter()?.side.clamp(4.0, 1024.0);
        let wind = self.blown?;
        let along = Vec3::new(wind.x, 0.0, wind.z).try_normalize()?;
        let now = (along - 0.1 * Vec3::Y).normalize();
        let held = last.filter(|l| l.dot(now) >= LEE_TURN.to_radians().cos());
        Some(Shelter {
            side,
            fall: held.unwrap_or(now),
            reach: LEE_REACH * side,
            still: true,
        })
    }

    /// How much of the dust walls keep out they do keep out: ever less in a
    /// dying wind, which has no way to be out of.
    pub(crate) fn lee_strength(&self) -> f32 {
        let wind = self.blown.map_or(0.0, |w| w.x.hypot(w.z));
        let t = ((wind - 0.5) / 1.5).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

/// How far above and below the camera's cell the shelter map reaches, in
/// metres along the fall.
const SHELTER_REACH: f32 = 400.0;
/// How far the map along the wind reaches up and down it, in sides of its
/// square: a hill beyond is no wall.
const LEE_REACH: f32 = 0.75;
/// How far the wind turns before that map is drawn along it again (degrees).
const LEE_TURN: f32 = 2.0;
/// The shelter map's cells per side of its square: the camera moving a
/// cell redraws it.
pub(crate) const SHELTER_CELLS: f32 = 8.0;
/// How wide the drip line's soft edge is, in metres.
pub(crate) const DRIP_EDGE: f32 = 0.4;

/// Share depth and the snapped centre. At four times the width each snap
/// is still a whole number of outer texels. See frame.wgsl shelter_far.
pub(crate) fn outer_shelter(near: glam::Mat4) -> glam::Mat4 {
    glam::Mat4::from_scale(Vec3::new(0.25, 0.25, 1.0)) * near
}

/// The drip line's soft edge in the shelter map's texels, `side` its
/// metres and `texels` its texels per side: [`DRIP_EDGE`], rounded so that
/// the lattice the map is filtered over (weather_rain.wgsl `shelter_tent`),
/// a third of the edge or of its [`BLURS`] apart, fits a whole number of
/// times in a cell of the map's snapping, and stays put on the ground
/// when the camera crosses a cell and the map moves with it.
pub(crate) fn drip_edge_texels(side: f32, texels: f32) -> f32 {
    let cell = texels / SHELTER_CELLS;
    let lattice = DRIP_EDGE / 3.0 * texels / side.clamp(4.0, 1024.0);
    let fits = (cell / lattice.max(1.0) / BLURS).round().max(1.0) * BLURS;
    3.0 * cell / fits
}

/// How many times the drip edge wide the shaders blur the map: 1, 3 and 10
/// (weather_layers.wgsl), which this is a multiple of.
const BLURS: f32 = 30.0;

/// The weather occlusion map's view (the R4 shelter): an orthographic
/// projection looking along its fall over its square around
/// `camera` (frame coordinates). It moves only when the camera leaves its
/// cell, and then by whole cells along its own axes from the centre `last`
/// (world), so that however the fall slants every texel stays on the line it
/// was on. Its depth is what the
/// shadow pass writes for a directional cascade (clip z), and a surface is
/// sheltered where something nearer the sky along the fall was drawn.
/// Returns the view projection and its centre.
pub(crate) fn shelter_view(
    s: &Shelter,
    camera: Vec3,
    origin: Vec3,
    last: Option<DVec3>,
) -> (glam::Mat4, DVec3) {
    let side = s.side.clamp(4.0, 1024.0);
    let cell = f64::from(side / SHELTER_CELLS);
    let d = s.fall.normalize_or(Vec3::NEG_Y);
    let up = if d.y.abs() > 0.9 { Vec3::Z } else { Vec3::Y };
    let world = camera.as_dvec3() + origin.as_dvec3();
    let snapped = || ((world / cell).floor() + 0.5) * cell;
    // (One that jumped starts afresh, as a new view does.)
    let near = |at: &DVec3| at.distance(world) < f64::from(side);
    let last = last.filter(near).unwrap_or_else(snapped);
    let axes =
        glam::DMat3::from_mat4(glam::camera::rh::view::look_at_mat4(Vec3::ZERO, d, up).as_dmat4());
    // (A tenth of a cell past the edge: an eye that stood on it would send the
    // map to and fro.)
    let off = axes * (world - last) / cell;
    let past = off.abs().cmpgt(DVec3::splat(0.6));
    let centre = last + axes.transpose() * DVec3::select(past, off.round(), DVec3::ZERO) * cell;
    let at = (centre - origin.as_dvec3()).as_vec3();
    let eye = at - d * s.reach;
    let view = glam::camera::rh::view::look_at_mat4(eye, at, up);
    let h = side * 0.5;
    let proj = glam::camera::rh::proj::directx::orthographic(-h, h, -h, h, 0.0, 2.0 * s.reach);
    (proj * view, centre)
}

#[cfg(test)]
mod tests {
    use super::super::SurfaceWeather;
    use super::*;

    #[test]
    fn a_moving_roof_is_followed_only_where_something_wet_lies_or_falls() {
        let still = |surface, falling| {
            let mut scene = crate::RenderScene::new();
            scene.atmosphere.surface_weather = Some(surface);
            scene.atmosphere.falling = falling;
            scene.atmosphere.shelter().expect("a shelter").still
        };
        let dusty = SurfaceWeather {
            dust: 0.5,
            ..Default::default()
        };
        assert!(still(dusty, None));
        for wet in [
            SurfaceWeather {
                wetness: 0.1,
                ..dusty
            },
            SurfaceWeather {
                puddles: 0.1,
                ..dusty
            },
            SurfaceWeather { snow: 0.1, ..dusty },
            SurfaceWeather { rain: 0.1, ..dusty },
        ] {
            assert!(!still(wet, None));
        }
        assert!(!still(dusty, Some(Default::default())));
    }

    #[test]
    fn outer_map_covers_distant_roofs_at_the_same_depth_across_a_snap() {
        let rain = Shelter {
            side: 64.0,
            fall: Vec3::NEG_Y,
            reach: SHELTER_REACH,
            still: false,
        };
        for z in [-0.1, 0.1] {
            let eye = Vec3::new(0.0, 2.0, z);
            let (near, _) = shelter_view(&rain, eye, Vec3::ZERO, None);
            let roof = Vec3::new(0.0, 5.0, -80.0);
            let close = near.transform_point3(roof);
            let far = outer_shelter(near).transform_point3(roof);
            assert!(close.y.abs() > 1.0 && far.y.abs() < 1.0);
            assert_eq!(close.z, far.z);
            assert!(far.z < outer_shelter(near).transform_point3(roof - Vec3::Y * 5.0).z);
        }
    }

    #[test]
    fn the_map_along_the_wind_turns_with_it_in_steps() {
        let mut air = crate::RenderScene::new().atmosphere;
        assert!(air.lee(None).is_none(), "no dust, no map");
        let mut way = None;
        let mut turns = 0;
        for tenth in 0..=900 {
            let (s, c) = (tenth as f32 * 0.1).to_radians().sin_cos();
            let wind = 14.0 * Vec3::new(c, 0.0, s);
            air.blown = Some(wind);
            let now = air.lee(way).expect("dust blows").fall;
            let off = Vec3::new(now.x, 0.0, now.z).angle_between(wind);
            assert!(off < 2.1_f32.to_radians(), "{off} off the wind");
            turns += u32::from(way.is_some_and(|was| was != now));
            way = Some(now);
        }
        assert!((40..46).contains(&turns), "{turns} views in a quarter turn");
        air.blown = Some(Vec3::ZERO);
        assert!(air.lee(way).is_none(), "still air blows no way");
    }

    #[test]
    fn what_the_map_is_filtered_over_stays_on_the_ground_as_the_eye_walks() {
        for fall in [Vec3::NEG_Y, Vec3::new(0.7, -1.0, 0.3)] {
            let texels = 4096.0;
            let rain = Shelter {
                side: 64.0,
                fall,
                reach: SHELTER_REACH,
                still: false,
            };
            let stone = Vec3::new(3.1, 0.2, -5.7);
            let mut last = None;
            let mut first: Option<glam::Vec2> = None;
            for n in 0..200 {
                let eye = Vec3::new(1.0 + 0.125 * n as f32, 0.0, 20.0 - 0.25 * n as f32);
                let (view, centre) = shelter_view(&rain, eye, Vec3::ZERO, last);
                last = Some(centre);
                let at = view.transform_point3(stone);
                // A whole number of times the widest blur's spacing off where it was.
                let spacing = 10.0 * drip_edge_texels(rain.side, texels) / 3.0;
                let at = glam::Vec2::new(at.x, at.y) * 0.5 * texels / spacing;
                let moved = at - *first.get_or_insert(at);
                assert!(
                    (moved - moved.round()).length() < 0.02,
                    "{fall}, {n}: {moved}"
                );
                // It stays while the eye does.
                let (_, still) = shelter_view(&rain, eye, Vec3::ZERO, last);
                assert_eq!(still, centre, "{fall}, {n}");
            }
        }
    }
}
