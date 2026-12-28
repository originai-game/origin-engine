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
//! Rain does not fall one way: gusts and the drops' own sizes sway it about
//! its mean, so what a signboard keeps off its foot at one moment lands there
//! the next. While the ground is wet the map is drawn from four ways more
//! ([`sway`]), a quarter as fine, and what is open to any of them gets wet
//! (weather_rain.wgsl `rain_reaches`). Only what stands under cover from every
//! way stays dry: a room, and the ground under an eave deeper than the rain
//! sways at its height. The edge between them widens with that height.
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
use crate::shadow_cache::Plan;
use glam::{DVec3, Vec2, Vec3};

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
    /// Whether it is looked along from where the rain sways to as well.
    pub sways: bool,
}

impl Shelter {
    /// Looked along `last` as long as what falls stays within [`FALL_TURN`]
    /// of it.
    pub(crate) fn held(self, last: Option<Vec3>) -> Shelter {
        let fall = self.fall.normalize_or(Vec3::NEG_Y);
        let near = |l: &Vec3| l.distance(fall) <= FALL_TURN.to_radians();
        Shelter {
            fall: last.filter(near).unwrap_or(fall),
            ..self
        }
    }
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
            sways: self.surface_weather.is_some() && w.wetness.max(w.puddles).max(w.rain) > 0.0,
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
            sways: false,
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
/// How far what falls turns before the shelter map is drawn along it again
/// (degrees): what a roof 20 m up keeps dry moves 7 cm at most, a sixth of
/// its soft edge ([`DRIP_EDGE`]). Rain that grows heavier turns a little
/// every tick.
const FALL_TURN: f32 = 0.1;
/// The shelter map's cells per side of its square: the camera moving a
/// cell redraws it.
pub(crate) const SHELTER_CELLS: f32 = 8.0;
/// How wide the drip line's soft edge is, in metres.
pub(crate) const DRIP_EDGE: f32 = 0.4;

/// How far the rain sways about its mean along the wind and across it, over
/// its fall: in still air, and more by so much of the wind's own slant. A
/// drop half the median's size falls three quarters as fast and one twice it
/// half as fast again, and wind near the ground swings by a third of its
/// speed along itself and by a fifth across.
const SWAY: [[f32; 2]; 2] = [[0.05, 0.35], [0.05, 0.2]];

/// The views of the map: near, far, then the four the rain sways to.
pub(crate) const SHELTERS: usize = 6;

/// How the views the rain sways to lean from `view` (the near map's, looking
/// along `s`): how far their clip x and y go per clip depth, along the wind
/// and across it, each view and the one against it. Rounded so that a cell of
/// the map's snapping along the fall moves them by whole cells of the lattice
/// they are filtered over (weather_rain.wgsl `sway_open`), which then stays put
/// on the ground. `None` where they are not drawn.
pub(crate) fn sway(s: &Shelter, view: glam::Mat4, texels: f32) -> Option<[Vec2; 2]> {
    if !s.sways {
        return None;
    }
    let fall = s.fall.normalize_or(Vec3::NEG_Y);
    let down = (-fall.y).max(0.1);
    let level = Vec3::new(fall.x, 0.0, fall.z);
    let slant = level.length() / down;
    let along = (level.try_normalize().unwrap_or(Vec3::X)).reject_from_normalized(fall);
    let along = along.normalize();
    let axes = [
        // (A turn of the fall, seen across it.)
        along * (SWAY[0][0] + SWAY[0][1] * slant) * down * down,
        fall.cross(along) * (SWAY[1][0] + SWAY[1][1] * slant) * down,
    ];
    let side = s.side.clamp(4.0, 1024.0);
    let steps = 2.0 * texels / SHELTER_CELLS / drip_edge_texels(side, texels);
    let [x, y] = [0, 1].map(|i| view.row(i).truncate().normalize());
    Some(axes.map(|a| {
        let lean = Vec2::new(a.dot(x), a.dot(y));
        (lean * steps).round() / steps * (4.0 * s.reach / side)
    }))
}

/// The map's views over its near one: [`SHELTERS`] of them, or the first two
/// without [`sway`]. Those the rain sways to are twice as wide as the near one,
/// in a quarter of a layer each ([`quarter`]), and lean about the camera's cell.
pub(crate) fn shelter_views(near: glam::Mat4, sway: Option<[Vec2; 2]>) -> Vec<glam::Mat4> {
    let leaning = |by: Vec2| {
        let mut m = glam::Mat4::from_scale(Vec3::new(0.5, 0.5, 1.0));
        m.z_axis.x = -0.5 * by.x;
        m.z_axis.y = -0.5 * by.y;
        m.w_axis.x = 0.25 * by.x;
        m.w_axis.y = 0.25 * by.y;
        m * near
    };
    let ways = sway.map(|[a, b]| [a, -a, b, -b].map(leaning));
    [near, outer_shelter(near)]
        .into_iter()
        .chain(ways.into_iter().flatten())
        .collect()
}

/// Where view `i` lies, `map` texels a layer: how many layers after the first,
/// its corner there and its side.
pub(crate) fn quarter(i: usize, map: u32) -> (u32, [u32; 2], u32) {
    if i < 2 {
        return (i as u32, [0; 2], map);
    }
    let (half, k) = (map / 2, i as u32 - 2);
    (2, [k % 2 * half, k / 2 * half], half)
}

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

/// Where what moves lies in each view of the map, in its texels; `None`
/// outside one.
pub(crate) type Reach = [Option<[Vec2; 2]>; SHELTERS];

/// The box round `spheres` in each of `views` of the map ([`shelter_views`]),
/// in the view's texels (`map` a layer's side).
pub(crate) fn shelter_reach(views: &[glam::Mat4], map: u32, spheres: &[(Vec3, f32)]) -> Reach {
    let mut reach = [None; SHELTERS];
    for (i, view) in views.iter().enumerate() {
        reach[i] = view_reach(*view, quarter(i, map).2, spheres);
    }
    reach
}

fn view_reach(view: glam::Mat4, map: u32, spheres: &[(Vec3, f32)]) -> Option<[Vec2; 2]> {
    let scale = Vec2::new(
        view.row(0).truncate().length(),
        view.row(1).truncate().length(),
    );
    let map = map as f32;
    let texel = |p: Vec2| (p * Vec2::new(0.5, -0.5) + 0.5) * map;
    let [a, b] = (spheres.iter())
        .map(|&(c, r)| {
            let at = view.project_point3(c).truncate();
            [at - r * scale, at + r * scale]
        })
        .reduce(|[a, b], [c, d]| [a.min(c), b.max(d)])?
        .map(texel);
    // Two texels round, for the raster's edge.
    let (lo, hi) = (a.min(b) - 2.0, a.max(b) + 2.0);
    let [lo, hi] = [lo, hi].map(|p| p.clamp(Vec2::ZERO, Vec2::splat(map)));
    hi.cmpgt(lo).all().then_some([lo, hi])
}

/// A square of a layer, in texels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Square {
    pub corner: [u32; 2],
    pub side: u32,
}

