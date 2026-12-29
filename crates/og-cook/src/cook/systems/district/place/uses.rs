//! What each use of a place is made of when its author says nothing: its
//! size, its rooms, its walls and roof, and what stands in a room by its
//! purpose. All of it is a building's own desc, so nothing here is a second
//! generator.
use super::kit::{self, THINGS};
use crate::cook::source_schemas::world::place::{PlaceInput, Purpose, Use};
use og_core::hash;
use og_shape::generators::building::{Role, Room};
use serde_json::{Value, json};

/// The outer walls' thickness.
const WALL: f64 = 0.35;

/// A place asked for, with what its use fills in.
pub(super) struct Wanted {
    pub size: [f64; 2],
    pub storeys: usize,
    /// The ground floor's rooms: what each is for and its share.
    pub ground: Vec<(Purpose, f64)>,
    /// How many rooms each storey above it has.
    pub upper: usize,
    pub density: f64,
}

pub(super) fn wanted(d: &PlaceInput) -> Wanted {
    use Purpose::*;
    let (size, storeys, ground): (_, _, &[(Purpose, f64)]) = match d.r#use {
        Use::Tavern => (
            [14.0, 10.0],
            2,
            &[(Taproom, 3.2), (Kitchen, 1.2), (Store, 0.8)],
        ),
        Use::House => ([10.0, 8.0], 2, &[(Living, 2.0), (Kitchen, 1.2)]),
        Use::Shop => ([9.0, 8.0], 1, &[(Shop, 2.6), (Store, 1.0)]),
    };
    let size = d.size.unwrap_or(size);
    let ground = match &d.rooms {
        Some(own) => own
            .iter()
            .map(|r| (r.purpose, r.share.unwrap_or(1.0)))
            .collect(),
        None => ground.to_vec(),
    };
    Wanted {
        size,
        storeys: d.storeys.unwrap_or(storeys) as usize,
        ground,
        upper: ((floor(size) / 16.0) as usize).clamp(2, 7),
        density: d.density.unwrap_or(0.7),
    }
}

/// A storey's floor within its walls, in m².
fn floor([wide, deep]: [f64; 2]) -> f64 {
    (wide - 2.0 * WALL) * (deep - 2.0 * WALL)
}

impl Wanted {
    /// What a room is for. Above the ground floor that is what the plan
    /// makes of it: where the stairs come up, a bedroom or the smallest.
    pub fn purpose(&self, r: &Room) -> Purpose {
        if r.storey == 0 {
            return self.ground[r.room as usize].0;
        }
        (UPPER.iter().find(|(_, role)| *role == r.role)).map_or(Purpose::Landing, |u| u.0)
    }
}

/// The purposes above the ground floor by the role the plan gives a room.
const UPPER: [(Purpose, Role); 3] = [
    (Purpose::Landing, Role::Stair),
    (Purpose::Bedroom, Role::Bedroom),
    (Purpose::Store, Role::Store),
];

/// How a building of one use is tried: where its front door is among the
/// front's windows, its seed, and whether its stairs wind, which takes less
/// of the room they climb in.
#[derive(Clone, Copy)]
pub(super) struct Try {
    pub door: usize,
    pub seed: u32,
    pub winding: bool,
}

/// A rule: the rooms' purpose, og.procgen's BuildingFurnish less its rooms,
/// and whether the room cannot do without it.
struct Rule {
    desc: Value,
    needed: bool,
}

fn piece(name: &str) -> Value {
    let k = kit::kind(name).expect("a thing of the kit");
    let t = &THINGS[k];
    let [w, d, h] = t.size;
    json!({ "pieces": [{ "kind": k, "weight": 1 }], "width": w, "depth": d, "height": h, "up": t.up, "front": t.front })
}

