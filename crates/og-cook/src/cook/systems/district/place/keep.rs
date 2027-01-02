//! A castle's keep: a great hall open to its roof, over that a storey no one
//! gets to yet and a platform, a turret at each corner and all of it battlemented, laid of the
//! castle's own stone. In its own frame its front looks to +z; the door is
//! at the hall's low end, the dais at its high one, and another seed has
//! them the other way about. What stands in the hall is of the [`Kit`].
use super::castle::Block;
use super::hewn::{FLAGS, Mass, join};
use super::rampart::{CORNER, MERLON, PARAPET, SLIT, boxed, crenels, cut, deck, lay, plain, up};
use super::settlement::Settlement;
use super::vault::{self, Place};
use super::*;
use og_core::hash::splitmix64;
use og_shape::generators::building::{Leaf, LeafMake};
use og_shape::generators::masonry::{self, Face};
use std::f64::consts::{FRAC_PI_2, PI};

/// Its width along its front and its depth, its turrets' outer faces.
pub(super) const SIZE: [f64; 2] = [17.0, 12.0];
/// A turret's side, and how far the walls stand in from the turrets' faces.
const TURRET: f64 = 2.4;
const BACK: f64 = 0.4;
/// The walls' thickness.
const THICK: f64 = 1.2;
/// The floor, the platform over all of it and the turrets' own: it is seen over
/// the gatehouse from before the gate.
pub(super) const FLOOR: f64 = 0.06;
const TOP: f64 = 18.0;
const LOOKOUT: f64 = 22.0;
/// Over all of it that one can stand on.
pub(super) const HIGH: f64 = LOOKOUT + 6.0;
/// Half the hall, from wall to wall.
const HALL: DVec2 = DVec2::new(SIZE[0] / 2.0 - BACK - THICK, SIZE[1] / 2.0 - BACK - THICK);
/// Where the roof comes down on the walls, and its ridge.
const EAVES: f64 = 7.2;
const RIDGE: f64 = 11.2;
/// How far apart the roof's trusses are: two bays to either side.
const BAY: f64 = HALL.x / 2.0;
/// The door, and how far from the middle it is.
const DOOR: [f64; 2] = [1.6, 2.9];
const DOOR_AT: f64 = 5.0;
/// A window of the hall, and how high its sill is: over a head.
const LANCET: [f64; 2] = [0.45, 2.4];
const SILL: f64 = 4.0;
/// The dais: where its step and it begin, and its height.
const DAIS: [f64; 2] = [3.75, 4.1];
const RAISED: f64 = 0.32;
/// The fireplace: how far from the middle, its breast's width and depth over
/// it, and where that begins and ends.
const FIRE_AT: f64 = -0.5;
const BREAST: [[f64; 2]; 2] = [[2.8, 0.8], [1.3, 0.3]];
const FLUE: [f64; 2] = [2.08, 5.6];

/// Its stone and timber: the walls with all that is fast to them, and each
/// turret about its middle.
pub(super) struct Shell {
    pub walls: Mass,
    pub turrets: Vec<(DVec2, Mass)>,
}

/// The faces of a rectangle from `-half` to `half` about `at`: its front,
/// its right, its back and its left.
fn about(at: DVec2, half: DVec2) -> Vec<Face> {
    let corners = [[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]]
        .map(|c| plain(at + half * DVec2::from(c)));
    (masonry::faces(&corners, 0.7).into_iter())
        .map(|(_, f)| f)
        .collect()
}

/// A colour's shade of `key`'s, for a timber or a cloth.
fn shade(key: u64) -> f32 {
    0.78 + 0.22 * og_core::hash::unit24_of64(splitmix64(key))
}