impl Square {
    /// The least square of a layer `map` texels wide, `least` at least, with
    /// room round `reach` for it to move in; `None` where that is most of
    /// the layer, which then costs less drawn whole than kept.
    fn round([lo, hi]: [Vec2; 2], least: u32, map: u32) -> Option<Square> {
        let side = ((hi - lo).max_element() * 1.5).max(64.0).ceil() as u32;
        let side = side.next_power_of_two().max(least);
        (side <= map / 2).then(|| {
            let corner = (lo + hi - side as f32) * 0.5;
            let corner = corner.max(Vec2::ZERO).as_uvec2();
            Square {
                corner: corner.min(glam::UVec2::splat(map - side)).to_array(),
                side,
            }
        })
    }

    fn holds(&self, [lo, hi]: [Vec2; 2]) -> bool {
        let corner = glam::UVec2::from(self.corner).as_vec2();
        lo.cmpge(corner).all() && hi.cmple(corner + self.side as f32).all()
    }

    /// It in the layer its view lies in from `corner` ([`quarter`]).
    pub(crate) fn within(&self, corner: [u32; 2]) -> Square {
        Square {
            corner: [self.corner[0] + corner[0], self.corner[1] + corner[1]],
            ..*self
        }
    }

    pub(crate) fn rect(&self) -> [u32; 4] {
        [self.corner[0], self.corner[1], self.side, self.side]
    }
}

/// What a frame does for one view of the shelter map, and the squares it
/// puts back and draws what moves in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LayerPlan {
    pub plan: Plan,
    pub back: Option<Square>,
    pub over: Option<Square>,
}

/// What the shelter map's views hold: what stands still,
/// drawn once, and over it what moves, in a square of each layer whose
/// still casters are kept (shadow_keep.rs). A frame in which something
/// moved puts that square back and draws the moving casters again; one
/// that leaves its square has another kept round it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Held {
    /// The keys of all they show and of what stands still of it
    /// (shadow_inputs.rs).
    pub all: u64,
    pub still: u64,
    squares: [Option<Square>; SHELTERS],
    /// What moves is among what stands still, nothing kept under it: it
    /// reached too far for that, or came to rest.
    whole: bool,
}

