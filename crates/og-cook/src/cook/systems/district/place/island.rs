//! An `island` in a warm sea: a bay with a beach between two headlands of
//! rock, a hill behind it, a shallow floor that falls off into the deep, the
//! sea and its light. Every edge of its land is under water, so nothing shows
//! where it ends.

use super::village::{Draw, off};
use super::wild::{Wild, unsaid};
use super::*;
use crate::cook::source_schemas::world::place::{Land, Season};
use crate::cook::systems::district::terrain::Relief;
use og_core::math::double::{atan2, exp, sin_cos};
use std::f64::consts::{FRAC_PI_2, TAU};

/// The layers of its land.
const SAND: u32 = 0;
const FLOOR: u32 = 1;
const EARTH: u32 = 2;
const ROCK: u32 = 3;
const REEF: u32 = 4;
/// Metres between two samples of its ground.
const CELL_OF_LAND: f64 = 1.0;
/// How many corners its waterline has.
const CORNERS: usize = 360;
/// How far to either side of the middle of its bay a headland stands (radians
/// about the island's middle).
const HEADS: f64 = 0.86;
/// How far from the island's middle the middle of the round its bay is a part
/// of is, and how wide that is (m, of an island 1024 m wide).
const BAY: [f64; 2] = [430.0, 325.0];
/// Metres in from the waterline one starts: on the top of the beach.
const START: f64 = 22.0;
/// Metres each way from the beach's middle one walks.
const WALKED: f64 = 190.0;
const CELL_WALKED: f64 = 0.25;

/// Where everything of an island is.
pub(super) struct Island {
    size: f64,
    relief: f64,
    wet: f64,
    season: Season,
    /// Its waterline, counter-clockwise in x and z, corner by corner round its
    /// middle from +x.
    shore: Vec<DVec2>,
    middle: DVec2,
    /// The corner in the middle of its bay.
    bay: usize,
    /// Rock that stands at the water, each one's outline, foot and top.
    rocks: Vec<(Vec<DVec2>, f64)>,
    terrain: String,
}

/// A rough outline of `n` corners about `at`, `wide` and `deep` to its sides
/// turned by `turn`.
fn lump(r: &mut Draw, at: DVec2, [wide, deep]: [f64; 2], turn: f64, n: usize) -> Vec<DVec2> {
    let waves = [(2.0, 0.1), (3.0, 0.14), (5.0, 0.1), (8.0, 0.06)]
        .map(|(k, by)| (k, by * r.range(0.5, 1.2), r.range(0.0, TAU)));
    let (ts, tc) = sin_cos(turn);
    (0..n)
        .map(|i| {
            let a = i as f64 * TAU / n as f64;
            let (s, c) = sin_cos(a);
            let by: f64 = (waves.iter())
                .map(|(k, by, from)| by * sin_cos(k * a + from).0)
                .sum();
            let p = DVec2::new(c * wide, s * deep) * (1.0 + by);
            at + DVec2::new(tc * p.x - ts * p.y, ts * p.x + tc * p.y)
        })
        .collect()
}