/// What stands in a room of `area` m² for `purpose`, the first things first.
fn rules(purpose: Purpose, area: f64, density: f64) -> Vec<Rule> {
    let rule =
        |name: &str, at: &str, count: f64, clear: f64, satellites: Value, needed: bool| Rule {
            desc: json!({
                "roles": [], "at": at, "main": piece(name), "satellites": satellites,
                "count": count.round().max(f64::from(u8::from(needed))) as u32, "clear": clear,
            }),
            needed,
        };
    let more = |n: f64| n * density;
    let stool = |side: &str, offset: f64| json!({ "piece": piece("stool"), "side": side, "facing": "toward", "offset": offset, "gap": 0.17 });
    let seated = || {
        json!([
            stool("front", 0.32),
            stool("front", -0.32),
            stool("back", 0.32),
            stool("back", -0.32),
        ])
    };
    // Whoever serves stands between the shelf and the counter.
    let bar = || json!([{ "piece": piece("counter"), "side": "front", "facing": "along", "offset": 0, "gap": 0.95 }]);
    let mut out = vec![match purpose {
        // Over the stairs nothing hangs.
        Purpose::Landing => rule("sconce", "wall", 1.0, 0.1, json!([]), true),
        _ => rule(
            "lamp",
            "ceiling",
            (area / 16.0).ceil(),
            0.1,
            json!([]),
            true,
        ),
    }];
    match purpose {
        Purpose::Taproom => out.extend([
            rule("shelf", "wall", 1.0, 0.5, bar(), true),
            rule("hearth", "wall", 1.0, 0.8, json!([]), true),
            rule("table", "middle", more(area / 9.0), 0.8, seated(), true),
            rule("barrel", "corner", more(3.0), 0.05, json!([]), false),
        ]),
        Purpose::Shop => out.extend([
            rule("shelf", "wall", 1.0, 0.5, bar(), true),
            rule("shelf", "wall", more(area / 7.0), 0.15, json!([]), false),
            rule("chest", "wall", more(2.0), 0.15, json!([]), false),
            rule("barrel", "corner", more(3.0), 0.05, json!([]), false),
        ]),
        Purpose::Living => out.extend([
            rule("hearth", "wall", 1.0, 0.8, json!([]), true),
            rule("table", "middle", 1.0, 0.8, seated(), true),
            rule("cupboard", "wall", more(1.6), 0.2, json!([]), false),
            rule("chest", "wall", more(1.0), 0.2, json!([]), false),
        ]),
        Purpose::Kitchen => out.extend([
            rule("range", "wall", 1.0, 0.8, json!([]), true),
            rule("table", "wall", 1.0, 0.3, json!([]), false),
            rule("cupboard", "wall", more(1.5), 0.15, json!([]), false),
            rule("barrel", "corner", more(2.0), 0.05, json!([]), false),
        ]),
        Purpose::Store => out.extend([
            rule("shelf", "wall", more(area / 5.0), 0.1, json!([]), false),
            rule("barrel", "corner", more(3.0), 0.05, json!([]), false),
            rule("chest", "wall", more(1.4), 0.1, json!([]), false),
        ]),
        Purpose::Bedroom => out.extend([
            rule("bed", "corner", 1.0, 0.1, json!([]), true),
            rule("cupboard", "wall", more(0.8), 0.1, json!([]), false),
            rule("chest", "wall", more(1.4), 0.1, json!([]), false),
        ]),
        Purpose::Landing => {}
    }
    out.retain(|r| r.desc["count"] != json!(0));
    out
}

