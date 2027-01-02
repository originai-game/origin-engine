//! Humans: a body shaped by height, sex, weight and girths from a learned
//! model of measured people ([`Model`]), with a face laid over its head, a
//! skeleton on the engine's humanoid bone names and skin weights.
//!
//! The model is data, never carried here: whoever calls reads it. A shape is
//! the mean person plus a weighted sum of displacement modes, so any mix of
//! controls keeps one topology, one uv layout and one set of weights. That
//! layout is what [`skin()`] paints over.

mod bend;
mod brows;
mod contact;
mod eye;
pub mod graft;
mod hair;
mod lashes;
mod measure;
mod model;
mod parts;
mod raster;
mod shape;
mod skeleton;
mod skin;
mod suit;
mod wear;

pub use bend::{Bend, COLLARBONE, Samples};
pub use brows::brows;
pub use eye::{EYE_TEXELS, IRIS, IRIS_DEPTH, eye};
pub use hair::{Coat, Contact, Hair, Styled, Tie, hair};
pub use model::{Groups, Model, Modes};
pub use parts::{Expression, Part};
pub use skeleton::Bone;
pub use skin::{Donor, Hairline, Layer, Maps, Painted, Skin, skin};
pub use wear::{Armor, Belt, Bottom, Creases, Garment, GarmentKind, Neck, Shoes, Top, Worn};

use glam::DVec3;

/// The four girths a tape reads, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Girths {
    pub bust: f64,
    pub waist: f64,
    pub hip: f64,
    pub thigh: f64,
}

/// What sets one face apart from another of its build.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Features {
    pub seed: u32,
    /// 1 differs as much as people do.
    pub strength: f64,
}

/// How far down the suit reaches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    /// From the shoulder, 1 at the wrist.
    pub sleeves: f64,
    /// From the hip, 1 over the foot too.
    pub legs: f64,
}

impl Default for Cut {
    fn default() -> Self {
        Self {
            sleeves: 1.0,
            legs: 1.0,
        }
    }
}

/// Who to shape.
#[derive(Clone, Debug, PartialEq)]
pub struct Human {
    /// Metres, barefoot.
    pub height: f64,
    /// -1 a man's build to 1 a woman's.
    pub sex: f64,
    /// -1 thin to 1 heavy, 0 between ([`shape`]'s `BUILD` says who that is).
    pub weight: f64,
    /// Collarbone span relative to people of this build.
    pub shoulders: f64,
    /// -1 slight through 0 average to 1 trained.
    pub muscle: f64,
    /// Adult posture and soft tissue, young to old.
    pub age: f64,
    /// Optional tape measurements override the natural girths.
    pub girths: Option<Girths>,
    /// One of the model's named faces, laid over the body's own head; without
    /// it the head is as average as its build.
    pub face: Option<String>,
    /// Moves the head, or the named face, off its own look.
    pub features: Option<Features>,
    pub suit: Cut,
    /// What they have on over the suit, the innermost first.
    pub wear: Vec<Garment>,
}

/// A person in the model's rest pose, standing on y = 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Grown {
    /// The head's surfaces, which take expressions, then the body's.
    pub parts: Vec<Part>,
    /// In `Human::wear`'s order.
    pub worn: Vec<Worn>,
    /// The names of the parts' expressions, in their order.
    pub expressions: Vec<String>,
    /// The joints that weigh the shapes of the suit, and of the hands' part
    /// where it has any, as they bend.
    pub bends: Vec<Bend>,
    /// Parents before children.
    pub bones: Vec<Bone>,
    /// As measured on the shaped body.
    pub girths: Girths,
}

/// The shaped body, before clothes.
struct Shaped {
    /// One per vertex of the model.
    positions: Vec<DVec3>,
    /// Parents before children.
    bones: Vec<Bone>,
    /// Four of `bones` per vertex, heaviest first, and their weights.
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    /// The model's named expressions as displacements of its head's
    /// vertices.
    expressions: Vec<Vec<DVec3>>,
}