/// Appends a timber from `a` to `b`, `wide` by `deep`.
fn timber(m: &mut Mesh, [a, b]: [DVec3; 2], [wide, deep]: [f64; 2], form: Form) {
    let along = (b - a).normalize();
    let level = if along.y.abs() > 0.999 {
        DVec3::X
    } else {
        DVec3::Y.cross(along).normalize()
    };
    let at = Place {
        foot: (a + b) / 2.0,
        turn: DQuat::from_mat3(&glam::DMat3::from_cols(level, along.cross(level), along)),
    };
    let half = DVec3::new(wide, deep, a.distance(b)) / 2.0;
    let mut own = Mesh::default();
    if form.is_life() {
        kit::cuboid(&mut own, DVec3::ZERO, half);
    } else {
        b::timber(&mut own, DVec3::ZERO, half, form);
    }
    let tone = shade(a.x.to_bits() ^ b.z.to_bits().rotate_left(17) ^ b.y.to_bits());
    own.colors = vec![[tone, tone, tone, 1.0]; own.positions.len()];
    for (p, n) in own.positions.iter_mut().zip(&mut own.normals) {
        *p = at.point(Vec3::from(*p).as_dvec3()).as_vec3().to_array();
        *n = (at.turn * Vec3::from(*n).as_dvec3()).as_vec3().to_array();
    }
    join(m, &own);
}

/// Appends a flat face over `c`, counter-clockwise about `n`, its uvs in
/// metres from the first corner: u to the second, v away from it.
fn sheet(m: &mut Mesh, c: [DVec3; 4], out: DVec3, color: [f32; 4]) {
    let n = (c[2] - c[0]).cross(c[3] - c[1]).normalize();
    let turned = n.dot(out) < 0.0;
    let n = if turned { -n } else { n };
    let u = (c[1] - c[0]).normalize();
    let v = (c[3] - c[0]).reject_from_normalized(u).normalize();
    let first = m.positions.len() as u32;
    for p in c {
        let d = p - c[0];
        m.positions.push(p.as_vec3().to_array());
        m.normals.push(n.as_vec3().to_array());
        m.uvs.push([d.dot(u) as f32, d.dot(v) as f32]);
        m.colors.push(color);
    }
    let order: [u32; 6] = if turned {
        [0, 2, 1, 0, 3, 2]
    } else {
        [0, 1, 2, 0, 2, 3]
    };
    m.indices.extend(order.map(|i| first + i));
}

