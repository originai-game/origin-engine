//! Wild land (`file.place` of a `desert`): ground, rock, sand, plants, stones,
//! light and weather that belong together, from a seed. Its land is a
//! `file.terrain` like any other ([`Wild::land`]), so a village can lie on it;
//! its plants and stones are one instance set, as a village's are.

use super::village::{Draw, off, stations};
use super::*;
use crate::cook::source_schemas::world::place::{Land, Season};
use crate::cook::systems::district::terrain::Relief;
use og_core::math::double::{atan2, sin_cos};
use og_render_data::instances::{Instance, InstanceSet};
use std::f64::consts::{PI, TAU};

/// How high the stones of its level ground and of its scree stand, from the
/// lowest soil to the top of the tallest (m): drawn as high as they are lit, or
/// they look like hollows.
const STONES: [f64; 2] = [0.08, 0.1];
/// The layers of its land.
const PAVEMENT: u32 = 0;
const SAND: u32 = 1;
const GRAVEL: u32 = 2;
const ROCK: u32 = 3;
/// Metres between two samples of its ground.
const CELL_OF_LAND: f64 = 1.0;
/// Metres each way from its middle one walks, and enemies find their way.
const WALKED: f64 = 190.0;
/// Its navmesh's cells: open ground needs them no finer.
const CELL_WALKED: f64 = 0.25;

/// A table mountain: its middle, its radius, its height and its outline.
struct Mesa {
    at: DVec2,
    radius: f64,
    high: f64,
    ring: Vec<DVec2>,
}

/// Where everything of a wild land is.
pub(crate) struct Wild {
    size: f64,
    relief: f64,
    wet: f64,
    season: Season,
    density: f64,
    /// The bearing the wind blows to (degrees).
    wind: f64,
    /// A dry river's bed, from one edge to the other.
    bed: Vec<DVec2>,
    /// Which side of it the sand lies on: 1 its left, -1 its right.
    lee: f64,
    mesas: Vec<Mesa>,
    pub terrain: String,
}

/// Lays wild land `rel` out as `d` says.
pub(crate) fn plan(rel: &str, d: &PlaceInput) -> Result<Wild, String> {
    for (said, what) in [
        (d.size.is_some(), "size (its land has one: land.size)"),
        (d.storeys.is_some(), "storeys"),
        (d.rooms.is_some(), "rooms"),
        (d.make.is_some(), "make"),
        (d.materials.is_some(), "materials"),
        (d.plan.is_some(), "plan"),
        (d.fires.is_some(), "fires"),
        (!d.models.is_empty(), "models"),
    ] {
        if said {
            return Err(format!("a desert has no {what}"));
        }
    }
    let none = Land::default();
    let land = d.land.as_ref().unwrap_or(&none);
    let size = (land.size.unwrap_or(1024.0) / CELL_OF_LAND).round() * CELL_OF_LAND;
    let relief = land.relief.unwrap_or(0.5);
    let mut r = Draw::new(u64::from(d.seed.unwrap_or(0)), "desert");
    let half = size / 2.0;
    // The bed winds from one edge to the other, by the middle.
    let (s, c) = sin_cos(r.range(-0.45, 0.45));
    let waves = [
        (r.range(24.0, 40.0), 92.0),
        (r.range(7.0, 12.0), 37.0),
        (r.range(2.0, 4.0), 15.0),
    ]
    .map(|(high, long)| (high, long, r.range(0.0, TAU)));
    let n = (half * 1.3 / 6.0) as i32;
    let bed = (-n..=n)
        .map(|i| f64::from(i) * 6.0)
        .map(|x| {
            let z: f64 = (waves.iter())
                .map(|(high, long, at)| high * (sin_cos(x / long + at).0 - sin_cos(*at).0))
                .sum();
            DVec2::new(c * x - s * z, s * x + c * z)
        })
        .collect();
    let mut w = Wild {
        size,
        relief,
        wet: land.wetness.unwrap_or(0.1),
        season: land.season.unwrap_or(Season::Summer),
        density: d.density.unwrap_or(0.5),
        wind: r.range(50.0, 130.0),
        bed,
        lee: [-1.0, 1.0][r.below(2)],
        mesas: Vec::new(),
        terrain: format!("{rel}#terrain"),
    };
    w.raise(&mut r);
    Ok(w)
}

