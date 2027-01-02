//! What each use of a place is made of when its author says nothing: its
//! size, its rooms, its walls and roof, and what stands in a room by its
//! purpose. All of it is a building's own desc, so nothing here is a second
//! generator.
use super::kit::Kit;
use crate::cook::source_schemas::world::place::{Building, Make, Purpose, Use};
use og_core::hash;
use og_shape::generators::building::{Role, Room};
use serde_json::{Value, json};

/// The outer walls' thickness.
const WALL: f64 = 0.35;
/// Theirs where they are laid of stone.
const THICK: f64 = 0.7;
/// How deep a ceiling's beams are.
const BEAM: f64 = 0.16;

/// How a building looks from outside: its roof, og.procgen's BuildingRoof
/// less its chimneys, whether a porch on posts or a slab keeps the rain off
/// its door, and whether its ground floor's gable walls are blank, something
/// standing against one.
#[derive(Clone, Copy, Debug)]
pub(super) struct Look {
    pub roof: &'static str,
    pub angle: f64,
    pub upper: f64,
    pub rise: f64,
    pub overhang: f64,
    pub porch: bool,
    pub canopy: bool,
    pub blank: bool,
    /// Its outer walls are laid of stone, its flat roof behind a parapet.
    pub stone: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            roof: "gable",
            angle: 42.0,
            upper: 0.0,
            rise: 0.0,
            overhang: 0.4,
            porch: false,
            canopy: false,
            blank: false,
            stone: false,
        }
    }
}

/// A place asked for, with what its use fills in.
pub(super) struct Wanted {
    pub look: Look,
    pub size: [f64; 2],
    /// Metres of ground at its sides and behind it.
    pub yard: [f64; 2],
    pub storeys: usize,
    /// The ground floor's rooms: what each is for and its share.
    pub ground: Vec<(Purpose, f64)>,
    /// How many rooms each storey above it has.
    pub upper: usize,
    pub density: f64,
    pub make: Make,
}