/// The keep's own shape; `s` is 1 with its dais to the right and -1 to the
/// left as one looks out of its door.
pub(super) fn shell(s: f64, seed: u64, form: Form) -> Result<Shell, String> {
    let own = |n: u64| splitmix64(seed ^ n.wrapping_mul(0x5851_f42d_4c95_7f2d));
    let mut walls = Mass::new(form);
    let half = DVec2::from(SIZE) / 2.0;
    let outer = half - DVec2::splat(BACK);
    let mut faces = about(DVec2::ZERO, outer);
    let door = cut(outer.x - s * DOOR_AT, DOOR, 0.0, DOOR[0] / 2.0);
    faces[0].cuts.push(door);
    let light = |at: f64, tall: f64| cut(at, [LANCET[0], tall], SILL, LANCET[0] / 2.0);
    for x in [-1.5, -0.5, 0.5, 1.5].map(|b| b * BAY) {
        for f in [0, 2] {
            // None where the fire's breast goes up before it.
            if f == 0 || (x - s * FIRE_AT).abs() > BREAST[0][0] / 2.0 {
                let at = if f == 0 { outer.x + x } else { outer.x - x };
                faces[f].cuts.push(light(at, LANCET[1]));
            }
        }
    }
    // Over the dais three, the middle one the tallest.
    let high = if s > 0.0 { 1 } else { 3 };
    for (z, tall) in [(-1.15, LANCET[1]), (0.0, 3.6), (1.15, LANCET[1])] {
        faces[high].cuts.push(light(outer.y + z, tall));
    }
    // And slits high up, over the roof behind them.
    for (f, reach) in [(0, 5.17), (1, 3.0), (2, 5.17), (3, 3.0)] {
        let long = faces[f].points[0].distance(faces[f].points[1]);
        for at in [-reach, reach] {
            for y in [9.6, 14.2] {
                faces[f].cuts.push(cut(long / 2.0 + at, SLIT, y, 0.0));
            }
        }
    }
    lay(&mut walls, &faces, THICK, [-1.0, TOP], own(1))?;
    for f in &mut faces {
        f.cuts = crenels(f.points[0].distance(f.points[1]), TOP, CORNER);
    }
    lay(&mut walls, &faces, PARAPET, [TOP, TOP + MERLON], own(2))?;
    // A foot all round, and a buttress up the middle of either long side.
    let proud = outer + DVec2::splat(0.22);
    let mut foot = about(DVec2::ZERO, proud);
    let way = cut(proud.x - s * DOOR_AT, DOOR, 0.0, 0.0);
    foot[0].cuts.push(way);
    lay(&mut walls, &foot, 0.5, [-1.0, 0.95], own(3))?;
    for (k, side) in [-1.0, 1.0].into_iter().enumerate() {
        let middle = DVec2::new(0.0, side * (half.y - 0.4));
        let faces = about(middle, DVec2::new(0.7, 0.4));
        let key = own(4 + k as u64);
        lay(&mut walls, &faces, 0.4, [-1.0, TOP - 0.7], key)?;
        let lo = up(middle - DVec2::new(0.74, 0.44), TOP - 0.7);
        let hi = up(middle + DVec2::new(0.74, 0.44), TOP - 0.55);
        let part = walls.parts.entry("masonry").or_default();
        vault::cut(part, &Place::new(DVec3::ZERO, 0.0), lo, hi, 0.02, form, key);
    }

    let level = |y: f64| Place::new(DVec3::Y * y, 0.0);
    let through = DVec2::new(DOOR[0] / 2.0, THICK / 2.0 + 0.1);
    let sill = DVec2::new(-s * DOOR_AT, outer.y - THICK / 2.0 + 0.1);
    deck(&mut walls, &level(FLOOR), [-HALL, HALL], 0.3, own(6));
    let sill = [sill - through, sill + through];
    deck(&mut walls, &level(FLOOR), sill, 0.1, own(7));
    let inside = outer - DVec2::splat(THICK - 0.1);
    deck(&mut walls, &level(TOP), [-inside, inside], 0.3, own(11));
    dais(&mut walls, s, own(8));
    breast(&mut walls, s, own(9));
    roof(&mut walls);
    banners(&mut walls, s, own(10));

    let mut turrets = Vec::new();
    for (k, c) in [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)]
        .map(DVec2::from)
        .into_iter()
        .enumerate()
    {
        let mut mass = Mass::new(form);
        let at = c * (half - DVec2::splat(TURRET / 2.0));
        let mut faces = about(at, DVec2::splat(TURRET / 2.0));
        // Slits in its two outer faces.
        let outward = [if c.y > 0.0 { 0 } else { 2 }, if c.x > 0.0 { 1 } else { 3 }];
        for f in outward {
            for y in [5.2, 11.0, 17.2] {
                faces[f].cuts.push(cut(TURRET / 2.0, SLIT, y, 0.0));
            }
        }
        let key = own(20 + k as u64);
        lay(&mut mass, &faces, 0.5, [-1.0, LOOKOUT], key)?;
        for f in &mut faces {
            f.cuts = crenels(TURRET, LOOKOUT, CORNER);
        }
        let y = [LOOKOUT, LOOKOUT + MERLON];
        lay(&mut mass, &faces, PARAPET, y, key ^ 1)?;
        let inside = DVec2::splat(TURRET / 2.0 - 0.4);
        let area = [at - inside, at + inside];
        deck(&mut mass, &level(LOOKOUT), area, 0.3, key ^ 2);
        turrets.push((at, mass));
    }
    Ok(Shell { walls, turrets })
}

