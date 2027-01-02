//! What stands and lies in a place's rooms: each thing one desc of
//! og.procgen.prop. Its model, its footprint and the room before it, its
//! colliders, what opens, where one sits and serves, and its lights are all
//! read from the prop that desc makes, so none can stray from another.
use crate::cook::source_schemas::{
    desc::Desc,
    world::{model::PropLook, place::Make},
};
use glam::{DQuat, DVec2, DVec3};
use og_api::wire::PropDesc;
use og_shape::generators::Mesh;
use og_shape::generators::prop::{self, Made, Shape};
use serde_json::{Value, json};

/// What someone does at a thing, and where from its middle: metres to its
/// right and before it, facing `turn` radians off its own front.
pub(super) struct Use {
    pub does: &'static Does,
    pub at: [f64; 2],
    pub turn: f64,
}

/// What the spots of a prop named `at` are for, in og.Spot's words.
pub(super) struct Does {
    at: &'static str,
    pub kind: &'static str,
    pub role: &'static str,
    pub r#use: &'static str,
}

pub(super) struct Thing {
    pub name: &'static str,
    /// Its model's name: a second of the same name is `table-2`.
    pub model: String,
    pub made: Made,
    /// What is kept free before it.
    pub front: f64,
    /// Whether it is in a body's way.
    pub solid: bool,
    pub uses: Vec<Use>,
    desc: Value,
}

/// A thing before it is made: how many unlike ones there are, whether it is
/// in a body's way, its og.procgen.prop desc less its make and seed, and
/// what is done at it.
struct Spec {
    name: &'static str,
    unlike: u32,
    solid: bool,
    desc: &'static str,
    does: Option<Does>,
}

const fn spec(name: &'static str, unlike: u32, solid: bool, desc: &'static str) -> Spec {
    Spec {
        name,
        unlike,
        solid,
        desc,
        does: None,
    }
}

const fn used(s: Spec, at: &'static str, [kind, role, r#use]: [&'static str; 3]) -> Spec {
    Spec {
        does: Some(Does {
            at,
            kind,
            role,
            r#use,
        }),
        ..s
    }
}