/// Lays island `rel` out as `d` says.
pub(super) fn plan(rel: &str, d: &PlaceInput) -> Result<Island, String> {
    unsaid(d)?;
    let none = Land::default();
    let land = d.land.as_ref().unwrap_or(&none);
    let size = (land.size.unwrap_or(1024.0) / CELL_OF_LAND).round() * CELL_OF_LAND;
    let relief = land.relief.unwrap_or(0.5);
    let mut r = Draw::new(u64::from(d.seed.unwrap_or(0)), "island");
    let k = size / 1024.0;
    let waves = [(2.0, 0.05), (3.0, 0.07), (5.0, 0.045), (9.0, 0.018)]
        .map(|(n, by)| (n, by * r.range(0.5, 1.2), r.range(0.0, TAU)));
    let faces = FRAC_PI_2 + r.range(-0.2, 0.2);
    let middle = DVec2::new(0.0, -110.0 * k);
    let shore: Vec<DVec2> = (0..CORNERS)
        .map(|i| {
            let a = i as f64 * TAU / CORNERS as f64;
            let (s, c) = sin_cos(a);
            let (x, z) = (c / (310.0 * k), s / (225.0 * k));
            let round = 1.0 / (x * x + z * z).sqrt();
            let off = (a - faces + TAU * 1.5).rem_euclid(TAU) - TAU / 2.0;
            let near = |at: f64, wide: f64| exp(-((off - at) / wide) * ((off - at) / wide));
            let heads = 0.06 * (near(HEADS, 0.2) + near(-HEADS, 0.2));
            // The bay and its headlands are their own; the rest wanders.
            let free = 1.0 - near(0.0, 1.0);
            let by: f64 = (waves.iter())
                .map(|(n, by, from)| by * sin_cos(n * a + from).0)
                .sum();
            let whole = round * (1.0 + heads + free * by);
            // The bay is a round bite out of it, its corners worn.
            let (os, oc) = sin_cos(off);
            let under = BAY[1] * BAY[1] - BAY[0] * BAY[0] * os * os;
            let bitten = if oc > 0.0 && under > 0.0 {
                (BAY[0] * oc - under.sqrt()) * k
            } else {
                f64::MAX
            };
            let worn = 24.0 * k;
            let t = (0.5 + 0.5 * (bitten - whole) / worn).clamp(0.0, 1.0);
            let bitten = bitten.min(whole + worn);
            middle + DVec2::new(c, s) * (bitten + (whole - bitten) * t - worn * t * (1.0 - t))
        })
        .collect();
    let corner = |a: f64| (a.rem_euclid(TAU) / TAU * CORNERS as f64) as usize % CORNERS;
    let mut rocks = Vec::new();
    for side in [-1.0, 1.0] {
        let tip = shore[corner(faces + side * HEADS)];
        let out = (tip - middle).normalize();
        let turn = atan2(out.y, out.x);
        let high = (9.0 + 12.0 * relief) * r.range(0.8, 1.15);
        rocks.push((
            lump(
                &mut r,
                tip - out * 16.0,
                [38.0 * k.max(0.7), 25.0],
                turn,
                48,
            ),
            high,
        ));
        // Stacks the sea has parted from it.
        let mut from = 30.0;
        for n in 0..3 {
            let wide = r.range(4.0, 8.5) / (1.0 + 0.25 * f64::from(n));
            from += wide + r.range(3.0, 9.0);
            let at = tip + out * from + out.perp() * r.range(-16.0, 16.0);
            from += wide;
            let deep = wide * r.range(0.6, 0.95);
            rocks.push((
                lump(&mut r, at, [wide, deep], turn, 20),
                wide * r.range(0.9, 1.5),
            ));
        }
    }
    Ok(Island {
        size,
        relief,
        wet: land.wetness.unwrap_or(0.7),
        season: land.season.unwrap_or(Season::Spring),
        bay: corner(faces),
        shore,
        middle,
        rocks,
        terrain: format!("{rel}#terrain"),
    })
}

impl Island {
    /// The corner `by` of a turn about its middle from the middle of its bay.
    fn corner(&self, by: f64) -> usize {
        (self.bay as f64 + by * CORNERS as f64).rem_euclid(CORNERS as f64) as usize % CORNERS
    }

    /// The way inland at a corner of its waterline.
    fn inland(&self, i: usize) -> DVec2 {
        let n = self.shore.len();
        let along = self.shore[(i + 3) % n] - self.shore[(i + n - 3) % n];
        along.perp().normalize()
    }

    /// A point of its beach: `inland` metres from the waterline at corner `i`.
    fn beach(&self, i: usize, inland: f64) -> DVec2 {
        self.shore[i] + self.inland(i) * inland
    }

    /// How far `p` is from its waterline; less than 0: in the sea.
    fn in_from(&self, p: DVec2) -> f64 {
        let ring: Vec<DVec2> = (self.shore.iter().chain(&self.shore[..1]))
            .copied()
            .collect();
        let near = off(&ring, p);
        if inside(&self.shore, p, 0.0) {
            near
        } else {
            -near
        }
    }
}