/// The raised end of the hall, a step before it.
fn dais(mass: &mut Mass, s: f64, key: u64) {
    let form = mass.form;
    let level = |y: f64| Place::new(DVec3::Y * y, 0.0);
    let mut edge = |[from, to]: [f64; 2], top: f64, key: u64| {
        let n = (2.0 * HALL.y / 1.1).round();
        for i in 0..n as usize {
            let z = |i: usize| HALL.y * (2.0 * i as f64 / n - 1.0);
            let (a, b) = (DVec2::new(s * from, z(i)), DVec2::new(s * to, z(i + 1)));
            let part = mass.parts.entry("flight").or_default();
            let (lo, hi) = (up(a.min(b), 0.0), up(a.max(b), top));
            vault::cut(part, &level(0.0), lo, hi, 0.014, form, key ^ i as u64);
        }
        let (a, b) = (DVec2::new(s * from, -HALL.y), DVec2::new(s * to, HALL.y));
        let solid = boxed(&level(0.0), [up(a.min(b), 0.0), up(a.max(b), top)]);
        join(&mut mass.solid, &solid);
    };
    edge(DAIS, FLOOR + RAISED / 2.0, key);
    let back = DAIS[1] + 0.4;
    edge([DAIS[1], back], FLOOR + RAISED, key ^ 64);
    let (a, b) = (
        DVec2::new(s * back, -HALL.y),
        DVec2::new(s * HALL.x, HALL.y),
    );
    let area = [a.min(b), a.max(b)];
    deck(mass, &level(FLOOR + RAISED), area, RAISED, key ^ 128);
}

/// The stone over the fire, drawn in to its flue as it goes up the wall.
fn breast(mass: &mut Mass, s: f64, key: u64) {
    let form = mass.form;
    let behind = vault::recess(form, 0.012);
    const COURSE: f64 = 0.32;
    let rows = ((FLUE[1] - FLUE[0]) / COURSE).round();
    let at = |t: f64| {
        let [[w0, d0], [w1, d1]] = BREAST;
        (
            (w0 + (w1 - w0) * t) / 2.0,
            d0 + (d1 - d0) * t,
            FLUE[0] + (FLUE[1] - FLUE[0]) * t,
        )
    };
    let p = |x: f64, y: f64, z: f64| DVec3::new(s * FIRE_AT + x, y, z - HALL.y);
    let mut n = key;
    let mut next = || {
        n = splitmix64(n);
        n
    };
    // The front and the two sides of it between two heights, `by` within.
    let sides = |t: [f64; 2], by: f64| {
        let [(w0, d0, y0), (w1, d1, y1)] = t.map(at).map(|(w, d, y)| (w - by, d - by, y));
        [
            (
                [p(-w0, y0, d0), p(w0, y0, d0), p(w1, y1, d1), p(-w1, y1, d1)],
                DVec3::Z,
            ),
            (
                [p(w0, y0, d0), p(w0, y0, 0.0), p(w1, y1, 0.0), p(w1, y1, d1)],
                DVec3::X,
            ),
            (
                [
                    p(-w0, y0, 0.0),
                    p(-w0, y0, d0),
                    p(-w1, y1, d1),
                    p(-w1, y1, 0.0),
                ],
                DVec3::NEG_X,
            ),
        ]
    };
    for (c, out) in sides([0.0, 1.0], behind) {
        let mortar = mass.parts.entry("mortar").or_default();
        sheet(mortar, c, out, [1.0; 4]);
        sheet(&mut mass.solid, c, out, [1.0; 4]);
    }
    for r in 0..rows as usize {
        let t = [r, r + 1].map(|r| r as f64 / rows);
        let stones = mass.parts.entry("masonry").or_default();
        for (k, (c, out)) in sides(t, 0.0).into_iter().enumerate() {
            // Broken joints: every other course begins with half a stone.
            let long = c[0].distance(c[1]);
            let n = if k == 0 {
                (long / 0.7).round().max(2.0)
            } else {
                1.0
            };
            let mut ends = vec![0.0];
            let shift = if r % 2 == 0 { 0.0 } else { 0.5 };
            ends.extend((1..=n as usize).map(|i| (i as f64 - shift) / n));
            ends.push(1.0);
            ends.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
            if k > 0 {
                ends = vec![0.0, 1.0];
            }
            for e in ends.windows(2) {
                let low = |t: f64| c[0].lerp(c[1], t);
                let high = |t: f64| c[3].lerp(c[2], t);
                let q = [low(e[0]), low(e[1]), high(e[1]), high(e[0])];
                vault::set(stones, q, out, FLAGS, form, next());
            }
        }
    }
    // A moulded shelf of stone closes it over the flue.
    let (w, d, y) = at(1.0);
    let foot = Place::new(p(0.0, y, 0.0), 0.0);
    let (lo, hi) = (
        DVec3::new(-w - 0.05, 0.0, -0.1),
        DVec3::new(w + 0.05, 0.14, d + 0.05),
    );
    let part = mass.parts.entry("masonry").or_default();
    vault::cut(part, &foot, lo, hi, 0.015, form, next());
}