impl Wild {
    /// Its table mountains: most on the stony side of the bed, the first in
    /// sight of where one starts.
    fn raise(&mut self, r: &mut Draw) {
        let half = self.size / 2.0;
        let many = (1.0 + 7.0 * self.relief * (self.size / 1024.0)).round() as usize;
        for n in 0..many * 60 {
            if self.mesas.len() >= many || self.relief <= 0.0 {
                break;
            }
            let first = self.mesas.is_empty();
            let radius = match first {
                true => r.range(48.0, 62.0),
                false => r.range(22.0, 105.0),
            };
            let reach = match first {
                true => 200.0,
                false => half * (0.45 + 0.5 * n as f64 / (many * 60) as f64),
            };
            let at = DVec2::new(r.range(-reach, reach), r.range(-reach, reach));
            let high = (16.0 + 44.0 * self.relief) * (0.55 + 0.45 * (radius / 60.0).min(1.2));
            // Its scree lies out as far again as half its height.
            let clear = radius + high * 1.1;
            let near = off(&self.bed, at);
            let sandy = self.side(at) * self.lee > 0.0;
            if near < clear + 14.0
                || (first && (near > clear + 50.0 || sandy))
                || (sandy && r.unit() < 0.7)
                || at.abs().max_element() > half - clear
                || (self.mesas.iter())
                    .any(|m| m.at.distance(at) < m.radius + radius + 0.9 * (m.high + high))
            {
                continue;
            }
            // Longer one way than the other, and notched.
            let (turn, long) = (r.range(0.0, PI), r.range(1.1, 2.1));
            let waves: Vec<(f64, f64, f64)> = [
                (2.0, 0.07),
                (3.0, 0.12),
                (5.0, 0.1),
                (9.0, 0.06),
                (14.0, 0.035),
            ]
            .map(|(k, by)| (k, by * r.range(0.5, 1.3), r.range(0.0, TAU)))
            .to_vec();
            let (ts, tc) = sin_cos(turn);
            let ring = (0..72)
                .map(|i| {
                    let a = f64::from(i) * TAU / 72.0;
                    let (s, c) = sin_cos(a);
                    let by: f64 = waves
                        .iter()
                        .map(|(k, by, at)| by * sin_cos(k * a + at).0)
                        .sum();
                    let p = DVec2::new(c * long.sqrt(), s / long.sqrt()) * radius * (1.0 + by);
                    at + DVec2::new(tc * p.x - ts * p.y, ts * p.x + tc * p.y)
                })
                .collect();
            self.mesas.push(Mesa {
                at,
                radius,
                high,
                ring,
            });
        }
    }

    /// Which side of its bed `p` lies on: positive its left.
    fn side(&self, p: DVec2) -> f64 {
        let near = |w: &[DVec2]| p.distance_squared((w[0] + w[1]) / 2.0);
        let by = (self.bed.windows(2))
            .min_by(|a, b| near(a).total_cmp(&near(b)))
            .expect("a bed");
        (by[1] - by[0]).perp().dot(p - by[0])
    }

