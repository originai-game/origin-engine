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
pub use model::{Groups, Model, Modes};
pub use parts::{Expression, Part};
pub use skeleton::Bone;
pub use skin::{Donor, Layer, Painted, Skin, skin};
pub use wear::{Bottom, Garment, GarmentKind, Neck, Shoes, Top, Worn};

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

/// Who to shape.
#[derive(Clone, Debug, PartialEq)]
pub struct Human {
    /// Metres, barefoot.
    pub height: f64,
    /// -1 a man's build to 1 a woman's.
    pub sex: f64,
    /// -1 thin to 1 heavy.
    pub weight: f64,
    /// Without them the build follows sex and weight alone.
    pub girths: Option<Girths>,
    /// One of the model's named faces, laid over the body's own head; without
    /// it the head is as average as its build.
    pub face: Option<String>,
    /// Moves the head, or the named face, off its own look.
    pub features: Option<Features>,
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
    /// The joints that weigh the suit's shapes as they bend.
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
        if let Some(g) = &self.girths {
            within("girths.bust", g.bust, 0.6, 1.6)?;
            within("girths.waist", g.waist, 0.5, 1.6)?;
            within("girths.hip", g.hip, 0.6, 1.7)?;
            within("girths.thigh", g.thigh, 0.3, 1.0)?;
        }
        if let Some(f) = &self.features {
            within("features.strength", f.strength, 0.0, 1.5)?;
        }
        Ok(())
    }
}

/// Shapes and dresses `h` from a model that passed [`Model::check`]; the
/// reason names what cannot be.
pub fn human(m: &Model, h: &Human) -> Result<Grown, String> {
    h.check()?;
    let coefficients = shape::coefficients(m, h);
    let mut positions = m.positions(&coefficients);
    let mut joints = m.joints(&coefficients);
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
    shape::lower_shoulders(m, &mut positions, &mut joints);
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
    // The suit's soles touch the ground, or those of the shoes on them do.
    let low = positions.iter().map(|p| p.y).fold(f64::INFINITY, f64::min)
        - suit::LIFT
        - wear::lift(&h.wear);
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
    let suit = suit::suit(m, &shaped);
    let (bends, shapes) = bend::bends(
        &shaped.bones,
        (&suit.positions, &suit.faces),
        (&suit.joints, &suit.weights),
        &suit.neckline,
        &bend::THIGHS,
        &|_, _, _| {},
    )?;
    let (worn, hidden) = wear::dress(m, &shaped, &suit, &h.wear)?;
    Ok(Grown {
        worn,
        parts: parts::parts(m, &shaped, &suit, shapes, &hidden),
        expressions: face.names,
        bends,
        bones: shaped.bones,
        girths,
    })
}