/// The roof over the hall, its trusses bare to the floor: each a tie across
/// it, a king post, two rafters and the braces that come down on the walls.
fn roof(mass: &mut Mass) {
    let form = mass.form;
    let pitch = DVec2::new(HALL.y, EAVES - RIDGE).normalize();
    let long = HALL.x + 0.2;
    let mut oak = Mesh::default();
    let mut put = |a: DVec3, b: DVec3, size| timber(&mut oak, [a, b], size, form);
    for side in [-1.0, 1.0] {
        // `t` metres down the slope from the ridge and `under` its boards.
        let on = |x: f64, t: f64, under: f64| {
            let p = DVec2::new(0.0, RIDGE) + pitch * t + DVec2::new(pitch.y, -pitch.x) * under;
            DVec3::new(x, p.y, side * p.x)
        };
        let slope = DVec2::new(HALL.y, EAVES - RIDGE).length();
        // Boards along the hall.
        let mut boards = Mesh::default();
        let (a, b) = (on(0.0, 0.0, 0.03), on(0.0, slope + 0.2, 0.03));
        timber(&mut boards, [a, b], [2.0 * long, 0.06], Form::default());
        boards.colors.fill([1.0; 4]);
        mass.add("floor", &boards, true);
        let n = (2.0 * HALL.x / 0.62).round();
        for i in 0..n as usize {
            let x = HALL.x * ((2.0 * i as f64 + 1.0) / n - 1.0);
            put(on(x, 0.0, 0.13), on(x, slope + 0.1, 0.13), [0.1, 0.14]);
        }
        for t in [0.36, 0.7] {
            put(
                on(-long, slope * t, 0.3),
                on(long, slope * t, 0.3),
                [0.18, 0.2],
            );
        }
        let plate = |x: f64| DVec3::new(x, EAVES - 0.14, side * (HALL.y - 0.12));
        put(plate(-long), plate(long), [0.26, 0.24]);
        for x in [-BAY, 0.0, BAY] {
            put(on(x, 0.15, 0.36), on(x, slope - 0.05, 0.36), [0.22, 0.3]);
            let wall = side * (HALL.y - 0.13);
            put(
                DVec3::new(x, 5.25, wall),
                DVec3::new(x, 6.75, wall),
                [0.22, 0.22],
            );
            let (foot, head) = (
                DVec3::new(x, 5.45, side * (HALL.y - 0.2)),
                DVec3::new(x, 6.75, side * (HALL.y - 1.65)),
            );
            put(foot, head, [0.16, 0.24]);
            let strut = on(x, slope * 0.53, 0.5);
            put(DVec3::new(x, 7.3, side * 0.08), strut, [0.15, 0.17]);
        }
    }
    let high = DVec3::Y * (RIDGE - 0.22);
    put(high - DVec3::X * long, high + DVec3::X * long, [0.16, 0.34]);
    for x in [-BAY, 0.0, BAY] {
        let tie = DVec3::new(x, 6.92, 0.0);
        let reach = DVec3::Z * (HALL.y + 0.25);
        put(tie - reach, tie + reach, [0.3, 0.36]);
        put(tie, DVec3::new(x, RIDGE - 0.3, 0.0), [0.24, 0.24]);
    }
    mass.add("frame", &oak, false);
    for x in [-BAY, 0.0, BAY] {
        for (side, yaw) in [(-1.0, 0.0), (1.0, PI)] {
            let at = Place::new(DVec3::new(x, 5.25, side * HALL.y), yaw);
            let stone = mass.parts.entry("pillar").or_default();
            vault::corbel(stone, &at, form, splitmix64(x.to_bits() ^ yaw.to_bits()));
        }
    }
}

