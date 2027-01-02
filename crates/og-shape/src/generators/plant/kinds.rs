//! The named kinds: a plant each, grown from these numbers unless the
//! description says otherwise, with how its leaves look (their light
//! through them and their year), so the cook's `file.model` plant and
//! og.procgen.plant grow the same oak.

use super::desc::{
    Bark, BarkPattern, Crown, CrownShape, Flowers, Growth, LeafOutline, LeafShape, Leaves, Level,
    Plant, UpperBark,
};

use glam::DVec3;
use og_core::form::Form;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Oak,
    Birch,
    Willow,
    Cherry,
    Pine,
    Fir,
    Spruce,
    Palm,
    Bamboo,
    Cactus,
    Shrub,
    Fern,
    Reed,
    Daisy,
    Tulip,
}

/// How a kind's leaves look: the light they let through (0..1) and how
/// they follow the year (0 evergreen, 1 deciduous), their autumn colours
/// (linear; `None`: the renderer's default orange and deep red) and the
/// days they run early (negative) or late.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlantLook {
    pub translucency: f32,
    pub season: f32,
    pub autumn_color: Option<[f32; 3]>,
    pub autumn_color2: Option<[f32; 3]>,
    pub season_shift: f32,
}

impl Default for PlantLook {
    fn default() -> Self {
        PlantLook {
            translucency: 0.9,
            season: 0.0,
            autumn_color: None,
            autumn_color2: None,
            season_shift: 0.0,
        }
    }
}

impl PlantLook {
    /// As a style's `form` has it: leaves that turn are fuller of light and
    /// of colour, as `Plant::styled` makes their summer's.
    pub fn styled(self, form: Form) -> Self {
        let by = form.simplicity as f32;
        if self.season <= 0.0 {
            return self;
        }
        let tone = |c: [f32; 3]| c.map(|v| (v * (1.0 + 0.6 * by)).min(1.0));
        PlantLook {
            translucency: self.translucency + (1.0 - self.translucency) * by,
            autumn_color: self.autumn_color.map(tone),
            autumn_color2: self.autumn_color2.map(tone),
            ..self
        }
    }
}

/// A level: length, radius, sections, segments, taper, gnarliness, twist,
/// children, angle, start.
#[allow(clippy::too_many_arguments)]
fn lv(
    length: f64,
    radius: f64,
    sections: u32,
    segments: u32,
    taper: f64,
    gnarliness: f64,
    twist: f64,
    children: u32,
    angle: f64,
    start: f64,
) -> Level {
    Level {
        length,
        radius,
        sections,
        segments,
        taper,
        gnarliness,
        twist,
        children,
        angle,
        start,
        rows: 0,
    }
}

fn bark(color: [f32; 3], pattern: BarkPattern) -> Bark {
    Bark {
        color,
        pattern,
        ..Bark::default()
    }
}

/// No competition: a plant too small or too regular for a crown.
const OPEN: Crown = Crown {
    shape: None,
    density: 0.5,
    competition: 0.0,
    fill: 0.0,
};

/// The unused fourth level.
fn twig() -> Level {
    lv(0.6, 0.6, 2, 3, 0.6, 0.1, 0.0, 0, 45.0, 0.2)
}

fn leaves(count: u32, size: f64, width: f64, color: [f32; 3], color2: [f32; 3]) -> Leaves {
    Leaves {
        shape: LeafShape::Blade,
        count,
        area_index: None,
        start: 0.1,
        end: 1.0,
        angle: 45.0,
        facing: 0.8,
        rows: 0,
        size,
        width,
        outline: LeafOutline::default(),
        needle: 0.03,
        size_variance: 0.4,
        color,
        color2,
        color_variation: 0.3,
    }
}

/// The outline of a grass's, a palm's or a bulb's leaf: a long blade with a
/// whole margin.
fn strap() -> LeafOutline {
    LeafOutline {
        teeth: 0,
        tooth_depth: 0.0,
        ..LeafOutline::default()
    }
}

fn base(seed: u32, levels: u32, force: f64, bark: Bark, level: [Level; 4]) -> Plant {
    Plant {
        seed,
        levels,
        level,
        force_direction: DVec3::Y,
        force_strength: force,
        bark,
        leaves: None,
        flowers: None,
        ..Plant::default()
    }
}