impl Held {
    /// What the first `views` of the map hold after a frame, and what it draws
    /// for that: `reach`, where in each what moves lies (`map` texels a
    /// layer's side); `None` where no bounds tell.
    pub(crate) fn next(
        last: Option<Held>,
        [all, still]: [u64; 2],
        reach: Option<Reach>,
        map: u32,
        views: usize,
    ) -> (Held, [LayerPlan; SHELTERS]) {
        if let Some(mut l) = last.filter(|l| l.all == all) {
            l.whole |= l.still != still;
            l.still = still;
            return (l, Default::default());
        }
        let last = last.filter(|l| l.still == still && !l.whole);
        let whole = || {
            let held = Held {
                all,
                still,
                squares: [None; SHELTERS],
                whole: true,
            };
            let plan = LayerPlan {
                plan: Plan::ALL,
                ..Default::default()
            };
            let plans = std::array::from_fn(|i| if i < views { plan } else { Default::default() });
            (held, plans)
        };
        let Some(reach) = reach else { return whole() };
        let mut squares = [None; SHELTERS];
        let mut plans = [LayerPlan::default(); SHELTERS];
        for i in 0..views {
            let side = quarter(i, map).2;
            let back = last.and_then(|l| l.squares[i]);
            let over = match (reach[i], back) {
                (None, _) => None,
                (Some(r), Some(b)) if b.holds(r) => back,
                (Some(r), _) => match Square::round(r, back.map_or(0, |b| b.side), side) {
                    None => return whole(),
                    // (A wider one is another texture, without what this
                    // one kept.)
                    Some(o) if back.is_some_and(|b| b.side != o.side) => {
                        return Held::next(None, [all, still], Some(reach), map, views);
                    }
                    over => over,
                },
            };
            squares[i] = over;
            plans[i] = LayerPlan {
                plan: Plan {
                    draw_static: last.is_none(),
                    save: over.is_some() && over != back,
                    restore: back.is_some() && over != back,
                    overlay: over.is_some(),
                },
                back,
                over,
            };
        }
        let held = Held {
            all,
            still,
            squares,
            whole: false,
        };
        (held, plans)
    }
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
            sways: false,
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
    fn rain_that_grows_turns_the_map_in_steps_too_small_to_see() {
        let mut way: Option<Vec3> = None;
        let (mut turns, mut furthest) = (0, 0.0_f32);
        for n in 0..=500 {
            // Slanted 45 degrees at first, then ever steeper.
            let fall = Vec3::new(1.0, -1.0 - 0.002 * n as f32, 0.0).normalize();
            let rain = Shelter {
                side: 64.0,
                fall,
                reach: SHELTER_REACH,
                still: false,
                sways: false,
            };
            let now = rain.held(way).fall;
            // Where the shade of a roof 20 m up lies.
            let foot = |f: Vec3| 20.0 * f.x / -f.y;
            furthest = furthest.max((foot(now) - foot(fall)).abs());
            turns += u32::from(way.is_some_and(|was| was != now));
            way = Some(now);
        }
        assert!(furthest < DRIP_EDGE / 5.0, "{furthest} m off");
        assert!((100..200).contains(&turns), "{turns} views of 500");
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
                sways: false,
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

    #[test]
    fn what_moves_is_drawn_in_a_square_that_follows_it() {
        let at = |x: f32, r: f32| {
            let near = [Vec2::new(x - r, 500.0 - r), Vec2::new(x + r, 500.0 + r)];
            let mut reach = [None; SHELTERS];
            reach[0] = Some(near);
            Some(reach)
        };
        let flags = |(_, plans): &(Held, [LayerPlan; SHELTERS])| {
            let p = plans[0].plan;
            [p.draw_static, p.restore, p.save, p.overlay]
        };
        let map = 4096;
        let first = Held::next(None, [1, 9], at(500.0, 60.0), map, 2);
        assert_eq!(flags(&first), [true, false, true, true]);
        assert!(first.1[1].plan.draw_static && !first.1[1].plan.overlay);
        let same = Held::next(Some(first.0), [1, 9], at(500.0, 60.0), map, 2);
        assert_eq!(same, (first.0, Default::default()));
        let near = Held::next(Some(first.0), [2, 9], at(510.0, 60.0), map, 2);
        assert_eq!(flags(&near), [false, false, false, true]);
        let far = Held::next(Some(near.0), [3, 9], at(2000.0, 60.0), map, 2);
        assert_eq!(flags(&far), [false, true, true, true]);
        assert_eq!(far.1[0].back, near.1[0].over);
        assert!(far.1[0].over.unwrap().corner[0] > 1500);
        // At the map's edge, wider than its texture, and too wide to keep.
        let edge = Held::next(Some(far.0), [4, 9], at(4060.0, 36.0), map, 2);
        assert_eq!(edge.1[0].over.unwrap().corner[0] + 256, map);
        let wide = Held::next(Some(far.0), [4, 9], at(500.0, 400.0), map, 2);
        assert_eq!(flags(&wide), [true, false, true, true]);
        for reach in [at(2000.0, 1500.0), None] {
            let whole = Held::next(Some(far.0), [4, 9], reach, map, 2);
            assert_eq!([0, 1].map(|i| whole.1[i].plan), [Plan::ALL; 2]);
            let then = Held::next(Some(whole.0), [5, 9], at(500.0, 60.0), map, 2);
            assert_eq!(flags(&then), [true, false, true, true]);
        }
        // Gone, the ground comes back; at rest, it is drawn already, and
        // what moves next is not drawn over what was kept without it.
        let gone = Held::next(Some(far.0), [4, 9], Some([None; SHELTERS]), map, 2);
        assert_eq!(flags(&gone), [false, true, false, false]);
        let rests = Held::next(Some(far.0), [3, 7], Some([None; SHELTERS]), map, 2);
        assert_eq!(rests.1, [LayerPlan::default(); SHELTERS]);
        let next = Held::next(Some(rests.0), [5, 7], at(500.0, 60.0), map, 2);
        assert_eq!(flags(&next), [true, false, true, true]);
    }
}