impl Wild for Island {
    fn terrain(&self) -> &str {
        &self.terrain
    }

    fn surfaces(&self, seed: u32) -> Vec<(&'static str, Value)> {
        let made = |pattern: &str, tile: f64, relief: f64, c: [f64; 3], n: u32| {
            json!({
                "pattern": pattern, "side": 1024, "size": {"x": tile, "y": tile}, "relief": relief,
                "color": {"r": c[0], "g": c[1], "b": c[2]}, "seed": seed.wrapping_add(n),
            })
        };
        vec![
            // Sand of shell and coral, and the same washed smooth.
            ("sand", made("sand", 2.0, 0.012, [0.66, 0.55, 0.41], 2)),
            ("floor", made("sand", 2.6, 0.005, [0.62, 0.53, 0.4], 6)),
            ("earth", made("soil", 2.4, 0.05, [0.13, 0.085, 0.05], 3)),
            ("rock", made("stone", 4.0, 0.1, [0.17, 0.155, 0.14], 4)),
            ("reef", made("alluvium", 3.2, 0.12, [0.15, 0.14, 0.085], 5)),
        ]
    }

    fn land(&self, rel: &str, seed: u32) -> Value {
        let xy = |p: &DVec2| json!({"x": p.x, "y": p.y});
        let polygon = |ring: &[DVec2]| json!({"kind": "polygon", "points": ring.iter().map(xy).collect::<Vec<_>>()});
        let raise = |area: Value, falloff: f64, by: f64| json!({"kind": "raise", "area": area, "falloff": falloff, "amount": by});
        let paint = |area: Value, falloff: f64, layer: u32, strength: f64| json!({"kind": "paint", "area": area, "falloff": falloff, "layer": layer, "strength": strength});
        let k = self.size / 1024.0;
        let mut r = Draw::new(u64::from(seed), "island ground");
        // A hill behind the bay, of a few shoulders.
        let high = 62.0 * self.relief * k;
        let mut hill = Vec::new();
        for (wide, share) in [(95.0, 0.42), (55.0, 0.34), (28.0, 0.24)] {
            for _ in 0..3 {
                let at = self.middle + DVec2::new(r.range(-85.0, 85.0), r.range(-75.0, -5.0)) * k;
                let ring = lump(&mut r, at, [wide * k, wide * 0.6 * k], 0.4, 28);
                hill.push(raise(polygon(&ring), 80.0 * k, high * share / 2.2));
            }
        }
        let mut rock = Vec::new();
        for (ring, top) in &self.rocks {
            // From the floor where it stands to its own height over the sea.
            let at = ring.iter().sum::<DVec2>() / ring.len() as f64;
            let foot = (-self.in_from(at)).max(0.0);
            let deep = 4.5 * (foot / 100.0).powi(2).cbrt();
            // A shelf the sea has cut, and what still stands on it.
            let shelf: Vec<DVec2> = (ring.iter()).map(|p| at + (*p - at) * 1.22).collect();
            rock.push(raise(polygon(&shelf), 4.0, deep + 0.15 * top));
            rock.push(raise(polygon(ring), 2.5, top * 0.85));
        }
        // Coral in patches of many heads off the beach, none where one wades in.
        let (mut reef, mut heads) = (Vec::new(), Vec::new());
        for _ in 0..(56.0 * k * k) as usize {
            let i = r.below(CORNERS);
            let out = r.range(38.0, 190.0);
            let at = self.beach(i, -out);
            let wide = r.range(5.0, 17.0) * (0.6 + out / 190.0);
            reef.push(lump(&mut r, at, [wide * 1.5, wide], i as f64, 18));
            for _ in 0..(wide * 0.9) as usize {
                let (s, c) = sin_cos(r.range(0.0, TAU));
                let by = DVec2::new(c * 1.3, s) * wide * r.range(0.0, 1.0).sqrt();
                let own = r.range(0.7, 2.8);
                let ring = lump(&mut r, at + by, [own * 1.3, own], i as f64, 10);
                heads.push((ring, own * 0.9, own * r.range(0.25, 0.5)));
            }
        }
        let walls = json!({"areas": self.rocks.iter().map(|(ring, _)| polygon(ring)).collect::<Vec<_>>(), "falloff": 6});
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
        let all = polygon(
            &[
                DVec2::new(-1.0, -1.0),
                DVec2::new(1.0, -1.0),
                DVec2::new(1.0, 1.0),
                DVec2::new(-1.0, 1.0),
            ]
            .map(|p| p * self.size),
        );
        json!({
            "generate": {
                "size": {"x": self.size, "y": self.size}, "columns": side, "rows": side, "seed": seed.wrapping_add(1), "sea": 0,
                "noise": {"minHeight": 2.2, "maxHeight": 7.5, "octaves": 5, "frequency": 9, "gain": 0.4},
                "stages": [
                    {"kind": "edit", "edits": hill},
                    {"kind": "beach", "outline": self.shore.iter().map(xy).collect::<Vec<_>>(), "slope": 0.085, "berm": 1.7,
                        "width": 34, "depth": 4.5, "seed": 7, "layer": SAND},
                    {"kind": "edit", "edits": heads.iter().map(|(ring, over, by)| raise(polygon(ring), *over, *by)).collect::<Vec<_>>()},
                    {"kind": "edit", "edits": rock},
                    {"kind": "edge", "shape": "ellipse", "height": -45, "width": 170.0 * k, "wander": 50.0 * k, "wavelength": 260},
                    {"kind": "cliffs", "mask": walls, "slope": 46, "height": 2, "step": 1, "layer": ROCK, "apron": ROCK,
                        "bed": 1.7, "joint": 2.6, "relief": 1.0, "fracture": 0.5, "disorder": 0.6, "wear": 0.45, "etch": 0.5,
                        "contrast": 0.35, "talus": 0.3, "weathering": {"rain": 0.8, "seep": 0}},
                    {"kind": "materials", "breakup": {"wavelength": 14, "octaves": 4}, "rules": [
                        {"layer": EARTH, "bands": [{"input": "slope", "max": 38, "fade": 6, "breakup": 6}]},
                        {"layer": ROCK, "weight": 2, "bands": [{"input": "slope", "min": 40, "fade": 5, "breakup": 5}]},
                    ]},
                    {"kind": "edit", "edits": [paint(all.clone(), 0.0, FLOOR, 1.0)], "mask": {"maxHeight": 0.75, "heightFade": 0.5}},
                    {"kind": "edit", "edits": (reef.iter().map(|ring| paint(polygon(ring), 5.0, REEF, 0.45)))
                        .chain(heads.iter().map(|(ring, over, _)| paint(polygon(ring), *over, REEF, 0.95))).collect::<Vec<_>>(),
                        "mask": {"maxHeight": -0.9, "heightFade": 0.5}},
                    {"kind": "edit", "edits": self.rocks.iter().map(|(ring, _)| paint(polygon(ring), 2.5, ROCK, 1.0)).collect::<Vec<_>>()},
                ],
            },
            "heightBlend": 0.25,
            "layers": [
                layer("sand", json!({"tile": 2, "directed": true, "ground": "sand", "macroTint": 0.25, "macroRelief": 0})),
                layer("floor", json!({"tile": 2.6, "directed": true, "ground": "sand", "macroTint": 0.2, "macroRelief": 0})),
                layer("earth", json!({"tile": 2.4, "displacement": 0.05, "macroTint": 0.4})),
                layer("rock", json!({"tile": 4, "roughness": 0.85, "triplanar": true, "detail": 6, "detailStrength": 0.5})),
                layer("reef", json!({"tile": 3.2, "displacement": 0.12, "macroTint": 0.5})),
            ],
        })
    }

