//! Clothes: separate parts cut to the person who wears them.
//!
//! A garment of cloth takes the body's own surface, so its bones, its shapes
//! and the skin it hides are the body's: it is laid over the body and what is
//! already worn ([`fit`]), then cut out, banded and hemmed ([`cloth`]). As the
//! body bends it stays over what is under it ([`layer`]), and what hangs round
//! the trunk falls over it ([`drape`]).
//! Footwear is built round the foot ([`shoe`]). Every measure is a share of
//! the wearer, so one description fits anyone.

mod cloth;
mod crease;
mod drape;
mod fit;
mod layer;
mod shoe;

use super::bend::Bend;
use super::parts::Part;
use super::suit::Suit;
use super::{Model, Shaped};
pub use crease::Creases;
use fit::Body;

/// How far round the body an opening of a [`Top`] for the neck lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Neck {
    /// 0 at the neck's root to 1 at the points of the shoulders.
    pub width: f64,
    /// 0 at the throat to 1 level with the armpits.
    pub front: f64,
    /// As `front`, down the back.
    pub back: f64,
    /// The curve's power: 1 a V, 2 round, 4 square.
    pub shape: f64,
    /// The collar's band, in metres.
    pub band: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Belt {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Armor {
    pub clearance: f64,
    pub length: f64,
    pub shoulder_layers: u32,
}

/// Worn on the trunk and arms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Top {
    /// 0 at the waist, 1 at the crotch, 1.5 at mid-thigh.
    pub length: f64,
    /// 0 at the shoulder, 0.5 at the elbow, 1 at the wrist.
    pub sleeve: f64,
    pub neck: Neck,
    pub belt: Option<Belt>,
    pub armor: Option<Armor>,
    /// What the chest, the hem and the sleeve's end are wider than the body,
    /// as shares of its girths.
    pub chest: f64,
    pub hem: f64,
    pub cuff: f64,
    /// 0 follows the body in below the chest, 1 hangs straight down.
    pub hang: f64,
    /// Bands at the hem and the sleeves' ends, in metres.
    pub hem_band: f64,
    pub cuff_band: f64,
}

/// Worn on the hips and legs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bottom {
    /// Where it sits: 0 at the hip joints to 1 at the waist.
    pub rise: f64,
    /// 0 at the crotch, 0.5 at the knee, 1 on the ground.
    pub length: f64,
    /// What it is wider than the body, as shares of its girths.
    pub hip: f64,
    pub thigh: f64,
    pub knee: f64,
    pub hem: f64,
    /// 0 follows the leg in, 1 hangs straight down.
    pub hang: f64,
    /// The bands at the waist and the legs' ends, in metres.
    pub waist_band: f64,
    pub hem_band: f64,
}

/// Worn on the feet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shoes {
    /// The sole under the foot, in metres: the wearer stands that much taller.
    pub sole: f64,
    /// The collar's height: 0 under the ankle to 1 a hand above it.
    pub collar: f64,
    /// What the shoe is longer and wider than the foot, in metres.
    pub room: f64,
    /// 0 a pointed toe to 1 a blunt one.
    pub toe: f64,
    /// Pairs of eyelets, 0 for none.
    pub laces: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GarmentKind {
    Top(Top),
    Bottom(Bottom),
    Shoes(Shoes),
}

/// Something to wear.
#[derive(Clone, Debug, PartialEq)]
pub struct Garment {
    pub name: String,
    pub kind: GarmentKind,
    /// The cloth's thickness, in metres.
    pub thickness: f64,
    /// The side of the square of cloth that a repeat of its maps covers, in
    /// metres.
    pub tile: f64,
    /// How stiff the cloth is, 0 silk to 1 board, which has no folds; `None` as its thickness and
    /// its hang tell.
    pub stiffness: Option<f64>,
    /// Which folds it has fallen into.
    pub seed: u64,
}

/// A garment as its wearer has it on.
#[derive(Clone, Debug, PartialEq)]
pub struct Worn {
    pub name: String,
    /// `cloth` and its `trim`; a shoe's `upper`, `trim`, `sole` and `laces`.
    /// Cloth is one sheet, to be drawn from both sides.
    pub parts: Vec<Part>,
    /// The joints that weigh its own shapes as they bend.
    pub bends: Vec<Bend>,
    /// The side of the square of cloth that its uvs unroll it on, in metres;
    /// 0 for shoes, whose uvs are their maps' repeats.
    pub span: f64,
    /// The creases of its cloth over those uvs, where it has any.
    pub creases: Option<Creases>,
}

