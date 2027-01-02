//! What props are made of: named slots, each of a stuff in a colour. The
//! textures and finish of a stuff are the host's (og-generation's `prop`);
//! here are only which stuff a slot is of and how its colour strays.

use super::{Make, maker::Maker};
use glam::DVec3;

/// A named share of a prop's surface, one material.
pub type Slot = &'static str;

/// The body: what the prop is mostly made of.
pub const MAIN: Slot = "main";
/// What sets it off: a top, mouldings, a frame.
pub const TRIM: Slot = "trim";
/// Hinges, handles, hoops, nails.
pub const METAL: Slot = "metal";
/// Cushions, shades, awnings, sacking.
pub const SOFT: Slot = "soft";
/// Panes, bottles, lamp glasses.
pub const GLASS: Slot = "glass";
/// What gives light.
pub const GLOW: Slot = "glow";
/// What it holds: books, jars, bread, logs. White, coloured a thing at a time.
pub const GOODS: Slot = "goods";
/// A face for the game's own picture: its uvs run 0 to 1 over the face.
pub const FACE: Slot = "face";
/// Where soot or shade keeps it dark: a firebox.
pub const INSIDE: Slot = "inside";
/// Tyres, hoses, soles.
pub const RUBBER: Slot = "rubber";
/// A vehicle's wheels, tyre and rim: white, coloured by its vertices.
pub const WHEEL: Slot = "wheel";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stuff {
    Pine,
    Oak,
    Walnut,
    Mahogany,
    Weathered,
    Painted,
    Iron,
    Steel,
    Brass,
    Copper,
    Enamel,
    Lacquer,
    Stone,
    Marble,
    Concrete,
    Brick,
    Ceramic,
    Clay,
    Glass,
    Mirror,
    Leather,
    Cloth,
    Canvas,
    Wicker,
    Rope,
    Rubber,
    Plastic,
    Paper,
    Light,
    Coachwork,
    Tinted,
    Foliage,
}

/// A slot's stuff and its colour: for a stuff with one of its own (oak,
/// iron) what that is multiplied with, else the colour itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finish {
    pub slot: Slot,
    pub stuff: Stuff,
    pub color: DVec3,
}

pub const fn rgb(r: f64, g: f64, b: f64) -> DVec3 {
    DVec3::new(r, g, b)
}

/// Paints a workshop would have used, muted by age.
const PAINTS: [DVec3; 7] = [
    rgb(0.10, 0.17, 0.13),
    rgb(0.09, 0.15, 0.22),
    rgb(0.28, 0.055, 0.04),
    rgb(0.52, 0.47, 0.36),
    rgb(0.22, 0.29, 0.27),
    rgb(0.36, 0.22, 0.07),
    rgb(0.62, 0.60, 0.54),
];

/// Dyes of upholstery and awnings.
const DYES: [DVec3; 7] = [
    rgb(0.24, 0.045, 0.04),
    rgb(0.05, 0.10, 0.17),
    rgb(0.07, 0.14, 0.08),
    rgb(0.42, 0.33, 0.20),
    rgb(0.30, 0.17, 0.06),
    rgb(0.16, 0.14, 0.13),
    rgb(0.46, 0.43, 0.37),
];

/// What cars are sprayed in: mostly greys, few bright.
const COATS: [DVec3; 12] = [
    rgb(0.68, 0.68, 0.66),
    rgb(0.42, 0.43, 0.44),
    rgb(0.14, 0.15, 0.16),
    rgb(0.018, 0.018, 0.02),
    rgb(0.025, 0.06, 0.17),
    rgb(0.33, 0.018, 0.014),
    rgb(0.10, 0.22, 0.33),
    rgb(0.03, 0.09, 0.055),
    rgb(0.45, 0.38, 0.27),
    rgb(0.52, 0.25, 0.02),
    rgb(0.24, 0.27, 0.25),
    rgb(0.12, 0.02, 0.03),
];

impl Stuff {
    /// Whether its colour is given, not its own.
    pub fn takes_colour(self) -> bool {
        use Stuff::*;
        matches!(
            self,
            Painted
                | Enamel
                | Lacquer
                | Ceramic
                | Glass
                | Leather
                | Cloth
                | Canvas
                | Plastic
                | Paper
                | Light
                | Coachwork
                | Tinted
                | Foliage
        )
    }

    /// A colour for it by the seed.
    pub fn colour(self, m: &mut Maker) -> DVec3 {
        let k = m.range(0.86, 1.12);
        let warm = m.stray(0.05);
        let near = rgb(k * (1.0 + warm), k, k * (1.0 - warm));
        match self {
            Stuff::Painted | Stuff::Enamel | Stuff::Plastic => m.pick(&PAINTS) * near,
            Stuff::Lacquer => m.pick(&PAINTS) * 1.1,
            Stuff::Cloth | Stuff::Canvas | Stuff::Foliage => m.pick(&DYES) * near,
            Stuff::Leather => {
                m.pick(&[
                    rgb(0.16, 0.075, 0.035),
                    rgb(0.07, 0.035, 0.02),
                    rgb(0.20, 0.035, 0.025),
                    rgb(0.035, 0.032, 0.03),
                    rgb(0.05, 0.075, 0.05),
                ]) * near
            }
            Stuff::Ceramic => {
                m.pick(&[
                    rgb(0.72, 0.70, 0.64),
                    rgb(0.60, 0.52, 0.38),
                    rgb(0.12, 0.19, 0.26),
                    rgb(0.22, 0.27, 0.18),
                    rgb(0.36, 0.20, 0.11),
                ]) * near
            }
            Stuff::Glass => m.pick(&[rgb(0.75, 0.82, 0.78), rgb(0.70, 0.78, 0.80)]),
            Stuff::Paper => rgb(0.66, 0.58, 0.43) * near,
            Stuff::Light => rgb(1.0, 0.72, 0.42),
            Stuff::Coachwork => m.pick(&COATS) * k,
            Stuff::Tinted => rgb(0.02, 0.026, 0.026),
            _ => near,
        }
    }
}

/// The wood a make is usually of.
pub fn wood(make: Make, m: &mut Maker) -> Stuff {
    match make {
        Make::Rustic => m.pick(&[Stuff::Weathered, Stuff::Pine, Stuff::Oak]),
        Make::Country => m.pick(&[Stuff::Oak, Stuff::Pine, Stuff::Oak]),
        Make::Classic => m.pick(&[Stuff::Walnut, Stuff::Mahogany]),
        Make::Industrial => m.pick(&[Stuff::Pine, Stuff::Weathered]),
        Make::Modern => m.pick(&[Stuff::Oak, Stuff::Walnut, Stuff::Pine]),
    }
}

/// Its fittings.
pub fn fittings(make: Make, m: &mut Maker) -> Stuff {
    match make {
        Make::Rustic | Make::Country => Stuff::Iron,
        Make::Classic => m.pick(&[Stuff::Brass, Stuff::Brass, Stuff::Iron]),
        Make::Industrial => m.pick(&[Stuff::Iron, Stuff::Steel]),
        Make::Modern => m.pick(&[Stuff::Steel, Stuff::Brass]),
    }
}

/// Its covers.
pub fn covers(make: Make, m: &mut Maker) -> Stuff {
    match make {
        Make::Rustic => m.pick(&[Stuff::Canvas, Stuff::Leather]),
        Make::Industrial => Stuff::Leather,
        _ => m.pick(&[Stuff::Cloth, Stuff::Cloth, Stuff::Leather]),
    }
}