/// The building `w` asks for, tried as `t`, as og.procgen's BuildingDesc;
/// and for each of its furnishing rules, whether its room needs it.
pub(super) fn building(w: &Wanted, t: Try) -> (Value, Vec<bool>) {
    let [wide, deep] = w.size;
    let trim = |height: f64, projection: f64, overhang: f64| json!({ "height": height, "projection": projection, "overhang": overhang });
    let dressing = |fill: &str, sill: Value, bars: u32| {
        json!({
            "frame": 0.08, "frameDepth": 0.12, "inset": 0.08, "fill": fill, "mullions": bars, "transoms": bars * 2, "bar": 0.035,
            "sill": sill, "lintel": trim(0.16, 0.04, 0.16), "canopy": null,
        })
    };
    let opening = |width: f64, height: f64, sill: f64, dressing: Value| {
        // No piece of the kit fills one: they are dressed.
        json!({ "width": width, "height": height, "sill": sill, "rise": 0, "kind": THINGS.len(), "depth": 0.1, "dressing": dressing })
    };
    let window = |n: f64| json!({ "size": "repeat", "length": n, "opening": 0 });
    let front = {
        let mut parts = vec![window(2.6), window(2.6)];
        parts.insert(
            t.door % 3,
            json!({ "size": "abs", "length": 1.8, "opening": 1 }),
        );
        if t.door % 3 != 1 {
            parts.remove(if t.door.is_multiple_of(3) { 2 } else { 0 });
        }
        parts
    };
    let (mut furnish, mut needed) = (Vec::new(), Vec::new());
    let mut stand = |from: usize, to: usize, purpose, area, at: (&str, Value)| {
        for mut r in rules(purpose, area, w.density) {
            r.desc["from"] = json!(from);
            r.desc["to"] = json!(to);
            r.desc[at.0] = at.1.clone();
            furnish.push(r.desc);
            needed.push(r.needed);
        }
    };
    let total = w.ground.iter().map(|r| r.1).sum::<f64>();
    for (i, (purpose, share)) in w.ground.iter().enumerate() {
        let area = floor(w.size) * share / total;
        stand(0, 0, *purpose, area, ("rooms", json!([i])));
    }
    let last = w.storeys - 1;
    if last > 0 {
        for (purpose, role) in UPPER {
            let area = floor(w.size) / w.upper as f64;
            let role = format!("{role:?}").to_lowercase();
            stand(1, last, purpose, area, ("roles", json!([role])));
        }
    }
    let stairs = (last > 0).then(|| json!({ "room": 0, "width": 1.0, "riser": 0.19, "tread": 0.26, "spiral": t.winding.then(|| json!({ "newel": 0.35, "open": false, "turn": "either", "thickness": 0.1, "headroom": 1.95 })) }));
    let storeys: Vec<Value> = (0..w.storeys)
        .map(|k| {
            let rooms: Vec<f64> = match k {
                0 => w.ground.iter().map(|r| r.1).collect(),
                _ => vec![1.0; w.upper],
            };
            // No two seeds share their floor alike.
            let own = |i: usize| hash::splitmix64((u64::from(t.seed) << 16) | (k << 8 | i) as u64);
            let rooms: Vec<f64> = (rooms.iter().enumerate())
                .map(|(i, r)| r * (0.8 + 0.4 * f64::from(hash::unit24_of64(own(i)))))
                .collect();
            json!({
                "height": if k == 0 { 3.1 } else { 2.8 }, "inset": 0, "slab": if k == 0 { 0.0 } else { 0.25 },
                "rooms": rooms,
            })
        })
        .collect();
    let (x, z) = (wide / 2.0, deep / 2.0);
    let corners = [[-x, z], [x, z], [x, -z], [-x, -z]];
    let desc = json!({
        "footprint": corners.map(|[x, z]| json!({ "x": x, "y": z })),
        "seed": t.seed,
        "foundation": { "level": "fixed", "height": 0, "plinth": 0.34, "depth": 0.6 },
        "storeys": storeys,
        "wall": WALL,
        "openings": [
            opening(1.0, 1.3, 0.95, dressing("glass", trim(0.08, 0.1, 0.08), 1)),
            opening(1.1, 2.15, 0.0, dressing("leaf", Value::Null, 0)),
            opening(0.95, 2.1, 0.0, dressing("leaf", Value::Null, 0)),
        ],
        "facades": [{ "parts": [window(3.0)] }, { "parts": front }],
        "uses": [
            { "facade": 0, "from": 0, "to": last, "sides": "all" },
            { "facade": 1, "from": 0, "to": 0, "sides": "front" },
        ],
        "roof": { "kind": "gable", "angle": 42, "upper": 0, "rise": 0, "overhang": 0.4, "thickness": 0.18, "parapet": 0, "coping": 0 },
        "interior": { "rooms": [], "partition": 0.14, "door": 2, "loops": 0.25, "stairs": stairs, "furnish": furnish },
        "steps": { "riser": 0.17, "tread": 0.3, "margin": 0.25 },
        "courses": [{ "label": "plinth", "from": 0, "to": 0, "bottom": -0.34, "height": 0.6, "projection": 0.05 }],
    });
    (desc, needed)
}