/// A use's size, storeys and ground floor when nothing is said of them.
type Usual = ([f64; 2], u32, &'static [(Purpose, f64)]);

/// None: a street, a village, a dungeon or a castle, which is no building.
pub(super) fn usual(of: Use) -> Option<Usual> {
    use Purpose::*;
    Some(match of {
        Use::Tavern => (
            [14.0, 10.0],
            2,
            &[(Taproom, 3.2), (Kitchen, 1.2), (Store, 0.8)],
        ),
        Use::House => ([10.0, 8.0], 2, &[(Living, 2.0), (Kitchen, 1.2)]),
        Use::Shop => ([9.0, 8.0], 1, &[(Shop, 2.6), (Store, 1.0)]),
        Use::Street | Use::Village | Use::Dungeon | Use::Castle => return None,
    })
}

/// The building `d`, `size` metres, with `yard` about it.
pub(super) fn wanted(d: &Building, size: [f64; 2], yard: [f64; 2], look: Look) -> Wanted {
    let (_, storeys, ground) = usual(d.r#use).expect("a building's use");
    let ground = match &d.rooms {
        Some(own) => own
            .iter()
            .map(|r| (r.purpose, r.share.unwrap_or(1.0)))
            .collect(),
        None => ground.to_vec(),
    };
    Wanted {
        look,
        size,
        yard,
        storeys: d.storeys.unwrap_or(storeys) as usize,
        ground,
        upper: ((floor(size) / 16.0) as usize).clamp(2, 7),
        density: d.density.unwrap_or(0.8),
        make: d.make.unwrap_or(match d.r#use {
            Use::Tavern => Make::Rustic,
            _ => Make::Country,
        }),
    }
}

/// A storey's floor within its walls, in m².
fn floor([wide, deep]: [f64; 2]) -> f64 {
    (wide - 2.0 * WALL) * (deep - 2.0 * WALL)
}

impl Wanted {
    /// How far the beams under its ceilings hang down; 0: it has none.
    pub fn beams(&self) -> f64 {
        match self.make {
            Make::Rustic | Make::Country => BEAM,
            Make::Classic | Make::Industrial | Make::Modern => 0.0,
        }
    }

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
/// front's windows, its seed, how many fewer and larger rooms its upper
/// storeys have, and whether its stairs wind, which takes less of the room
/// they climb in.
#[derive(Clone, Copy)]
pub(super) struct Try {
    pub door: usize,
    pub seed: u32,
    pub fewer: usize,
    pub winding: bool,
}

/// A rule: the rooms' purpose, og.procgen's BuildingFurnish less its rooms,
/// and whether the room cannot do without it.
struct Rule {
    desc: Value,
    needed: bool,
}

/// What stands in a room of `area` m² for `purpose`, the first things first.
fn rules(w: &Wanted, kit: &Kit, purpose: Purpose, area: f64) -> Vec<Rule> {
    let piece = |name: &str| kit.piece(name, 0.0);
    let rule =
        |name: &str, at: &str, count: f64, clear: f64, satellites: Value, needed: bool| Rule {
            desc: json!({
                "roles": [], "at": at, "satellites": satellites,
                "main": kit.piece(name, if at == "ceiling" { w.beams() } else { 0.0 }),
                "count": count.round().max(f64::from(u8::from(needed))) as u32, "clear": clear,
            }),
            needed,
        };
    let more = |n: f64| n * w.density;
    let alone = |name: &str, at: &str, count: f64| rule(name, at, count, 0.08, json!([]), false);
    // Seats stand far enough off for a body to get to them.
    let seats = |name: &str, offsets: &[f64]| {
        let at = |side: &str, offset: &f64| json!({ "piece": piece(name), "side": side, "facing": "toward", "offset": offset, "gap": 0.12 });
        Value::from_iter(
            ["front", "back"]
                .iter()
                .flat_map(|side| offsets.iter().map(move |o| at(side, o))),
        )
    };
    let four = [0.34, -0.34];
    // Whoever serves stands between the shelf and the counter.
    let bar = || json!([{ "piece": piece("counter"), "side": "front", "facing": "along", "offset": 0, "gap": 0.95 }]);
    let lamp =
        |name: &str, each: f64| rule(name, "ceiling", (area / each).ceil(), 0.1, json!([]), true);
    let mut out = match purpose {
        Purpose::Taproom => vec![
            lamp("chandelier", 24.0),
            rule("backbar", "wall", 1.0, 0.5, bar(), true),
            rule("hearth", "wall", 1.0, 0.8, json!([]), true),
            // The longest first, while there is most room.
            rule(
                "trestle",
                "middle",
                1.0,
                0.55,
                seats("bench", &[0.0]),
                area > 45.0,
            ),
            rule("table", "middle", 1.0, 0.55, seats("stool", &four), true),
            rule(
                "table",
                "middle",
                more(area / 24.0),
                0.55,
                seats("stool", &four),
                false,
            ),
            rule(
                "trestle",
                "middle",
                more(area / 24.0),
                0.55,
                seats("bench", &[0.0]),
                false,
            ),
            alone("sconce", "wall", 3.0),
            alone("barrel", "corner", more(2.5)),
            alone("barrel", "wall", more(2.0)),
            alone("crate", "wall", more(2.0)),
        ],
        // Long tables down a hall, the fire in its wall.
        Purpose::Hall => vec![
            lamp("chandelier", 28.0),
            rule("hearth", "wall", 1.0, 0.8, json!([]), true),
            rule("trestle", "middle", 1.0, 0.6, seats("bench", &[0.0]), true),
            rule(
                "trestle",
                "middle",
                more(area / 20.0),
                0.6,
                seats("bench", &[0.0]),
                false,
            ),
            alone("sconce", "wall", (area / 20.0).ceil()),
            alone("chest", "wall", more(1.5)),
            alone("barrel", "corner", more(2.0)),
        ],
        Purpose::Shop => vec![
            lamp("pendant", 16.0),
            rule("shelf", "wall", 1.0, 0.5, bar(), true),
            alone("shelf", "wall", more(area / 8.0)),
            alone("barrel", "corner", more(2.5)),
            alone("crate", "wall", more(4.0)),
            alone("sack", "wall", more(2.5)),
            alone("basket", "wall", more(2.5)),
        ],
        Purpose::Living => vec![
            lamp("pendant", 20.0),
            rule("hearth", "wall", 1.0, 0.8, json!([]), true),
            rule("table", "middle", 1.0, 0.7, seats("chair", &four), true),
            alone("cabinet", "wall", more(1.4)),
            alone("shelf", "wall", more(1.2)),
            alone("drawers", "wall", more(0.8)),
            alone("chest", "wall", more(1.0)),
            alone("sconce", "wall", 2.0),
            alone("basket", "wall", more(1.2)),
        ],
        Purpose::Kitchen => vec![
            lamp("pendant", 16.0),
            rule("stove", "wall", 1.0, 0.6, json!([]), true),
            alone("worktable", "wall", 1.0),
            alone("cabinet", "wall", more(1.3)),
            alone("shelf", "wall", more(1.0)),
            alone("barrel", "corner", more(2.0)),
            alone("sack", "wall", more(2.0)),
            alone("basket", "wall", more(1.6)),
        ],
        Purpose::Store => vec![
            lamp("pendant", 16.0),
            alone("shelf", "wall", more(area / 5.0)),
            alone("barrel", "corner", more(3.0)),
            alone("crate", "wall", more(area / 4.0)),
            alone("sack", "wall", more(2.0)),
        ],
        Purpose::Bedroom => vec![
            lamp("pendant", 24.0),
            rule("bed", "wall", 1.0, 0.1, json!([]), true),
            alone("wardrobe", "wall", more(0.8)),
            alone("chest", "wall", more(1.2)),
            alone("drawers", "wall", more(0.8)),
        ],
        // Over the stairs nothing hangs.
        Purpose::Landing => vec![rule("sconce", "wall", 1.0, 0.1, json!([]), true)],
    };
    out.retain(|r| r.desc["count"] != json!(0));
    out
}

/// The building `w` asks for, tried as `t`, as og.procgen's BuildingDesc;
/// and for each of its furnishing rules, whether its room needs it.
pub(super) fn building(w: &Wanted, kit: &Kit, t: Try) -> (Value, Vec<bool>) {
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
        json!({ "width": width, "height": height, "sill": sill, "rise": 0, "kind": kit.0.len(), "depth": 0.1, "dressing": dressing })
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
        for mut r in rules(w, kit, purpose, area) {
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
    let stairs = (last > 0).then(|| json!({ "room": 0, "width": 1.0, "riser": 0.19, "tread": 0.26, "open": true, "spiral": t.winding.then(|| json!({ "newel": 0.35, "open": false, "turn": "either", "thickness": 0.1, "headroom": 1.95 })) }));
    let storeys: Vec<Value> = (0..w.storeys)
        .map(|k| {
            let rooms: Vec<f64> = match k {
                0 => w.ground.iter().map(|r| r.1).collect(),
                _ => vec![1.0; w.upper.saturating_sub(t.fewer).max(2)],
            };
            // No two seeds share their floor alike.
            let own = |i: usize| hash::splitmix64((u64::from(t.seed) << 16) | (k << 8 | i) as u64);
            let rooms: Vec<f64> = (rooms.iter().enumerate())
                .map(|(i, r)| r * (0.8 + 0.4 * f64::from(hash::unit24_of64(own(i)))))
                .collect();
            json!({
                "height": if k > 0 { 2.8 } else if w.look.stone { 4.2 } else { 3.1 }, "inset": 0, "slab": if k == 0 { 0.0 } else { 0.25 },
                "rooms": rooms,
            })
        })
        .collect();
    let (x, z) = (wide / 2.0, deep / 2.0);
    let corners = [[-x, z], [x, z], [x, -z], [-x, -z]];
    let look = w.look;
    let mut front_door = dressing("leaf", Value::Null, 0);
    if look.canopy {
        front_door["canopy"] = trim(0.08, 0.65, 0.3);
    }
    let mut on = vec![
        json!({ "facade": 0, "from": 0, "to": last, "sides": "all" }),
        json!({ "facade": 1, "from": 0, "to": 0, "sides": "front" }),
    ];
    if look.blank {
        on.push(json!({ "facade": 2, "from": 0, "to": 0, "sides": "sides" }));
    }
    let mut desc = json!({
        "footprint": corners.map(|[x, z]| json!({ "x": x, "y": z })),
        "seed": t.seed,
        "foundation": { "level": "fixed", "height": 0, "plinth": 0.34, "depth": 0.6 },
        "storeys": storeys,
        "wall": WALL,
        "openings": [
            opening(1.0, 1.3, 0.95, dressing("glass", trim(0.08, 0.1, 0.08), 1)),
            opening(1.1, 2.15, 0.0, front_door),
            opening(0.95, 2.1, 0.0, dressing("leaf", Value::Null, 0)),
        ],
        "facades": [{ "parts": [window(3.0)] }, { "parts": front }, { "parts": [{ "size": "repeat", "length": 1, "opening": null }] }],
        "uses": on,
        "roof": { "kind": look.roof, "angle": look.angle, "upper": look.upper, "rise": look.rise, "overhang": look.overhang, "thickness": 0.18, "parapet": 0, "coping": 0 },
        "interior": { "rooms": [], "partition": 0.14, "door": 2, "loops": 0.25, "stairs": stairs, "furnish": furnish },
        "steps": { "riser": 0.17, "tread": 0.3, "margin": 0.25 },
        "courses": [{ "label": "plinth", "from": 0, "to": 0, "bottom": -0.34, "height": 0.6, "projection": 0.05 }],
    });
    if look.stone {
        let m = &super::rampart::BLOCKS;
        desc["wall"] = json!(THICK);
        desc["roof"]["parapet"] = json!(1.1);
        desc["courses"] = json!([]);
        desc["stonework"] = json!({"ring": 0.3, "masonry": {
            "course": m.course, "length": m.length, "vary": m.vary, "bed": m.bed, "joint": m.joint,
            "recess": m.recess, "ease": m.ease, "rough": m.rough, "relief": m.relief, "chip": m.chip,
            "chipSize": m.chip_size, "snap": m.snap, "bite": m.bite, "tone": m.tone, "hue": m.hue, "turn": m.turn,
        }});
    }
    (desc, needed)
}