/// Cloth of one house's colours on the walls: between the windows and beside
/// those over the dais.
fn banners(mass: &mut Mass, s: f64, key: u64) {
    /// The field's and the charge's colours.
    const HOUSES: [[[f32; 3]; 2]; 4] = [
        [[0.27, 0.022, 0.018], [0.52, 0.3, 0.05]],
        [[0.022, 0.045, 0.19], [0.52, 0.3, 0.05]],
        [[0.02, 0.09, 0.04], [0.55, 0.5, 0.4]],
        [[0.035, 0.032, 0.032], [0.5, 0.06, 0.03]],
    ];
    let colors = HOUSES[(key % 4) as usize];
    let (out, down) = (HALL.y - 0.02, 4.75);
    let mut all = vec![
        (DVec3::new(s * HALL.x, 7.0, -2.35), -s * FRAC_PI_2, 3.6),
        (DVec3::new(s * HALL.x, 7.0, 2.35), -s * FRAC_PI_2, 3.6),
    ];
    for x in [-BAY, 0.0, BAY] {
        all.push((DVec3::new(x, down, out), PI, 2.3));
        if (x - s * FIRE_AT).abs() > BREAST[0][0] / 2.0 + 0.6 {
            all.push((DVec3::new(x, down, -out), 0.0, 2.3));
        }
    }
    for (n, (top, yaw, tall)) in all.into_iter().enumerate() {
        let at = Place::new(top, yaw);
        let iron = mass.parts.entry("iron").or_default();
        let ends = [-0.66, 0.66].map(|x| at.point(DVec3::new(x, 0.0, 0.07)));
        vault::rod(iron, ends[0], ends[1], 0.016);
        for x in [-0.58, 0.58] {
            let [a, b] = [-0.05, 0.07].map(|z| at.point(DVec3::new(x, 0.0, z)));
            vault::rod(iron, a, b, 0.012);
        }
        let cloth = mass.parts.entry("cloth").or_default();
        banner(cloth, &at, tall, colors, splitmix64(key ^ n as u64));
    }
}