    fn build(
        &self,
        rel: &str,
        _d: &PlaceInput,
        relief: &Relief,
        _built: &[Vec<DVec2>],
    ) -> Result<Output, String> {
        let on = |p: DVec2| DVec3::new(p.x, relief.at(p), p.y);
        let facing = |v: DVec2| atan2(v.x, v.y);
        let land = json!({"$ogRef": self.terrain});
        let still = json!({"position": [0, 0, 0]});
        // The swell comes into the bay, and the wind with it, a little aslant.
        let sea_ward = -self.inland(self.bay);
        let (ws, wc) = sin_cos(0.3);
        let blows = DVec2::new(
            -sea_ward.x * wc + sea_ward.y * ws,
            -sea_ward.y * wc - sea_ward.x * ws,
        );
        let entities = vec![
            json!({
                "name": format!("{rel}/land"),
                "components": {
                    "og.Transform": still,
                    "og.Terrain": {"data": land},
                    "og.Collider": {"shape": "heightfield", "mesh": land},
                },
            }),
            json!({
                "name": format!("{rel}/sea"),
                "components": {
                    "og.Transform": still,
                    "og.Water": {"medium": "ocean", "depth": 45},
                    "og.Sea": {"swellHeight": 1.0, "swellPeriod": 9, "swellDirection": [-sea_ward.x, -sea_ward.y]},
                },
            }),
        ];

        // One starts in the middle of the beach before the sea; what comes,
        // comes along it from either end.
        let start = on(self.beach(self.bay, START));
        let ends = [-0.075, 0.075].map(|by| self.corner(by));
        let mut rows = vec![json!({"id": "start", "values": {
            "kind": "start", "position": start.to_array(), "yaw": facing(sea_ward),
        }})];
        let mut goals = Vec::new();
        for (name, i) in ["west", "east"].into_iter().zip(ends) {
            let at = on(self.beach(i, START));
            let to = DVec2::new(start.x - at.x, start.z - at.z).normalize_or_zero();
            rows.push(json!({"id": format!("spawn-{name}"), "values": {
                "kind": "spawn", "position": at.to_array(), "yaw": facing(to), "size": [6.0, 3.0, 6.0], "capacity": 12,
            }}));
            goals.push(navmesh::Goal {
                what: format!("the {name} end of its beach"),
                at: vec![at.as_vec3()],
                slack: 0.5,
            });
        }
        let reach = navmesh::Reach {
            start: start.as_vec3(),
            goals,
        };
        let day = match self.season {
            Season::Spring => 80,
            Season::Summer => 172,
            Season::Autumn => 265,
            Season::Winter => 355,
        };
        // The sun climbs behind whoever looks out to sea, and sets before them.
        let rises = facing(self.inland(self.bay)).to_degrees() - 28.0;
        let scene = json!({
            "entities": entities,
            "resources": {
                "og.DayNight": {"enabled": true, "start": 9.6, "speed": 0, "azimuth": rises},
                "og.Season": {"enabled": true, "start": day, "speed": 0, "latitude": 14, "temperature": 27, "temperatureRange": 4, "dayRange": 7},
                "og.Sky": {"haze": 0.8 + 0.5 * self.wet, "groundAlbedo": [0.05, 0.09, 0.12]},
                "og.Wind": {"direction": [blows.x, 0, blows.y], "speed": 5.5, "gust": 0.45},
            },
        });
        let (x, z) = (start.x, start.z);
        Ok(Output {
            scene: serde_json::from_value(scene).map_err(|e| format!("its scene: {e}"))?,
            scenes: Vec::new(),
            streets: Vec::new(),
            models: Vec::new(),
            warnings: Vec::new(),
            props: Vec::new(),
            nav: json!({
                "scene": {"$ogRef": rel}, "agents": [{"radius": 0.4, "climb": 0.4}],
                "cellSize": CELL_WALKED, "cellHeight": 0.1, "tileSize": 128,
                "terrains": [{"terrain": land}],
                // No deeper than one wades.
                "bounds": {"min": [x - WALKED, -0.8, z - WALKED], "max": [x + WALKED, 90.0, z + WALKED]},
            }),
            reach,
            spots: json!({"record": "og.Spot", "rows": rows}),
            instances: None,
        })
    }
}