impl Human {
    /// The reason names the control out of range.
    pub fn check(&self) -> Result<(), String> {
        let within = |name: &str, x: f64, lo: f64, hi: f64| {
            (x >= lo && x <= hi)
                .then_some(())
                .ok_or_else(|| format!("{name} {x} is outside {lo}..{hi}"))
        };
        within("height", self.height, 1.4, 2.1)?;
        within("sex", self.sex, -1.0, 1.0)?;
        within("weight", self.weight, -1.0, 1.0)?;
        within("shoulders", self.shoulders, -1.0, 2.0)?;
        within("muscle", self.muscle, -1.0, 1.0)?;
        within("age", self.age, 0.0, 1.0)?;
        if let Some(g) = &self.girths {
            within("girths.bust", g.bust, 0.6, 1.6)?;
            within("girths.waist", g.waist, 0.5, 1.6)?;
            within("girths.hip", g.hip, 0.6, 1.7)?;
            within("girths.thigh", g.thigh, 0.3, 1.0)?;
        }
        if let Some(f) = &self.features {
            within("features.strength", f.strength, 0.0, 1.5)?;
        }
        // Shorter would open into the armpit and between the legs.
        within("suit.sleeves", self.suit.sleeves, 0.2, 1.0)?;
        within("suit.legs", self.suit.legs, 0.2, 1.0)?;
        Ok(())
    }
}

/// Shapes and dresses `h` from a model that passed [`Model::check`]; the
/// reason names what cannot be.
pub fn human(m: &Model, h: &Human) -> Result<Grown, String> {
    h.check()?;
    let coefficients = shape::coefficients(m, h);
    let mut joints = m.joints(&coefficients);
    let mut positions = shape::body(m, h, &coefficients, &joints);
    let girths = measure::girths(m, &positions, &joints);
    let mut expressions = m.expressions();
    if let Some(face) = &h.face {
        let mut own = m.face(face)?;
        shape::move_features(m, h, &mut own);
        let turn = shape::lay_face(m, &own, &mut positions, &mut joints)?;
        for d in expressions.iter_mut().flatten() {
            *d = turn * *d;
        }
    } else {
        shape::sex_face(m, h, &mut positions, &mut joints);
    }
    shape::flesh_shoulders(m, h.weight, &mut positions, &joints);
    shape::lower_shoulders(m, &mut positions, &mut joints);
    shape::posture(m, h, &mut positions, &mut joints);
    let mut face = contact::Face {
        model: m,
        at: m.head.iter().map(|&i| positions[i as usize]).collect(),
        names: m.shape_names.clone(),
        expressions,
    };
    face.part();
    for (&i, p) in m.head.iter().zip(&face.at) {
        positions[i as usize] = *p;
    }
    // What the feet end in touches the ground: soles, the suit or skin.
    let lift = wear::lift(&h.wear);
    let bare = h.suit.legs < 1.0 && lift == 0.0;
    let below = if bare { 0.0 } else { suit::LIFT + lift };
    let low = positions.iter().map(|p| p.y).fold(f64::INFINITY, f64::min) - below;
    for p in positions.iter_mut().chain(&mut joints) {
        p.y -= low;
    }
    let (bones, of_rig) = skeleton::bones(m, &joints)?;
    let mut shaped = Shaped {
        positions,
        bones,
        joints: m
            .bones
            .iter()
            .map(|b| b.map(|j| of_rig[j as usize]))
            .collect(),
        weights: m.weights.clone(),
        expressions: face.expressions,
    };
    bend::widen(m, &mut shaped)?;
    let suit = suit::suit(m, &shaped, h.suit);
    let (bends, mut shapes) = bend::bends(
        &shaped.bones,
        (&suit.positions, &suit.faces),
        (&suit.joints, &suit.weights),
        &suit.neckline,
        &bend::THIGHS,
        &|_, _, _| {},
    )?;
    // Skin beside the suit bends as the suit does.
    let bare = if h.suit == Cut::default() {
        Vec::new()
    } else {
        let faces: Vec<[u32; 3]> = m.body_faces().collect();
        bend::bends(
            &shaped.bones,
            (&shaped.positions, &faces),
            (&shaped.joints, &shaped.weights),
            &[],
            &bend::THIGHS,
            &|_, _, _| {},
        )?
        .1
    };
    for (own, skin) in shapes.iter_mut().zip(&bare) {
        suit.hold(own, skin);
    }
    shapes.iter_mut().for_each(|s| suit.carry(s));
    // Clothes are cut over the whole suit, however short it is worn.
    let full = suit::suit(m, &shaped, Cut::default());
    let (worn, hidden) = wear::dress(m, &shaped, &full, &h.wear)?;
    Ok(Grown {
        worn,
        parts: parts::parts(m, &shaped, &suit, [shapes, bare], &hidden),
        expressions: face.names,
        bends,
        bones: shaped.bones,
        girths,
    })
}