/// Appends a banner that hangs from `at` and faces its +z: a border and a
/// cross on its field, its foot cut to a point.
fn banner(m: &mut Mesh, at: &Place, tall: f64, [field, charge]: [[f32; 3]; 2], key: u64) {
    const WIDE: f64 = 1.1;
    const COLUMNS: usize = 22;
    let rows = (tall / 0.1).round() as usize;
    let phase = f64::from(og_core::hash::unit24_of64(key)) * 6.0;
    // Folds deepen as it falls free of its rod.
    let hangs = |x: f64, t: f64| {
        let wave = og_core::math::double::sin_cos(x * 11.0 + phase + t * 1.7).0;
        let point = 0.3 * (1.0 - (2.0 * x / WIDE).abs());
        DVec3::new(x, -t * (tall - 0.3 + point), 0.08 + 0.028 * t * wave)
    };
    let p = |i: usize, j: usize| {
        let x = WIDE * (i as f64 / COLUMNS as f64 - 0.5);
        at.point(hangs(x, j as f64 / rows as f64))
    };
    for j in 0..rows {
        for i in 0..COLUMNS {
            let side = (i.min(COLUMNS - 1 - i)).min(j);
            let (x, y) = (i as f64 + 0.5 - COLUMNS as f64 / 2.0, j as f64 - 9.0);
            let cross = (x.abs() < 2.0 && y.abs() < 6.0) || (y.abs() < 1.6 && x.abs() < 6.0);
            let [r, g, b] = if side == 1 || cross { charge } else { field };
            let c = [p(i, j + 1), p(i + 1, j + 1), p(i + 1, j), p(i, j)];
            let out = at.turn * DVec3::Z;
            let first = m.uvs.len();
            sheet(m, c, out, [r, g, b, 1.0]);
            sheet(m, c, -out, [r, g, b, 1.0]);
            for (k, uv) in m.uvs[first..].iter_mut().enumerate() {
                let (a, b) = [(i, j + 1), (i + 1, j + 1), (i + 1, j), (i, j)][k % 4];
                *uv = [a as f32 * 0.05, b as f32 * 0.1];
            }
        }
    }
}

/// The things of the hall, where each is and which way it faces.
fn things(s: f64) -> Vec<(&'static str, DVec3, f64)> {
    let at = |x: f64, y: f64, z: f64| DVec3::new(s * x, y, z);
    let mut out = vec![
        ("fireplace", at(FIRE_AT, FLOOR, 0.58 - HALL.y), 0.0),
        ("chest", at(-HALL.x + 0.35, FLOOR, -1.2), s * FRAC_PI_2),
        ("barrel", at(-HALL.x + 0.4, FLOOR, 0.9), 0.0),
        ("barrel", at(-HALL.x + 0.42, FLOOR, 1.6), 0.0),
    ];
    // Two rows of tables down the hall.
    for z in [-1.15, 1.65] {
        for x in [-2.62, -0.5, 1.62] {
            out.push(("trestle", at(x, FLOOR, z), 0.0));
            out.push(("bench", at(x, FLOOR, z - 0.68), 0.0));
            out.push(("bench", at(x, FLOOR, z + 0.68), PI));
        }
    }
    // The high table, and who sits at it with their backs to the wall.
    let (on, hallward) = (FLOOR + RAISED, -s * FRAC_PI_2);
    for z in [-1.06, 1.06] {
        out.push(("trestle", at(4.88, on, z), hallward));
    }
    out.push(("highseat", at(5.68, on, 0.0), hallward));
    for z in [-1.7, -0.85, 0.85, 1.7] {
        out.push(("chair", at(5.62, on, z), hallward));
    }
    for (x, z) in [(-0.75 * HALL.x, -1.0), (2.3, -1.0), (-1.6, 1.0), (1.8, 1.0)] {
        let yaw = if z < 0.0 { 0.0 } else { PI };
        out.push(("torch", at(x, 2.5, z * HALL.y), yaw));
    }
    for x in [-BAY, BAY] {
        out.push(("corona", at(x, HUNG, 0.0), 0.0));
    }
    out
}

/// How high a corona hangs from its chain.
const HUNG: f64 = 5.3;