impl Kind {
    /// The kind's plant and its leaves' look.
    pub fn plant(self) -> (Plant, PlantLook) {
        let deciduous = |season_shift, autumn: Option<([f32; 3], [f32; 3])>| PlantLook {
            season: 1.0,
            autumn_color: autumn.map(|a| a.0),
            autumn_color2: autumn.map(|a| a.1),
            season_shift,
            ..PlantLook::default()
        };
        // A leathery leaf passes a good deal less of the light than it sends
        // back, a thin one about half as much again.
        let passing = |translucency, look: PlantLook| PlantLook {
            translucency,
            ..look
        };
        match self {
            Kind::Oak => {
                let mut p = base(
                    7,
                    3,
                    0.004,
                    bark([0.14, 0.1, 0.07], BarkPattern::Furrowed),
                    [
                        lv(5.4, 0.36, 10, 18, 0.68, 0.025, -0.2, 9, 0.0, 0.0),
                        // Spread the scaffold before it forks; leave the
                        // crotches clear instead of filling them with twigs.
                        lv(4.5, 0.7, 7, 9, 0.55, 0.12, 0.3, 5, 56.0, 0.36),
                        lv(2.6, 0.65, 5, 4, 0.65, 0.16, 0.0, 24, 50.0, 0.25),
                        lv(1.15, 0.7, 2, 3, 0.72, 0.12, 0.0, 0, 44.0, 0.05),
                    ],
                );
                p.leaves = Some(Leaves {
                    start: 0.04,
                    angle: 58.0,
                    facing: 0.65,
                    size_variance: 0.38,
                    outline: LeafOutline {
                        lobes: 4,
                        lobe_depth: 0.42,
                        lobe_round: 0.9,
                        vein_angle: 48.0,
                        teeth: 0,
                        tooth_depth: 0.0,
                        widest: 0.62,
                        tip: 0.15,
                        base: 0.55,
                    },
                    // Oak leaves run 7 to 15 cm, a closed crown's index 4 to 6.
                    area_index: Some(4.0),
                    ..leaves(32, 0.11, 0.68, [0.026, 0.057, 0.007], [0.056, 0.091, 0.01])
                });
                p.crown.density = 0.7;
                p.crown.competition = 0.5;
                (
                    p,
                    passing(
                        0.38,
                        deciduous(10.0, Some(([0.25, 0.09, 0.016], [0.15, 0.055, 0.014]))),
                    ),
                )
            }
            Kind::Birch => {
                let mut p = base(
                    7,
                    3,
                    // Its long shoots hang a little.
                    -0.006,
                    bark([0.62, 0.6, 0.55], BarkPattern::Peeling),
                    [
                        lv(6.5, 0.11, 10, 6, 0.5, 0.02, 0.0, 24, 0.0, 0.0),
                        lv(1.8, 0.45, 5, 3, 0.6, 0.08, 0.0, 5, 38.0, 0.35),
                        lv(0.9, 0.55, 4, 3, 0.6, 0.15, 0.0, 8, 45.0, 0.3),
                        lv(0.55, 0.6, 3, 3, 0.6, 0.18, 0.0, 0, 40.0, 0.2),
                    ],
                );
                // Only its stem is white: limbs and twigs are brown.
                p.bark.upper = Some(UpperBark {
                    color: [0.13, 0.092, 0.07],
                    from: 0.94,
                    fade: 0.05,
                });
                p.crown.shape = Some(CrownShape::Column);
                // Light-demanding, with an open interior and a narrow leader.
                p.crown.density = 0.35;
                p.crown.competition = 0.6;
                p.leaves = Some(Leaves {
                    outline: LeafOutline {
                        teeth: 14,
                        tooth_depth: 0.16,
                        widest: 0.3,
                        tip: 0.65,
                        base: 0.32,
                        ..LeafOutline::default()
                    },
                    // Birch leaves run 3 to 7 cm. Its index is an estimate:
                    // under an oak's, for a crown that lets light through.
                    area_index: Some(3.0),
                    ..leaves(20, 0.055, 0.7, [0.038, 0.074, 0.008], [0.075, 0.107, 0.011])
                });
                (
                    p,
                    passing(
                        0.55,
                        deciduous(-5.0, Some(([0.5, 0.36, 0.03], [0.42, 0.24, 0.02]))),
                    ),
                )
            }
            Kind::Willow => {
                let mut p = base(
                    3,
                    3,
                    // Support the arch. The weeping habit already turns
                    // the terminal shoots down independently of gravity.
                    -0.018,
                    bark([0.12, 0.1, 0.07], BarkPattern::Furrowed),
                    [
                        lv(3.2, 0.32, 6, 8, 0.6, 0.05, 0.0, 5, 0.0, 0.0),
                        lv(4.5, 0.55, 6, 5, 0.6, 0.06, 0.0, 8, 45.0, 0.55),
                        lv(2.4, 0.45, 4, 3, 0.6, 0.06, 0.0, 9, 55.0, 0.2),
                        lv(3.6, 0.35, 7, 3, 0.6, 0.03, 0.0, 0, 40.0, 0.1),
                    ],
                );
                p.crown.shape = Some(CrownShape::Weeping);
                p.crown.competition = 0.4;
                p.leaves = Some(Leaves {
                    start: 0.05,
                    angle: 35.0,
                    facing: 0.3,
                    outline: LeafOutline {
                        teeth: 30,
                        tooth_depth: 0.05,
                        widest: 0.42,
                        tip: 0.62,
                        base: 0.53,
                        ..LeafOutline::default()
                    },
                    ..leaves(30, 0.26, 0.38, [0.036, 0.07, 0.011], [0.066, 0.099, 0.015])
                });
                (
                    p,
                    passing(
                        0.55,
                        deciduous(-10.0, Some(([0.42, 0.36, 0.06], [0.3, 0.26, 0.05]))),
                    ),
                )
            }
            Kind::Cherry => {
                let mut p = base(
                    11,
                    3,
                    0.003,
                    bark([0.13, 0.095, 0.08], BarkPattern::Peeling),
                    [
                        // A short stem that parts low into a wide, flat crown.
                        lv(1.9, 0.19, 7, 16, 0.5, 0.12, -0.2, 7, 0.0, 0.0),
                        lv(4.2, 0.6, 9, 8, 0.6, 0.15, 0.25, 9, 62.0, 0.55),
                        lv(2.0, 0.5, 5, 4, 0.65, 0.16, 0.0, 18, 52.0, 0.3),
                        lv(0.8, 0.5, 2, 3, 0.7, 0.12, 0.0, 0, 44.0, 0.05),
                    ],
                );
                p.leaves = Some(Leaves {
                    start: 0.04,
                    angle: 55.0,
                    facing: 0.6,
                    outline: LeafOutline {
                        teeth: 24,
                        tooth_depth: 0.07,
                        widest: 0.52,
                        tip: 0.75,
                        base: 0.35,
                        ..LeafOutline::default()
                    },
                    area_index: Some(3.2),
                    ..leaves(24, 0.1, 0.52, [0.034, 0.066, 0.009], [0.062, 0.095, 0.012])
                });
                p.crown.shape = Some(CrownShape::Umbrella);
                p.crown.density = 0.75;
                p.crown.competition = 0.5;
                p.crown.fill = 0.5;
                // A Yoshino cherry's: three to five on a stalk each from one
                // bud, all before the leaves.
                p.flowers = Some(Flowers {
                    count: 9,
                    cluster: 5,
                    stalk: 0.028,
                    petals: 5,
                    size: 0.022,
                    width: 0.96,
                    cup: 18.0,
                    notch: 0.35,
                    bloom: 14.0,
                    early: 12.0,
                    color: [0.76, 0.43, 0.53],
                    color2: [0.8, 0.62, 0.68],
                    center_color: [0.5, 0.16, 0.2],
                    ..Flowers::default()
                });
                (
                    p,
                    passing(
                        0.5,
                        deciduous(-4.0, Some(([0.42, 0.13, 0.02], [0.3, 0.05, 0.02]))),
                    ),
                )
            }
            Kind::Pine => {
                let mut p = base(
                    3,
                    2,
                    -0.005,
                    bark([0.15, 0.105, 0.078], BarkPattern::Plates),
                    [
                        lv(13.0, 0.25, 14, 9, 0.9, 0.01, 0.0, 80, 0.0, 0.0),
                        lv(4.2, 0.34, 6, 4, 0.72, 0.05, 0.0, 14, 96.0, 0.14),
                        lv(1.55, 0.58, 2, 3, 0.65, 0.04, 0.0, 2, 55.0, 0.12),
                        twig(),
                    ],
                );
                p.bark.upper = Some(UpperBark {
                    color: [0.3, 0.193, 0.122],
                    from: 0.36,
                    fade: 0.16,
                });
                p.growth = Growth::Evergreen;
                // Grown, it has begun to lose its spire.
                p.veteran.rounding = 0.5;
                p.crown.competition = 0.2;
                p.crown.density = 0.88;
                p.leaves = Some(Leaves {
                    shape: LeafShape::Shoot,
                    start: 0.05,
                    needle: 0.055,
                    angle: 44.0,
                    facing: 0.6,
                    size_variance: 0.24,
                    ..leaves(14, 0.5, 0.85, [0.027, 0.05, 0.016], [0.047, 0.076, 0.022])
                });
                (
                    p,
                    PlantLook {
                        translucency: 0.4,
                        ..PlantLook::default()
                    },
                )
            }
            Kind::Fir => {
                // The trunk carries fewer annual whorls than pine. Most of
                // the foliage lies on the two ranks of lateral branchlets.
                let (mut p, mut look) = Kind::Pine.plant();
                p.bark = Bark {
                    plate_length: 1.2,
                    ..bark([0.12, 0.085, 0.066], BarkPattern::Plates)
                };
                p.veteran.rounding = 0.0;
                p.shade_tolerant = true;
                p.level[0] = lv(14.8, 0.24, 21, 9, 0.93, 0.014, 0., 53, 0., 0.);
                p.level[1] = lv(4.65, 0.31, 8, 4, 0.76, 0.072, 0., 19, 94., 0.19);
                p.level[2] = lv(1.66, 0.47, 4, 3, 0.75, 0.065, 0., 0, 64., 0.23);
                p.crown.competition = 0.12;
                p.crown.density = 0.69;
                p.leaves = Some(Leaves {
                    shape: LeafShape::Shoot,
                    rows: 2,
                    start: 0.09,
                    needle: 0.024,
                    angle: 51.,
                    facing: 0.32,
                    size_variance: 0.32,
                    ..leaves(15, 0.36, 0.71, [0.012, 0.03, 0.014], [0.028, 0.052, 0.018])
                });
                look.translucency = 0.24;
                (p, look)
            }
            Kind::Spruce => {
                // Narrow and close-tiered: the boughs come down off the stem
                // and lift at their ends, their branchlets hanging.
                let (mut p, mut look) = Kind::Fir.plant();
                p.bark = Bark {
                    plate_length: 1.0,
                    ..bark([0.15, 0.105, 0.085], BarkPattern::Plates)
                };
                p.force_strength = -0.004;
                p.level[0] = lv(16.0, 0.23, 14, 9, 0.93, 0.008, 0., 95, 0., 0.);
                p.level[1] = lv(3.3, 0.28, 8, 4, 0.78, 0.05, 0., 16, 112., 0.1);
                p.level[2] = lv(1.2, 0.36, 4, 3, 0.75, 0.05, 0., 0, 68., 0.16);
                p.crown.competition = 0.1;
                p.crown.density = 0.8;
                p.leaves = Some(Leaves {
                    shape: LeafShape::Shoot,
                    rows: 0,
                    start: 0.06,
                    needle: 0.017,
                    angle: 48.,
                    facing: 0.2,
                    size_variance: 0.3,
                    ..leaves(11, 0.42, 0.66, [0.014, 0.033, 0.016], [0.03, 0.054, 0.022])
                });
                look.translucency = 0.26;
                (p, look)
            }
            Kind::Palm => {
                let mut p = base(
                    4,
                    1,
                    -0.016,
                    bark([0.2, 0.15, 0.1], BarkPattern::Ringed),
                    [
                        lv(7.0, 0.17, 10, 7, 0.3, 0.025, 0.0, 17, 0.0, 0.0),
                        lv(3.3, 0.22, 8, 3, 0.8, 0.02, 0.0, 3, 62.0, 0.97),
                        lv(1.2, 0.6, 3, 3, 0.6, 0.12, 0.0, 2, 50.0, 0.3),
                        twig(),
                    ],
                );
                p.growth = Growth::Rosette;
                p.crown = OPEN;
                p.leaves = Some(Leaves {
                    rows: 2,
                    start: 0.12,
                    angle: 62.0,
                    facing: 0.7,
                    size_variance: 0.15,
                    outline: strap(),
                    ..leaves(44, 0.7, 0.13, [0.028, 0.06, 0.01], [0.052, 0.09, 0.013])
                });
                let look = PlantLook {
                    translucency: 0.5,
                    ..PlantLook::default()
                };
                (p, look)
            }
            Kind::Bamboo => {
                let mut p = base(
                    6,
                    2,
                    -0.004,
                    bark([0.2, 0.32, 0.08], BarkPattern::Ringed),
                    [
                        lv(7.0, 0.035, 12, 6, 0.35, 0.006, 0.0, 16, 0.0, 0.0),
                        lv(0.8, 0.3, 3, 3, 0.6, 0.05, 0.0, 2, 55.0, 0.35),
                        lv(0.45, 0.6, 2, 3, 0.6, 0.12, 0.0, 2, 40.0, 0.3),
                        twig(),
                    ],
                );
                p.crown = OPEN;
                p.leaves = Some(Leaves {
                    angle: 30.0,
                    facing: 0.5,
                    outline: strap(),
                    ..leaves(7, 0.22, 0.16, [0.043, 0.08, 0.009], [0.075, 0.107, 0.011])
                });
                (p, PlantLook::default())
            }
            Kind::Cactus => {
                let mut p = base(
                    2,
                    1,
                    0.12,
                    bark([0.125, 0.15, 0.092], BarkPattern::Ribbed),
                    [
                        lv(2.6, 0.17, 14, 10, 0.12, 0.008, 0.0, 3, 0.0, 0.0),
                        lv(1.2, 0.62, 12, 8, 0.12, 0.01, 0.0, 3, 88.0, 0.35),
                        lv(1.2, 0.6, 3, 3, 0.6, 0.12, 0.0, 2, 50.0, 0.3),
                        twig(),
                    ],
                );
                p.crown = OPEN;
                p.flowers = Some(Flowers {
                    share: 0.4,
                    petals: 12,
                    size: 0.06,
                    width: 0.4,
                    cup: 35.0,
                    color: [0.78, 0.74, 0.6],
                    color2: [0.78, 0.74, 0.6],
                    center_color: [0.8, 0.6, 0.12],
                    ..Flowers::default()
                });
                (p, PlantLook::default())
            }
            Kind::Shrub => {
                let mut p = base(
                    11,
                    3,
                    -0.001,
                    bark([0.16, 0.115, 0.08], BarkPattern::Smooth),
                    [
                        lv(0.08, 0.06, 2, 4, 0.6, 0.11, 0.3, 11, 0.0, 0.0),
                        // Stems from the ground, some up and some arching
                        // over, no two as long.
                        lv(1.3, 0.4, 7, 4, 0.6, 0.17, 0.0, 6, 36.0, 0.15),
                        lv(0.55, 0.6, 4, 3, 0.6, 0.14, 0.0, 5, 46.0, 0.2),
                        lv(0.26, 0.6, 3, 3, 0.6, 0.12, 0.0, 0, 48.0, 0.1),
                    ],
                );
                p.crown.density = 0.7;
                p.crown.competition = 0.12;
                p.leaves = Some(Leaves {
                    start: 0.0,
                    angle: 52.0,
                    size_variance: 0.4,
                    ..leaves(11, 0.062, 0.58, [0.03, 0.058, 0.01], [0.056, 0.084, 0.014])
                });
                p.flowers = Some(Flowers {
                    share: 0.5,
                    count: 0,
                    petals: 5,
                    size: 0.024,
                    width: 0.95,
                    cup: 25.0,
                    color: [0.9, 0.25, 0.4],
                    color2: [1.0, 0.6, 0.7],
                    ..Flowers::default()
                });
                (p, deciduous(0.0, None))
            }
            Kind::Fern => {
                let mut p = base(
                    2,
                    1,
                    -0.0012,
                    bark([0.08, 0.2, 0.04], BarkPattern::Smooth),
                    [
                        lv(0.04, 0.02, 1, 3, 0.6, 0.04, 0.0, 11, 0.0, 0.0),
                        lv(0.75, 0.3, 7, 3, 0.9, 0.03, 0.0, 3, 34.0, 0.2),
                        lv(1.2, 0.6, 3, 3, 0.6, 0.12, 0.0, 2, 50.0, 0.3),
                        twig(),
                    ],
                );
                p.crown = OPEN;
                p.leaves = Some(Leaves {
                    rows: 2,
                    start: 0.12,
                    angle: 72.0,
                    facing: 1.0,
                    size_variance: 0.1,
                    ..leaves(30, 0.11, 0.3, [0.03, 0.075, 0.012], [0.055, 0.1, 0.016])
                });
                (
                    p,
                    deciduous(0.0, Some(([0.28, 0.15, 0.04], [0.18, 0.09, 0.03]))),
                )
            }
            Kind::Reed => {
                let mut p = base(
                    9,
                    1,
                    -0.0004,
                    bark([0.25, 0.32, 0.1], BarkPattern::Smooth),
                    [
                        lv(0.03, 0.012, 1, 3, 0.6, 0.04, 0.0, 7, 0.0, 0.0),
                        lv(1.5, 0.4, 6, 3, 0.6, 0.015, 0.0, 3, 7.0, 0.0),
                        lv(1.2, 0.6, 3, 3, 0.6, 0.12, 0.0, 2, 50.0, 0.3),
                        twig(),
                    ],
                );
                p.crown = OPEN;
                p.leaves = Some(Leaves {
                    rows: 2,
                    end: 0.7,
                    angle: 18.0,
                    facing: 0.2,
                    size_variance: 0.3,
                    outline: strap(),
                    ..leaves(4, 0.55, 0.05, [0.045, 0.08, 0.014], [0.08, 0.11, 0.02])
                });
                p.flowers = Some(Flowers {
                    share: 0.7,
                    petals: 9,
                    size: 0.13,
                    width: 0.2,
                    cup: 82.0,
                    color: [0.35, 0.24, 0.12],
                    color2: [0.5, 0.4, 0.22],
                    center_color: [0.3, 0.2, 0.1],
                    ..Flowers::default()
                });
                (
                    p,
                    deciduous(0.0, Some(([0.42, 0.33, 0.16], [0.3, 0.22, 0.1]))),
                )
            }
            Kind::Daisy => {
                let mut p = base(
                    5,
                    0,
                    0.0,
                    bark([0.1, 0.25, 0.05], BarkPattern::Smooth),
                    [
                        lv(0.4, 0.006, 4, 3, 0.3, 0.02, 0.0, 5, 0.0, 0.0),
                        lv(2.0, 0.6, 5, 4, 0.6, 0.1, 0.0, 3, 55.0, 0.45),
                        lv(1.2, 0.6, 3, 3, 0.6, 0.12, 0.0, 2, 50.0, 0.3),
                        twig(),
                    ],
                );
                p.crown = OPEN;
                p.leaves = Some(Leaves {
                    start: 0.0,
                    end: 0.3,
                    angle: 65.0,
                    facing: 1.0,
                    ..leaves(7, 0.09, 0.38, [0.036, 0.075, 0.009], [0.064, 0.099, 0.012])
                });
                p.flowers = Some(Flowers {
                    petals: 14,
                    size: 0.055,
                    width: 0.3,
                    cup: 8.0,
                    ..Flowers::default()
                });
                (p, PlantLook::default())
            }
            Kind::Tulip => {
                let mut p = base(
                    8,
                    0,
                    0.0,
                    bark([0.1, 0.26, 0.05], BarkPattern::Smooth),
                    [
                        lv(0.38, 0.007, 4, 3, 0.2, 0.015, 0.0, 5, 0.0, 0.0),
                        lv(2.0, 0.6, 5, 4, 0.6, 0.1, 0.0, 3, 55.0, 0.45),
                        lv(1.2, 0.6, 3, 3, 0.6, 0.12, 0.0, 2, 50.0, 0.3),
                        twig(),
                    ],
                );
                p.crown = OPEN;
                p.leaves = Some(Leaves {
                    rows: 2,
                    start: 0.0,
                    end: 0.15,
                    angle: 18.0,
                    facing: 0.2,
                    outline: strap(),
                    ..leaves(3, 0.26, 0.22, [0.045, 0.085, 0.03], [0.045, 0.085, 0.03])
                });
                p.flowers = Some(Flowers {
                    petals: 6,
                    size: 0.06,
                    width: 0.62,
                    cup: 68.0,
                    color: [0.85, 0.05, 0.06],
                    color2: [0.95, 0.3, 0.05],
                    center_color: [0.1, 0.08, 0.02],
                    ..Flowers::default()
                });
                (p, PlantLook::default())
            }
        }
    }
}