impl Garment {
    /// The reason names the control out of range.
    pub fn check(&self) -> Result<(), String> {
        let within = |what: &str, x: f64, lo: f64, hi: f64| {
            (x >= lo && x <= hi)
                .then_some(())
                .ok_or_else(|| format!("{}.{what} {x} is outside {lo}..{hi}", self.name))
        };
        within("thickness", self.thickness, 0.0003, 0.01)?;
        within("tile", self.tile, 0.005, 5.0)?;
        if let Some(stiffness) = self.stiffness {
            within("stiffness", stiffness, 0.0, 1.0)?;
        }
        match &self.kind {
            GarmentKind::Top(t) => {
                if let Some(b) = t.belt {
                    within("belt.width", b.width, 0.025, 0.1)?;
                    within("belt.height", b.height, -0.08, 0.06)?;
                }
                if let Some(a) = t.armor {
                    within("armor.length", a.length, 0.5, 1.25)?;
                    within("armor.clearance", a.clearance, 0.006, 0.04)?;
                    within("armor.shoulderLayers", a.shoulder_layers.into(), 0.0, 4.0)?;
                }
                within("length", t.length, 0.0, 1.5)?;
                within("sleeve", t.sleeve, 0.0, 1.0)?;
                within("neck.width", t.neck.width, 0.0, 1.0)?;
                within("neck.front", t.neck.front, 0.0, 1.0)?;
                within("neck.back", t.neck.back, 0.0, 1.0)?;
                within("neck.shape", t.neck.shape, 1.0, 6.0)?;
                within("neck.band", t.neck.band, 0.0, 0.08)?;
                within("chest", t.chest, 0.0, 0.6)?;
                within("hem", t.hem, 0.0, 0.6)?;
                within("cuff", t.cuff, 0.0, 1.5)?;
                within("hang", t.hang, 0.0, 1.0)?;
                within("hemBand", t.hem_band, 0.0, 0.1)?;
                within("cuffBand", t.cuff_band, 0.0, 0.1)
            }
            GarmentKind::Bottom(b) => {
                within("rise", b.rise, 0.0, 1.0)?;
                within("length", b.length, 0.1, 1.0)?;
                within("hip", b.hip, 0.0, 0.5)?;
                within("thigh", b.thigh, 0.0, 1.0)?;
                within("knee", b.knee, 0.0, 1.5)?;
                within("hem", b.hem, 0.0, 2.5)?;
                within("hang", b.hang, 0.0, 1.0)?;
                within("waistBand", b.waist_band, 0.0, 0.1)?;
                within("hemBand", b.hem_band, 0.0, 0.1)
            }
            GarmentKind::Shoes(s) => {
                within("sole", s.sole, 0.004, 0.08)?;
                within("collar", s.collar, 0.0, 1.0)?;
                within("room", s.room, 0.004, 0.03)?;
                within("toe", s.toe, 0.0, 1.0)?;
                (s.laces <= 10)
                    .then_some(())
                    .ok_or_else(|| format!("{}.laces {} is outside 0..10", self.name, s.laces))
            }
        }
    }
}

/// How far what is worn on the feet lifts the person.
pub(super) fn lift(worn: &[Garment]) -> f64 {
    let soles = worn.iter().map(|g| match &g.kind {
        GarmentKind::Shoes(s) => s.sole,
        _ => 0.0,
    });
    soles.fold(0.0, f64::max)
}

/// The garments on the person, the first innermost, and which of the suit's
/// vertices they hide.
pub(super) fn dress(
    m: &Model,
    s: &Shaped,
    suit: &Suit,
    wear: &[Garment],
) -> Result<(Vec<Worn>, Vec<bool>), String> {
    let mut hidden = vec![false; m.template.len()];
    if wear.is_empty() {
        return Ok((Vec::new(), hidden));
    }
    for (i, g) in wear.iter().enumerate() {
        g.check()?;
        if wear[..i].iter().any(|w| w.name == g.name) {
            return Err(format!("two garments are named '{}'", g.name));
        }
    }
    let mut body = Body::new(m, s, suit)?;
    let mut out: Vec<Worn> = Vec::new();
    let mut hide = |under: &[bool]| {
        for (h, u) in hidden.iter_mut().zip(under) {
            *h |= u;
        }
    };
    // Cloth hangs over shoes, whichever is named first.
    for g in wear {
        if let GarmentKind::Shoes(own) = &g.kind {
            let (worn, under) = shoe::shoes(&mut body, g, own);
            hide(&under);
            out.push(worn);
        }
    }
    let mut pieces: Vec<cloth::Piece> = Vec::new();
    for g in wear
        .iter()
        .filter(|g| !matches!(g.kind, GarmentKind::Shoes(_)))
    {
        let laid = cloth::garment(&body, g)?;
        for p in &mut pieces {
            p.hide(&laid.hidden);
        }
        hide(&laid.hidden);
        pieces.push(laid.worn_by(&mut body));
    }
    out.extend(pieces.into_iter().map(|p| p.finish(&body)));
    out.sort_by_key(|w| wear.iter().position(|g| g.name == w.name));
    Ok((out, hidden))
}