    /// How far `p` is from the nearest table mountain's foot; less than 0: on it.
    fn foot(&self, p: DVec2) -> f64 {
        (self.mesas.iter())
            .map(|m| {
                let ring: Vec<DVec2> = m.ring.iter().chain(&m.ring[..1]).copied().collect();
                let out = off(&ring, p);
                if inside(&m.ring, p, 0.0) {
                    -out
                } else {
                    out - 0.75 * m.high
                }
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// The textures of its land, by the suffix of each and what `file.surface`
    /// makes it of.
    pub fn surfaces(&self, seed: u32) -> Vec<(&'static str, Value)> {
        let rgb = |c: [f64; 3]| json!({"r": c[0], "g": c[1], "b": c[2]});
        let made = |pattern: &str, tile: f64, relief: f64, color: [f64; 3], n: u32| {
            json!({
                "pattern": pattern, "side": 1024, "size": {"x": tile, "y": tile}, "relief": relief,
                "color": rgb(color), "seed": seed.wrapping_add(n),
            })
        };
        vec![
            (
                "pavement",
                made("stony", 3.0, STONES[0], [0.37, 0.25, 0.16], 1),
            ),
            ("sand", made("sand", 2.0, 0.018, [0.5, 0.315, 0.17], 2)),
            (
                "gravel",
                made("stony", 3.4, STONES[1], [0.38, 0.235, 0.15], 3),
            ),
            ("rock", made("sandstone", 5.0, 0.12, [0.37, 0.185, 0.1], 4)),
            // What its loose stones are of, near enough to see the grain.
            (
                "block",
                made("sandstone", 1.2, 0.022, [0.34, 0.19, 0.115], 5),
            ),
        ]
    }

    /// Its ground, as `file.terrain` takes it.
    pub fn land(&self, rel: &str, seed: u32) -> Value {
        let xy = |p: &DVec2| json!({"x": p.x, "y": p.y});
        let polygon = |ring: &[DVec2]| json!({"kind": "polygon", "points": ring.iter().map(xy).collect::<Vec<_>>()});
        let bed = |width: f64| json!({"kind": "path", "width": width, "points": self.bed.iter().map(xy).collect::<Vec<_>>()});
        let raise = |area: Value, falloff: f64, by: f64| json!({"kind": "raise", "area": area, "falloff": falloff, "amount": by});
        // Each table mountain: scree lying against it, then its wall.
        let mut rock = Vec::new();
        for m in &self.mesas {
            rock.push(raise(polygon(&m.ring), m.high * 0.85, m.high * 0.34));
            rock.push(raise(polygon(&m.ring), 5.0, m.high * 0.66));
            // It lies in heaps under what fell last, not in one even skirt.
            let mut r = Draw::new(u64::from(seed), &format!("scree {} {}", m.at.x, m.at.y));
            let ring: Vec<DVec2> = m.ring.iter().chain(&m.ring[..1]).copied().collect();
            for (p, _) in stations(&ring, m.high * 0.8) {
                if r.unit() < 0.3 {
                    continue;
                }
                let out = (p - m.at).normalize_or_zero() * (m.high * r.range(0.45, 0.8));
                let wide = m.high * r.range(0.05, 0.14);
                let heap: Vec<DVec2> = (0..8)
                    .map(|k| {
                        let (s, c) = sin_cos(f64::from(k) * TAU / 8.0);
                        p + out + DVec2::new(c, s) * wide
                    })
                    .collect();
                // No steeper than loose stone lies.
                let skirt = m.high * r.range(0.25, 0.45);
                rock.push(raise(polygon(&heap), skirt, skirt * r.range(0.06, 0.15)));
            }
        }
        // The sand's half of the land.
        let out = self.size;
        let mut shore: Vec<DVec2> = (stations(&self.bed, 24.0).into_iter())
            .map(|(p, way)| p + way.perp() * (self.lee * 46.0))
            .collect();
        let (a, b) = (shore[0], shore[shore.len() - 1]);
        let away = (b - a).perp().normalize() * (self.lee * out);
        shore.extend([b + away, a + away]);
        let high = 3.5 + 11.0 * self.relief;
        // None on the tables: sand that high has blown on.
        let plain = 4.0 + 10.0 * self.relief;
        let dunes = json!({
            "kind": "dunes", "height": high, "wavelength": high * 10.5, "azimuth": self.wind,
            "sand": 0.85 - 0.45 * self.wet, "seed": seed.wrapping_add(11), "layer": SAND,
            "mask": {
                "areas": [polygon(&shore)], "falloff": 40, "maxSlope": 20, "slopeFade": 12,
                "maxHeight": plain, "heightFade": 4,
                "breakup": {"reach": 30, "wavelength": 120, "seed": seed},
            },
        });
        // Walls are the tables' alone, never a dune's or a bank's.
        let walls = json!({
            "areas": self.mesas.iter().map(|m| polygon(&m.ring)).collect::<Vec<_>>(), "falloff": 14,
            "minHeight": if self.mesas.is_empty() { 1e5 } else { -1e5 },
        });
        let side = (self.size / CELL_OF_LAND) as u32 + 1;
        let map = |name: &str| json!({"$ogRef": format!("{rel}#{name}")});
        let layer = |name: &str, more: Value| {
            let mut all = json!({
                "albedo": map(name), "normal": map(&format!("{name}#normal")), "roughness": 0.95,
            });
            let own = all.as_object_mut().expect("a layer");
            own.extend(more.as_object().expect("its fields").clone());
            all
        };
        json!({
            "generate": {
                "size": {"x": self.size, "y": self.size}, "columns": side, "rows": side, "seed": seed.wrapping_add(1),
                "noise": {"minHeight": 0, "maxHeight": plain, "octaves": 5, "frequency": 2.5, "gain": 0.42},
                "stages": [
                    {"kind": "edit", "edits": rock},
                    dunes,
                    {"kind": "edit", "edits": [raise(bed(11.0), 9.0, -2.6), raise(bed(3.0), 3.0, -0.5)]},
                    {"kind": "cliffs", "mask": walls, "slope": 48, "height": 4, "step": 1, "layer": ROCK, "apron": GRAVEL,
                        "bed": 2.6, "joint": 4.5, "relief": 1.2, "fracture": 0.25, "disorder": 0.4, "wear": 0.3, "etch": 0.4,
                        "contrast": 0.6, "talus": 0.2,
                        "rocks": [{"share": 5}, {"color": {"r": 1.3, "g": 1.35, "b": 1.4}, "share": 2}, {"color": {"r": 0.8, "g": 0.68, "b": 0.62}, "share": 3}],
                        "weathering": {"rain": 0, "seep": 0}},
                    {"kind": "materials", "breakup": {"wavelength": 16, "octaves": 4}, "rules": [
                        {"layer": PAVEMENT, "bands": [{"input": "slope", "max": 20, "fade": 6, "breakup": 6}]},
                        {"layer": GRAVEL, "bands": [{"input": "slope", "min": 17, "max": 52, "fade": 6, "breakup": 6}]},
                        {"layer": ROCK, "weight": 2, "bands": [{"input": "slope", "min": 50, "fade": 5, "breakup": 5}]},
                    ]},
                    {"kind": "edit", "edits": [
                        {"kind": "paint", "area": bed(8.0), "falloff": 5, "layer": GRAVEL, "strength": 0.95},
                        {"kind": "paint", "area": bed(1.5), "falloff": 2.5, "layer": SAND, "strength": 0.8},
                    ]},
                ],
            },
            "heightBlend": 0.2,
            "layers": [
                layer("pavement", json!({"tile": 3.0, "displacement": STONES[0], "cellVariation": 0.5, "macroTint": 0.5, "macroColor": [1.15, 0.95, 0.8]})),
                layer("sand", json!({"tile": 2, "directed": true, "ground": "sand", "cover": 0.6, "macroTint": 0.3, "macroRelief": 0})),
                layer("gravel", json!({"tile": 3.4, "displacement": STONES[1], "cellVariation": 0.6, "heightContrast": 0.5})),
                layer("rock", json!({"tile": 5, "roughness": 0.9, "triplanar": true, "detail": 7, "detailStrength": 0.6})),
            ],
        })
    }
}

/// What grows and lies there, by model: each one's name, its file.model's
/// items and how wide the stem is one walks into (m; 0: none).
fn things(rel: &str) -> Vec<(&'static str, Value, f64)> {
    let plant = |kind: &str, seed: u32, more: Value| {
        let mut desc = json!({"kind": kind, "seed": seed, "variants": 1});
        let own = desc.as_object_mut().expect("a plant");
        own.extend(more.as_object().expect("its fields").clone());
        json!([{"name": "plant", "input": {"kind": "plant", "desc": desc}}])
    };
    // A column, how tall, thick and armed it is, and how long its arms and
    // how low they leave it.
    let cactus = |seed: u32, [long, thick, arms]: [f64; 3], [arm, low]: [f64; 2]| {
        plant(
            "cactus",
            seed,
            json!({
                "trunk": {"length": long, "radius": thick, "children": arms as u32},
                "branch1": {"length": arm, "start": low},
            }),
        )
    };
    // Dry land's bush: small grey leaves that hide none of its twigs.
    let scrub = |seed: u32, leaves: u32, [color, color2]: [[f64; 3]; 2]| {
        plant(
            "shrub",
            seed,
            json!({
                "bark": {"color": [0.2, 0.165, 0.13]},
                "branch1": {"length": 1.0, "gnarliness": 0.24, "angle": 44, "children": 8},
                "branch2": {"length": 0.5, "gnarliness": 0.22, "children": 6},
                "branch3": {"length": 0.24, "gnarliness": 0.2},
                "leaves": {"count": leaves, "size": 0.03, "width": 0.34, "color": color, "color2": color2, "season": 0, "translucency": 0.25},
                "flowers": {"share": 0},
            }),
        )
    };
    // Grass the sun has dried where it stood.
    let tuft = |seed: u32, stems: u32| {
        plant(
            "reed",
            seed,
            json!({
                "bark": {"color": [0.36, 0.27, 0.13]},
                "trunk": {"length": 0.02, "radius": 0.03, "children": stems},
                "branch1": {"length": 0.55, "radius": 0.05, "angle": 30, "gnarliness": 0.07, "sections": 4},
                "leaves": {"count": 4, "start": 0.0, "end": 0.6, "size": 0.4, "width": 0.025, "angle": 20, "color": [0.4, 0.3, 0.12], "color2": [0.52, 0.43, 0.22], "season": 0, "translucency": 0.4},
                "flowers": {"share": 0},
            }),
        )
    };
    let stone = |seed: u32, color: [f64; 3], up: f64| {
        json!([
            {"name": "rock", "input": {"kind": "material", "desc": {"color": color, "surface": {"$ogRef": format!("{rel}#block")}}}},
            {"name": "stone", "input": {"kind": "part", "desc": {"material": "rock", "geometry": {
                "kind": "rockGeometry", "desc": {"size": {"x": 1, "y": up, "z": 0.8}, "seed": seed, "detail": 3, "physics": false},
            }}}},
        ])
    };
    vec![
        ("cactus-1", cactus(3, [2.6, 0.17, 3.0], [1.1, 0.35]), 0.24),
        ("cactus-2", cactus(8, [3.1, 0.2, 6.0], [1.4, 0.3]), 0.26),
        ("cactus-3", cactus(21, [1.9, 0.15, 1.0], [0.8, 0.45]), 0.2),
        ("cactus-4", cactus(34, [0.8, 0.13, 0.0], [0.5, 0.5]), 0.18),
        (
            "shrub-1",
            scrub(6, 15, [[0.1, 0.115, 0.068], [0.16, 0.165, 0.105]]),
            0.0,
        ),
        (
            "shrub-2",
            scrub(13, 9, [[0.125, 0.12, 0.062], [0.19, 0.17, 0.1]]),
            0.0,
        ),
        (
            "shrub-3",
            scrub(27, 2, [[0.19, 0.145, 0.075], [0.26, 0.2, 0.11]]),
            0.0,
        ),
        ("tuft-1", tuft(4, 60), 0.0),
        ("tuft-2", tuft(11, 38), 0.0),
        ("stone-1", stone(3, [1.0, 1.0, 1.0], 0.6), 0.0),
        ("stone-2", stone(8, [0.8, 0.8, 0.8], 0.5), 0.0),
        ("stone-3", stone(15, [1.1, 1.25, 1.35], 0.7), 0.0),
        ("boulder-1", stone(24, [1.0, 0.95, 0.92], 0.75), 0.42),
        ("boulder-2", stone(31, [0.86, 0.82, 0.8], 0.65), 0.42),
    ]
}

/// Builds wild land `w` on `relief`, the ground its terrain leaves it; nothing
/// grows or lies on the ground others have `built` on.
pub(crate) fn build(
    rel: &str,
    d: &PlaceInput,
    w: &Wild,
    relief: &Relief,
    built: &[Vec<DVec2>],
) -> Result<Output, String> {
    let on = |p: DVec2| DVec3::new(p.x, relief.at(p), p.y);
    let seed = u64::from(d.seed.unwrap_or(0));
    let facing = |v: DVec2| atan2(v.x, v.y);
    let land = json!({"$ogRef": w.terrain});
    let still = json!({"position": [0, 0, 0]});
    let mut entities = vec![json!({
        "name": format!("{rel}/land"),
        "components": {
            "og.Transform": still,
            "og.Terrain": {"data": land},
            "og.Collider": {"shape": "heightfield", "mesh": land},
        },
    })];

    // One starts in the dry bed, and what comes, comes up it.
    let line = stations(&w.bed, 2.0);
    let within = |p: DVec2| p.abs().max_element() < WALKED - 12.0;
    let first = line.iter().position(|(p, _)| within(*p)).ok_or("no bed")?;
    let last = line.iter().rposition(|(p, _)| within(*p)).ok_or("no bed")?;
    let [(from, dir), (far, back)] = [line[first], line[last]];
    let start = on(from);
    let spots = json!({"record": "og.Spot", "rows": [
        {"id": "start", "values": {"kind": "start", "position": start.to_array(), "yaw": facing(dir)}},
        {"id": "spawn-bed", "values": {
            "kind": "spawn", "position": on(far).to_array(), "yaw": facing(-back), "size": [8.0, 3.0, 8.0], "capacity": 20,
        }},
    ]});
    let reach = navmesh::Reach {
        start: start.as_vec3(),
        goals: vec![navmesh::Goal {
            what: "where its dry bed goes out".into(),
            at: vec![on(far).as_vec3()],
            slack: 0.5,
        }],
    };

    let things = things(rel);
    let mut set: Vec<Instance> = Vec::new();
    let taken = |p: DVec2, by: f64| {
        (built.iter())
            .any(|q| inside(q, p, 0.0) || off(q, p).min(off(&[q[q.len() - 1], q[0]], p)) < by)
    };
    let mut put = |name: &str, at: DVec3, yaw: f64, scale: f64| {
        // Drawn all the same: what is built moves nothing elsewhere.
        if taken(DVec2::new(at.x, at.z), scale) {
            return;
        }
        let kind = (things.iter().position(|t| t.0 == name)).expect("a thing of the desert");
        set.push(Instance::new(
            at.as_vec3(),
            DQuat::from_rotation_y(yaw).as_quat(),
            Vec3::splat(scale as f32),
            kind as u16,
            0,
        ));
    };
    let mut r = Draw::new(seed, "strewn");
    let half = w.size / 2.0 - 4.0;
    let area = w.size * w.size / 1e4;
    let tilt = |p: DVec2| {
        let h = |x: f64, z: f64| relief.at(p + DVec2::new(x, z));
        DVec2::new(h(1.0, 0.0) - h(-1.0, 0.0), h(0.0, 1.0) - h(0.0, -1.0)).length() / 2.0
    };
    // Clumps and bare places.
    let turns: Vec<(DVec2, f64)> = (0..6)
        .map(|_| {
            let (s, c) = sin_cos(r.range(0.0, TAU));
            (DVec2::new(c, s) / r.range(6.0, 21.0), r.range(0.0, TAU))
        })
        .collect();
    let thick =
        |p: DVec2| (turns.iter().map(|(k, at)| sin_cos(k.dot(p) + at).0)).sum::<f64>() / 6.0;
    let sandy = |p: DVec2| w.side(p) * w.lee > 0.0 && off(&w.bed, p) > 46.0;
    let green = w.density * (0.6 + 1.6 * w.wet);
    for _ in 0..(area * 620.0 * green) as usize {
        let p = DVec2::new(r.range(-half, half), r.range(-half, half));
        let (bed, lot, turn, size) = (off(&w.bed, p), r.unit(), r.range(0.0, TAU), r.unit());
        // Water lies longest by the bed.
        let odds = 0.2 + 1.1 * thick(p) + 0.9 * (1.0 - (bed - 8.0) / 30.0).clamp(0.0, 1.0);
        if bed < 7.5 || r.unit() > odds || tilt(p) > 0.5 || w.foot(p) < -2.0 {
            continue;
        }
        if sandy(p) && r.unit() > 0.08 {
            continue;
        }
        let at = on(p) - DVec3::Y * 0.04;
        if lot < 0.034 {
            put(
                ["cactus-1", "cactus-2", "cactus-3", "cactus-4"][r.below(4)],
                at,
                turn,
                0.75 + 0.75 * size,
            );
        } else if lot < 0.42 {
            put(
                ["shrub-1", "shrub-2", "shrub-3"][r.below(3)],
                at,
                turn,
                0.35 + 0.6 * size * size,
            );
        } else if lot < 0.95 {
            put(
                ["tuft-1", "tuft-2"][r.below(2)],
                at,
                turn,
                0.55 + 0.7 * size,
            );
        }
    }
    // Stones: fallen from the walls, rolled down the bed, and here and there.
    for _ in 0..(area * 2500.0) as usize {
        let p = DVec2::new(r.range(-half, half), r.range(-half, half));
        let (bed, foot) = (off(&w.bed, p), w.foot(p));
        let (pick, turn, size) = (r.below(3), r.range(0.0, TAU), r.unit());
        // Past the foot of the scree they lie in tongues, fewer the farther.
        let past = (foot / 46.0).max(0.0);
        let fallen = if w.mesas.iter().any(|m| inside(&m.ring, p, 0.0)) {
            0.0
        } else if past > 0.0 {
            (1.0 - past).max(0.0) * (0.55 + 1.6 * thick(p)).clamp(0.0, 1.0)
        } else {
            // On it they lie thick all the way up, in runs.
            (0.7 + 0.8 * thick(p)).clamp(0.4, 1.0)
        };
        let rolled = (1.0 - (bed - 3.0).abs() / 8.0).clamp(0.0, 1.0);
        let odds = 0.0065 + 0.6 * fallen + 0.07 * rolled;
        if r.unit() > odds || tilt(p) > 0.9 || (sandy(p) && fallen < 0.2) {
            continue;
        }
        // Broken rock: many small to few large, and the largest roll farthest.
        let across = if fallen > 0.12 {
            0.32 * (1.0 - 0.985 * size).powf(-0.6) * (0.85 + 0.5 * past)
        } else {
            0.1 + 0.6 * size.powi(4)
        };
        let at = on(p) - DVec3::Y * (across * 0.16);
        if across > 0.9 {
            put(
                ["boulder-1", "boulder-2"][pick % 2],
                on(p) - DVec3::Y * (across * 0.2),
                turn,
                across,
            );
        } else {
            put(["stone-1", "stone-2", "stone-3"][pick], at, turn, across);
        }
    }

    let mut props = Vec::new();
    let copies = json!({"$ogRef": format!("{rel}#{}", scene::INSTANCES)});
    for (k, (name, items, stem)) in things.iter().enumerate() {
        if !set.iter().any(|i| usize::from(i.kind) == k) {
            continue;
        }
        let id = format!("{rel}#{name}");
        let lies = name.starts_with("stone") || name.starts_with("boulder");
        let mut components = json!({
            "og.Transform": still,
            "og.GroundCover": {"instances": copies, "kind": k, "colorVariation": 0.16, "hueVariation": 0.05},
            "og.CoverModel": {"model": {"$ogRef": id}, "sway": if lies || name.starts_with("cactus") { 0.0 } else { 1.0 }},
        });
        if *stem > 0.0 {
            let (shape, up) = if lies { (0.7, 0.3) } else { (2.6, 1.3) };
            components["og.Collider"] = json!({
                "shape": "cylinder", "radius": stem, "height": shape, "offset": [0.0, up, 0.0],
                "instances": copies, "instanceKind": k,
            });
        }
        entities.push(json!({"name": format!("{rel}/{name}"), "components": components}));
        props.push((
            id,
            json!({"kind": "geometry", "desc": {"options": {"impostor": !lies}, "items": items}}),
        ));
    }

    let (ws, wc) = sin_cos(w.wind.to_radians());
    let day = match w.season {
        Season::Spring => 100,
        Season::Summer => 190,
        Season::Autumn => 290,
        Season::Winter => 15,
    };
    let scene = json!({
        "entities": entities,
        "resources": {
            "og.DayNight": {"enabled": true, "start": 16.3, "speed": 0, "azimuth": 70},
            "og.Season": {"enabled": true, "start": day, "speed": 0, "latitude": 33, "temperature": 23, "temperatureRange": 20, "dayRange": 16},
            "og.Sky": {"haze": 1.8 - w.wet, "groundAlbedo": [0.34, 0.24, 0.15], "altitude": 600},
            "og.Wind": {"direction": [ws, 0, -wc], "speed": 3.5, "gust": 0.6},
            // It scatters more than dust does for looks alone: with the sun
            // beside or behind, the horizon is brighter for it.
            "og.Fog": {"enabled": true, "color": [0.86, 0.74, 0.6], "density": 0.0007, "scattering": 1.4},
        },
    });
    let low = start.y.min(on(far).y) - 30.0;
    Ok(Output {
        scene: serde_json::from_value(scene).map_err(|e| format!("its scene: {e}"))?,
        scenes: Vec::new(),
        streets: Vec::new(),
        models: Vec::new(),
        fires: false,
        warnings: Vec::new(),
        props,
        nav: json!({
            "scene": {"$ogRef": rel}, "agents": [{"radius": 0.4, "climb": 0.4}],
            "cellSize": CELL_WALKED, "cellHeight": 0.1, "tileSize": 128,
            "terrains": [{"terrain": land}],
            "bounds": {"min": [-WALKED, low, -WALKED], "max": [WALKED, low + 160.0, WALKED]},
        }),
        reach,
        spots,
        instances: Some(InstanceSet::new([0.0; 3], set)),
    })
}