/// A seat is walked up to, so it stands in nobody's way.
static SPECS: &[Spec] = &[
    spec(
        "table",
        2,
        true,
        r#"{"kind":"table","size":{"x":1.4,"y":0.75,"z":0.8},"top":{"outline":"rect"}}"#,
    ),
    spec(
        "trestle",
        1,
        true,
        r#"{"kind":"table","size":{"x":2.1,"y":0.75,"z":0.8},"top":{"outline":"rect"},"legs":{"shape":"trestle"}}"#,
    ),
    spec(
        "worktable",
        1,
        true,
        r#"{"kind":"table","size":{"x":1.5,"y":0.82,"z":0.7},"top":{"outline":"rect"}}"#,
    ),
    used(
        spec(
            "stool",
            2,
            false,
            r#"{"kind":"stool","size":{"x":0.36,"y":0.46,"z":0.36}}"#,
        ),
        "seat",
        ["eat", "", "sit"],
    ),
    used(
        spec(
            "chair",
            1,
            false,
            r#"{"kind":"chair","size":{"x":0.45,"y":0.92,"z":0.48}}"#,
        ),
        "seat",
        ["eat", "", "sit"],
    ),
    used(
        spec(
            "highseat",
            1,
            false,
            r#"{"kind":"chair","size":{"x":0.7,"y":1.65,"z":0.6},"arms":true}"#,
        ),
        "seat",
        ["eat", "", "sit"],
    ),
    used(
        spec(
            "bench",
            1,
            false,
            r#"{"kind":"bench","size":{"x":1.8,"y":0.46,"z":0.32}}"#,
        ),
        "seat",
        ["eat", "", "sit"],
    ),
    // Who serves stands between it and the shelf behind.
    used(
        spec(
            "counter",
            1,
            true,
            r#"{"kind":"counter","size":{"x":2.4,"y":1.05,"z":0.62}}"#,
        ),
        "keeper",
        ["work", "keeper", "serve"],
    ),
    spec(
        "backbar",
        1,
        true,
        r#"{"kind":"shelf","size":{"x":1.8,"y":2.0,"z":0.34},"goods":"bottles"}"#,
    ),
    spec(
        "shelf",
        2,
        true,
        r#"{"kind":"shelf","size":{"x":1.4,"y":1.9,"z":0.36},"goods":"mixed"}"#,
    ),
    spec(
        "cabinet",
        1,
        true,
        r#"{"kind":"cabinet","size":{"x":1.1,"y":1.0,"z":0.45},"goods":"crockery"}"#,
    ),
    spec(
        "wardrobe",
        1,
        true,
        r#"{"kind":"wardrobe","size":{"x":1.1,"y":1.9,"z":0.56}}"#,
    ),
    spec(
        "drawers",
        1,
        true,
        r#"{"kind":"drawers","size":{"x":0.95,"y":0.9,"z":0.48}}"#,
    ),
    used(
        spec(
            "bed",
            1,
            true,
            r#"{"kind":"bed","size":{"x":1.1,"y":1.05,"z":2.05}}"#,
        ),
        "lie",
        ["home", "", "sleep"],
    ),
    spec(
        "chest",
        1,
        true,
        r#"{"kind":"chest","size":{"x":0.95,"y":0.52,"z":0.5},"goods":"boxes"}"#,
    ),
    spec(
        "crate",
        2,
        true,
        r#"{"kind":"crate","size":{"x":0.7,"y":0.5,"z":0.5},"goods":"produce"}"#,
    ),
    spec(
        "barrel",
        1,
        true,
        r#"{"kind":"barrel","size":{"x":0.62,"y":0.88,"z":0.62}}"#,
    ),
    spec(
        "sack",
        1,
        true,
        r#"{"kind":"sack","size":{"x":0.42,"y":0.62,"z":0.34}}"#,
    ),
    spec(
        "basket",
        1,
        true,
        r#"{"kind":"basket","size":{"x":0.42,"y":0.27,"z":0.42},"goods":"produce"}"#,
    ),
    used(
        spec(
            "hearth",
            1,
            true,
            r#"{"kind":"hearth","size":{"x":1.7,"y":1.4,"z":0.65},"filled":1,"finishes":[{"slot":"glow","stuff":"stone","color":{"r":0.05,"g":0.045,"b":0.04}}]}"#,
        ),
        "",
        ["meet", "", "warm"],
    ),
    // A hall's, of stone.
    used(
        spec(
            "fireplace",
            1,
            true,
            r#"{"kind":"hearth","size":{"x":3.0,"y":2.1,"z":1.15},"filled":1,"finishes":[{"slot":"glow","stuff":"stone","color":{"r":0.05,"g":0.045,"b":0.04}},{"slot":"main","stuff":"stone"}]}"#,
        ),
        "",
        ["meet", "", "warm"],
    ),
    used(
        spec(
            "stove",
            1,
            true,
            r#"{"kind":"stove","size":{"x":0.9,"y":0.88,"z":0.64},"filled":1}"#,
        ),
        "",
        ["work", "cook", "cook"],
    ),
    spec(
        "chandelier",
        1,
        false,
        r#"{"kind":"chandelier","size":{"x":0.95,"y":0.8,"z":0.95}}"#,
    ),
    spec(
        "corona",
        1,
        false,
        r#"{"kind":"chandelier","size":{"x":1.7,"y":0.9,"z":1.7},"count":12}"#,
    ),
    spec(
        "pendant",
        1,
        false,
        r#"{"kind":"pendant","size":{"x":0.34,"y":0.55,"z":0.34}}"#,
    ),
    spec(
        "sconce",
        1,
        false,
        r#"{"kind":"sconce","size":{"x":0.14,"y":0.34,"z":0.17}}"#,
    ),
    // What alone lights a room under the ground, a forearm off its wall.
    spec(
        "torch",
        1,
        false,
        r#"{"kind":"sconce","size":{"x":0.24,"y":0.5,"z":0.42}}"#,
    ),
    spec(
        "rug",
        1,
        false,
        r#"{"kind":"rug","size":{"x":1.9,"y":0,"z":1.2}}"#,
    ),
    spec("candlestick", 1, false, r#"{"kind":"candlestick"}"#),
    spec("plate", 1, false, r#"{"kind":"plate"}"#),
    spec("bowl", 1, false, r#"{"kind":"bowl"}"#),
    spec("mug", 2, false, r#"{"kind":"mug"}"#),
    spec("jug", 1, false, r#"{"kind":"jug"}"#),
    spec("bottle", 2, false, r#"{"kind":"bottle"}"#),
    spec("pot", 1, false, r#"{"kind":"pot"}"#),
    // What stands along a street.
    spec("streetlamp", 1, true, r#"{"kind":"streetLamp"}"#),
    used(
        spec(
            "seat",
            1,
            true,
            r#"{"kind":"bench","size":{"x":1.6,"y":0.85,"z":0.5},"back":{"shape":"ladder"}}"#,
        ),
        "seat",
        ["meet", "", "sit"],
    ),
    spec("sign", 1, false, r#"{"kind":"sign"}"#),
    // What stands about a village.
    spec("well", 1, true, r#"{"kind":"well"}"#),
    spec("cart", 1, true, r#"{"kind":"cart"}"#),
    spec("trough", 1, true, r#"{"kind":"trough"}"#),
    spec(
        "fence",
        3,
        true,
        r#"{"kind":"fence","size":{"x":2.4,"y":1.05,"z":0.12}}"#,
    ),
];

/// The names of all things, for one that is none.
pub(super) fn names() -> impl Iterator<Item = &'static str> {
    SPECS.iter().map(|s| s.name)
}

fn prop_of(desc: &Value) -> Result<Made, String> {
    let d: Desc<PropDesc, PropLook> =
        serde_json::from_value(desc.clone()).map_err(|e| e.to_string())?;
    prop::prop(&og_generation::prop_desc(d.0))
}

/// Which way +z looks after `q`, radians about +y.
fn yaw(q: DQuat) -> f64 {
    let f = q * DVec3::Z;
    f.x.atan2(f.z)
}

impl Thing {
    fn new(
        s: &'static Spec,
        nth: u32,
        (make, seed, full, lit): (Make, u32, f64, bool),
        tag: &str,
    ) -> Result<Self, String> {
        let mut desc: Value = serde_json::from_str(s.desc).map_err(|e| e.to_string())?;
        desc["make"] = json!(format!("{make:?}").to_lowercase());
        desc["seed"] = json!(seed.wrapping_mul(31).wrapping_add(nth * 7 + 1) % 9973);
        desc["wear"] = json!(if make == Make::Rustic { 0.5 } else { 0.25 });
        if desc.get("goods").is_some() {
            desc["filled"] = json!(full);
        }
        // What glows behind a stove's door is its own; a hearth's fire is an
        // effect ([`Self::fire`]).
        if s.name == "stove" && !lit {
            desc["filled"] = json!(0);
        }
        let made = prop_of(&desc).map_err(|e| format!("its {}: {e}", s.name))?;
        let mut front = made.front;
        let mut uses = Vec::new();
        if let Some(does) = &s.does {
            for spot in &made.spots {
                use prop::Use::{Lie, Sit, Stand};
                if !matches!(spot.kind, Lie | Sit | Stand) || !spot.name.starts_with(does.at) {
                    continue;
                }
                let (at, turn) = if spot.kind == Lie {
                    // One goes to bed from its foot.
                    front = front.max(0.7);
                    let foot = made.size.z / 2.0 + 0.42;
                    ([spot.position.x, foot], std::f64::consts::PI)
                } else {
                    ([spot.position.x, spot.position.z], yaw(spot.rotation))
                };
                uses.push(Use { does, at, turn });
            }
        }
        Ok(Thing {
            name: s.name,
            model: match nth {
                0 => format!("{tag}{}", s.name),
                n => format!("{tag}{}-{}", s.name, n + 1),
            },
            made,
            front,
            solid: s.solid,
            uses,
            desc,
        })
    }

    /// The `file.model` input of its `piece`: all of it, `still`, or one
    /// move; `turned` first, about its origin.
    pub fn input(&self, piece: Option<&str>, turned: DQuat) -> Value {
        let mut desc = self.desc.clone();
        desc["lights"] = json!(false);
        if let Some(piece) = piece {
            desc["piece"] = json!(piece);
        }
        if turned != DQuat::IDENTITY {
            desc["transform"] = json!({ "quaternion": turned.to_array() });
        }
        json!({ "kind": "geometry", "desc": { "items": [
            { "name": self.name, "input": { "kind": "prop", "desc": desc } },
        ] } })
    }

    /// Where its fire burns, and the room for the flames there.
    pub fn fire(&self) -> Option<&prop::Spot> {
        (self.made.spots.iter()).find(|s| s.name == "fire" && s.kind == prop::Use::Emit)
    }

    /// Its solids as boxes.
    pub fn blocks(&self) -> Mesh {
        let mut out = Mesh::default();
        for s in &self.made.solids {
            let size = match s.collider.shape {
                Shape::Box(size) => size,
                Shape::Cylinder(r, h) => DVec3::new(2.0 * r, h, 2.0 * r),
            };
            let from = out.positions.len();
            cuboid(&mut out, DVec3::ZERO, size / 2.0);
            for p in &mut out.positions[from..] {
                let q = DVec3::from(glam::Vec3::from(*p));
                *p = (s.collider.position + s.collider.rotation * q)
                    .as_vec3()
                    .to_array();
            }
        }
        out
    }
}

/// Every thing of a place's; a piece's kind is its index here.
pub(super) struct Kit(pub Vec<Thing>);

impl Kit {
    /// `tag` begins its models' names, where a place has several kits.
    pub fn new(make: Make, seed: u32, density: f64, lit: bool, tag: &str) -> Result<Self, String> {
        let how = (make, seed, 0.35 + 0.6 * density, lit);
        SPECS
            .iter()
            .flat_map(|s| (0..s.unlike).map(move |n| Thing::new(s, n, how, tag)))
            .collect::<Result<_, _>>()
            .map(Kit)
    }

    /// The things called `name`, each with its kind.
    pub fn called(&self, name: &str) -> impl Iterator<Item = (usize, &Thing)> {
        (self.0.iter().enumerate()).filter(move |(_, t)| t.name == name)
    }

    /// The thing a piece is; an opening's names none.
    pub fn of(&self, kind: u32) -> Option<&Thing> {
        self.0.get(kind as usize)
    }

    /// A BuildingFurniture of the things called `name`, `under` metres under
    /// the ceiling when they hang from it.
    pub fn piece(&self, name: &str, under: f64) -> Value {
        let most =
            |f: &dyn Fn(&Thing) -> f64| self.called(name).map(|t| f(t.1)).fold(0.0, f64::max);
        let kinds: Vec<Value> = (self.called(name))
            .map(|(k, _)| json!({ "kind": k, "weight": 1 }))
            .collect();
        json!({
            "pieces": kinds, "width": most(&|t| t.made.size.x), "depth": most(&|t| t.made.size.z),
            "height": most(&|t| t.made.size.y), "up": most(&|t| t.made.up) + under, "front": most(&|t| t.front),
        })
    }
}

/// Appends a box about `c`, `half` its size. Its uvs' v runs along each
/// face's longer side, as a pattern's grain does.
pub(super) fn cuboid(m: &mut Mesh, c: DVec3, half: DVec3) {
    for (n, u) in [
        (DVec3::X, DVec3::NEG_Z),
        (DVec3::NEG_X, DVec3::Z),
        (DVec3::Y, DVec3::X),
        (DVec3::NEG_Y, DVec3::X),
        (DVec3::Z, DVec3::X),
        (DVec3::NEG_Z, DVec3::NEG_X),
    ] {
        let v = n.cross(u);
        let reach = |a: DVec3| (a.abs() * half).element_sum();
        let (hu, hv) = (reach(u), reach(v));
        let first = m.positions.len() as u32;
        for (s, t) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let p = c + n * reach(n) + u * (s * hu) + v * (t * hv);
            let across = DVec2::new(s * hu, -t * hv);
            let uv = if hv >= hu { across } else { across.perp() };
            m.positions.push(p.as_vec3().to_array());
            m.normals.push(n.as_vec3().to_array());
            m.uvs.push(uv.as_vec2().to_array());
        }
        m.indices.extend([0, 1, 2, 0, 2, 3].map(|i: u32| first + i));
    }
}