/// Stands the keep where `b` is.
pub(super) fn raise(all: &mut Settlement<'_>, b: &Block, seed: u64) -> Result<(), String> {
    let s = if seed & 1 == 0 { 1.0 } else { -1.0 };
    let to = Move {
        to: up(b.at, 0.0),
        yaw: b.yaw,
    };
    let (rel, form) = (all.rel, all.form);
    let mut made = shell(s, seed, form)?;
    let iron = made.walls.parts.entry("iron").or_default();
    for x in [-BAY, BAY] {
        vault::chain(iron, DVec3::new(x, 6.74, 0.0), HUNG);
    }
    let mut entity = all.stand.mass("keep", &made.walls, DVec3::ZERO, seed)?;
    entity["components"]["og.Transform"] = json!({
        "position": to.to.as_vec3().to_array(), "quaternion": to.turn().as_quat().to_array(),
    });
    let mut children = vec![json!({
        "name": format!("{rel}/keep/probe"),
        "components": {
            "og.Transform": {"position": [0.0, RIDGE / 2.0, 0.0]},
            "og.Volume": {"size": [2.0 * HALL.x, RIDGE, 2.0 * HALL.y], "fade": 0.2},
            "og.ReflectionProbe": {"resolution": 128},
        },
    })];
    for (k, (at, mass)) in made.turrets.iter().enumerate() {
        let name = format!("keep-turret-{k}");
        children.push(all.stand.mass(&name, mass, up(*at, 0.0), seed)?);
    }
    // Its leaf is behind the arch, and opens against the end wall.
    let size = DVec3::new(DOOR[0] + 0.06, DOOR[1] + 0.05, 0.1);
    let hinge = DVec3::new(-s * (DOOR_AT + size.x / 2.0), FLOOR + 0.01, HALL.y - 0.08);
    let yaw = if s > 0.0 { 0.0 } else { PI };
    let leaf = Leaf::new(&LeafMake::default(), size, form, hinge, yaw);
    let links = all.stand.raiser.link;
    let name = format!("{rel}/keep/door-0");
    let door = (all.stand.raiser).door(&name, &leaf, s * 1.5, (seed, "it"), hinge)?;
    children.push(door);
    entity["children"] = json!(children);
    all.entities.push(entity);

    let own = all.kit(Make::Rustic, DENSITY)?;
    let kit = &all.kits[own].1;
    let corners = [[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]];
    let hall = b::Built {
        pieces: (things(s).into_iter())
            .map(|(name, position, yaw)| b::Piece {
                kind: kit.called(name).next().expect("a thing of the kit").0 as u32,
                position,
                yaw,
                width: 0.0,
                height: 0.0,
                storey: 0,
            })
            .collect(),
        rooms: vec![b::Room {
            storey: 0,
            room: 0,
            role: b::Role::Hall,
            floor: FLOOR,
            polygon: corners.map(|c| HALL * DVec2::from(c)).to_vec(),
        }],
        ..b::Built::default()
    };
    let inside = (all.stand).standing(&format!("{rel}/keep"), DENSITY, kit, &hall, seed);

    let (stations, goals) = super::stations(kit, &hall);
    let middle = DVec3::new(-s * 4.4, FLOOR, 0.25);
    let mut spots = Spots {
        rows: Vec::new(),
        reach: navmesh::Reach {
            start: middle.as_vec3(),
            goals,
        },
    };
    let area = json!({
        "role": "hall", "position": [0.0, FLOOR, 0.0], "sheltered": true,
        "size": [2.0 * HALL.x, RIDGE, 2.0 * HALL.y],
    });
    let areas = [("room", 1), ("spawn", 12)].map(|(kind, capacity)| {
        let mut values = area.clone();
        values["kind"] = json!(kind);
        values["capacity"] = json!(capacity);
        (format!("{kind}-0-0"), values)
    });
    for (id, mut values) in stations.into_iter().chain(areas) {
        values["building"] = json!(format!("{rel}/keep"));
        values["door"] = json!(name);
        values["link"] = json!(1);
        spots.rows.push(json!({"id": id, "values": values}));
    }
    spots.reach.goals.push(navmesh::Goal {
        what: "the hall".into(),
        at: vec![middle.as_vec3()],
        slack: 0.25,
    });
    to.spots(spots, "keep", "ward", links, &mut all.spots);
    let size = DVec3::new(SIZE[0], RIDGE, SIZE[1]);
    all.rooms("keep", inside, to, size)
}

/// How much stands and lies about in it.
const DENSITY: f64 = 0.8;
