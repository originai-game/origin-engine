//! Instances over a mesh: tufts on ledges, moss on a wall, rubble on a
//! stair, wherever its faces look the right way and a value at its vertices
//! allows. [`crate::place`] does the same over a terrain's heights.

use crate::ground;
use crate::place::{Band, Cluster, Placed};
use crate::region::{Field, Lattice};
use crate::solid::Solid;
use og_core::glam::Vec3;
use og_core::hash::{mix64, unit24_of64};
use og_core::math::{quat_from_axis_angle, quat_from_rotation_arc};
use std::collections::BTreeMap;

/// What is placed and where on the surface it can stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dress {
    pub kind: u16,
    pub tags: u32,
    pub seed: u32,
    /// The least distance between two (m).
    pub radius: f32,
    /// How steep the face may be (degrees: 0 level, 90 a wall, 180 a
    /// ceiling).
    pub slope: Band,
    /// Gathered into patches through the space the surface lies in.
    pub cluster: Option<Cluster>,
    pub scale: [f32; 2],
    /// 0 upright, 1 along the surface's way out.
    pub align: f32,
    /// The most it leans from there (rad), and its depth as a share of its
    /// scale.
    pub tilt: f32,
    pub sink: f32,
    /// The open height it needs straight above (m); 0: any will do.
    pub headroom: f32,
    /// Whether the surface is the ground itself, which cannot bury it.
    pub ground: bool,
}

/// What lies over a surface: bodies and the ground they stand in.
pub struct Cover {
    bodies: Solid,
    /// Whether nothing stands inside a body, whatever headroom it asks for.
    pub solid: bool,
    pub ground: Option<(Lattice, Field<f32>)>,
}

impl Cover {
    pub fn new(
        corners: Vec<[Vec3; 3]>,
        solid: bool,
        ground: Option<(Lattice, Field<f32>)>,
    ) -> Cover {
        Cover {
            bodies: Solid::new(corners),
            solid,
            ground,
        }
    }

    /// Whether a place is under the ground.
    fn buried(&self, at: Vec3) -> bool {
        self.ground.as_ref().is_some_and(|(lattice, heights)| {
            ground::value(lattice, heights, f64::from(at.x), f64::from(at.z))
                .is_some_and(|g| g.height > at.y)
        })
    }

    /// Whether less than `room` is open over a place. The way up out of a
    /// body leaves through a face that looks up: such a place is inside it,
    /// however roomy.
    fn low(&self, at: Vec3, normal: Vec3, room: f32) -> bool {
        (self.bodies.hit(at + normal * 1e-3, Vec3::Y, false))
            .is_some_and(|(far, t, _)| far < room || self.bodies.normal(t).y > 0.0)
    }
}

/// The most candidates a layer draws.
pub const MOST: usize = 1 << 22;

/// A place drawn on the surface.
struct Site {
    order: u64,
    at: Vec3,
    normal: Vec3,
    /// How far inside its patch, 0 the edge to 1.
    edge: f32,
    /// Whether the density leaves it.
    stands: bool,
}

/// Places `d` over triangles `corners`, as often as `density` says at each
/// one's corners (0 to 1; `None`: everywhere), at most as near each other as
/// its radius, and nowhere `cover` lies over. The surface is filled first and
/// thinned after, so as the density falls so does their number, and the rest
/// keep their places.
pub fn dress(
    corners: &[[Vec3; 3]],
    density: Option<&[[f32; 3]]>,
    cover: &Cover,
    d: &Dress,
) -> Result<Vec<Placed>, String> {
    let unit = |id: u64, k: u64| unit24_of64(mix64(id ^ k.wrapping_mul(0x9e37_79b9_7f4a_7c15)));
    // Some twenty draws for each that fits leave few gaps.
    let often = 16.0 / (d.radius * d.radius);
    let faces = |t: &[Vec3; 3]| {
        let cross = (t[1] - t[0]).cross(t[2] - t[0]);
        let normal = cross.try_normalize()?;
        let steep = og_core::math::acos(normal.y.clamp(-1.0, 1.0)).to_degrees();
        let share = d.slope.at(steep);
        (share > 0.0).then_some((0.5 * cross.length(), normal, share))
    };
    let area: f32 = corners.iter().filter_map(faces).map(|f| f.0).sum();
    if f64::from(area) * f64::from(often) > MOST as f64 {
        return Err(format!(
            "{area} m² at a radius of {} m draws more than {MOST} places; widen it or dress less at once",
            d.radius
        ));
    }
    let mut sites = Vec::new();
    for (k, t) in corners.iter().enumerate() {
        let Some((area, normal, steep)) = faces(t) else {
            continue;
        };
        let face = mix64(u64::from(d.seed) << 32 ^ k as u64);
        let count = (area * often + unit(face, 0)).floor() as u64;
        for i in 0..count {
            let id = mix64(face ^ (i + 1));
            let (mut u, mut v) = (unit(id, 1), unit(id, 2));
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            let good = density.map_or(1.0, |of| {
                let of = of[k];
                of[0] * (1.0 - u - v) + of[1] * u + of[2] * v
            });
            let at = t[0] + (t[1] - t[0]) * u + (t[2] - t[0]) * v;
            let edge = d.cluster.map_or(1.0, |c| {
                let [x, y, z] = (at / c.scale).to_array();
                let patch = 0.5 + 0.9 * og_core::noise::perlin3(d.seed ^ 0x9a7c, x, y, z);
                ((patch - c.threshold) / 0.2 + 0.5).clamp(0.0, 1.0)
            });
            sites.push(Site {
                order: mix64(id ^ 0x5eed),
                at,
                normal,
                edge,
                stands: unit(id, 3) < good * steep * edge,
            });
        }
    }
    sites.sort_by_key(|s| s.order);
    let mut taken: BTreeMap<[i32; 3], Vec<Vec3>> = BTreeMap::new();
    let cell = |p: Vec3| (p / d.radius).floor().as_ivec3().to_array();
    let mut placed = Vec::new();
    for s in sites {
        let [x, y, z] = cell(s.at);
        let close = (-1..=1)
            .flat_map(|i| (-1..=1).flat_map(move |j| (-1..=1).map(move |k| [x + i, y + j, z + k])))
            .filter_map(|c| taken.get(&c))
            .flatten()
            .any(|q| q.distance_squared(s.at) < d.radius * d.radius);
        if close {
            continue;
        }
        taken.entry([x, y, z]).or_default().push(s.at);
        if !s.stands
            || !d.ground && cover.buried(s.at)
            || (cover.solid || d.headroom > 0.0) && cover.low(s.at, s.normal, d.headroom)
        {
            continue;
        }
        let id = s.order;
        let scale = d.scale[0] + (d.scale[1] - d.scale[0]) * unit(id, 4) * s.edge;
        let up = Vec3::Y.lerp(s.normal, d.align).normalize_or(s.normal);
        let (sin, cos) = og_core::math::sin_cos(std::f32::consts::TAU * unit(id, 5));
        let lean = quat_from_axis_angle(Vec3::new(cos, 0.0, sin), d.tilt * unit(id, 6));
        let turn = quat_from_axis_angle(Vec3::Y, std::f32::consts::TAU * unit(id, 7));
        let rotation = (quat_from_rotation_arc(Vec3::Y, up) * lean * turn).normalize();
        let at = s.at - s.normal * (d.sink * scale);
        placed.push(Placed {
            at: at.as_dvec3().to_array(),
            rotation: rotation.to_array(),
            scale: [scale; 3],
            kind: d.kind,
            tags: d.tags,
        });
    }
    Ok(placed)
}
