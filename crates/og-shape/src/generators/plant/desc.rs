//! What a plant is grown from: its levels of branches, its crown, its bark,
//! its leaves and flowers, an optional authored skeleton, and the one set
//! of limits every caller (the cook's `file.model` plant, og.procgen.plant)
//! is checked against ([`Plant::check`]).

use crate::generators::Mesh;
use og_core::form::Form;

use glam::DVec3;

/// The trunk and three levels of branches.
pub const LEVELS: usize = 4;

/// What one ez-tree unit is in metres: its presets (a trunk 37 long and
/// 1.4 thick for a medium oak) are about this scale, and the two rules
/// that read a radius (`gnarliness` and `force`) read it in these units.
pub const UNIT: f64 = 0.2;

/// The most branches and leaves a plant grows.
pub const MAX_BRANCHES: u64 = 20_000;
pub const MAX_LEAVES: u64 = 120_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Growth {
    /// Every branch continues from its own end, a level deeper.
    Deciduous,
    /// Branches end in a point and are shorter the higher they leave
    /// their parent: a conifer's cone.
    Evergreen,
    /// The stem ends in its branches, the youngest upright at its tip and
    /// the oldest hanging: a palm's fronds.
    Rosette,
}

/// One level of branches: 0 the trunk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// Its length (m).
    pub length: f64,
    /// The trunk's radius at its foot (m); a branch's as a share of its
    /// parent's radius where it leaves it.
    pub radius: f64,
    /// Sections along it and sides round it.
    pub sections: u32,
    pub segments: u32,
    /// How much of its radius is gone by its end (0..1).
    pub taper: f64,
    /// How far each section wanders from the last (radians, more on thin
    /// branches).
    pub gnarliness: f64,
    /// The turn round its own axis each section (radians).
    pub twist: f64,
    /// The branches a branch of this level grows (unused at the last level).
    pub children: u32,
    /// Its angle from its parent (degrees; unused for the trunk).
    pub angle: f64,
    /// Where along its parent the first of them may grow (0..1; unused
    /// for the trunk).
    pub start: f64,
    /// The rows they stand in round their parent, as [`Leaves::rows`]: 2 a
    /// flat spray, level with the ground. An evergreen's branchlets stand
    /// in two whatever this says, its boughs in whorls.
    pub rows: u32,
}

/// The volume a crown fills: its limbs bend back into it and stop past it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrownShape {
    /// Round to oval: most broadleaves.
    Ellipsoid,
    /// Widest at its foot, to a point: a conifer.
    Cone,
    /// As wide from foot to top: a poplar, a cypress.
    Column,
    /// Wide and flat on top: an acacia, a stone pine.
    Umbrella,
    /// Round on top, its last limbs hanging in a curtain below the
    /// crown's foot: a willow.
    Weeping,
}

/// How a crown fills its volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crown {
    /// Its shape; `None`: a cone for an evergreen, else an ellipsoid.
    pub shape: Option<CrownShape>,
    /// How deep its leaves reach in from its surface (0..1): 0 a thin
    /// shell of leaves round a bare inside, 1 leafy through.
    pub density: f64,
    /// How strongly limbs compete for space and light (0..1): 0 they
    /// grow as their levels say; above it each grows towards the
    /// emptier, brighter side, bends back into the crown, and the shaded
    /// inside keeps fewer leaves.
    pub competition: f64,
    /// How fully the limbs of a competing deciduous crown reach its
    /// envelope (0..1): 0 each is as long as its level says, and where
    /// they stop short the crown has a bay; 1 each that would is grown to
    /// end there, as far as `grow` lets it. A weeping crown's hanging last
    /// limbs keep their length.
    pub fill: f64,
}

/// What a long life does to a tree, over what its levels say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Veteran {
    /// How far its crown has opened (0..1): up to three in four of the
    /// limbs on its stem are gone, and those left bear only on their outer
    /// part, so it stands in clumps with the sky between them.
    pub opening: f64,
    /// How far a conifer's stem has lost its lead (0..1): 0 a spire, 1 a
    /// crooked top under a crown rounded off, its limbs of uneven length.
    pub rounding: f64,
    /// The share of its dead limbs that still stick out as stubs (0..1),
    /// fewer towards its foot, where they died first.
    pub snags: f64,
    /// The longest of them (m).
    pub snag_length: f64,
}

/// What grew on one side of a tree and the slope under it made of its shape.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lean {
    /// The way it leans, about +Y from +Z towards +X (radians).
    pub bearing: f64,
    /// How one-sided its crown is (0..1): at 1 the limbs on the far side
    /// are three tenths as long as they would be, those on the near side a
    /// third longer.
    pub crown: f64,
    /// How far its foot leans before the stem rights itself, over the lower
    /// third of it (radians): a tree on a creeping slope.
    pub sweep: f64,
}

/// What storms, shade and age took off a tree.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loss {
    /// The share of the limbs on its stem broken off short (0..1).
    pub broken: f64,
    /// The share of those left that are dead (0..1), the lower more often:
    /// bare, most of their twigs gone. 1: the whole tree is.
    pub dead: f64,
    /// The share of its height snapped off the top (0..0.9).
    pub top: f64,
}

/// The roots that run out from a stem's foot over the ground and into it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Roots {
    /// How many (0..16).
    pub count: u32,
    /// How far out the longest go (m).
    pub reach: f64,
    /// How far soil has washed off them (0..1): 0 they dive at the foot, 1
    /// they lie bare most of their way.
    pub bare: f64,
}

/// How far plants of one description differ. `height`, `crown`, `lean` and
/// `color` are what each copy a scatter places differs by, at no mesh of
/// its own; all five are what a set's [`super::individual`]s differ by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Variation {
    /// Taller or lower than written, a share either way (0..0.6).
    pub height: f64,
    /// A wider or narrower crown for its height, a share either way (0..0.6).
    pub crown: f64,
    /// The most it leans (radians).
    pub lean: f64,
    /// How bare its neighbours and storms leave the barest of a set (0..1).
    pub density: f64,
    /// Darker or paler, cooler or warmer (0..1).
    pub color: f64,
}

impl Default for Variation {
    fn default() -> Self {
        Variation {
            height: 0.2,
            crown: 0.18,
            lean: 0.07,
            density: 0.3,
            color: 0.3,
        }
    }
}

/// The pattern a bark's texture draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarkPattern {
    /// Fine streaks: a beech, a young stem.
    Smooth,
    /// Deep ridges along the stem: an oak, a pine's lower trunk.
    Furrowed,
    /// Scales parted by cracks: a pine, a spruce.
    Plates,
    /// Pale bark peeling in bands round the stem: a birch, a plane.
    Peeling,
    /// Rings round the stem: a bamboo, a palm, a cherry.
    Ringed,
    /// No bark but green flesh in ribs set with spines, round at its end: a
    /// column cactus.
    Ribbed,
}

/// The wood's surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bark {
    /// Linear colour the texture is tinted by.
    pub color: [f32; 3],
    pub roughness: f32,
    pub pattern: BarkPattern,
    /// How many times longer up the stem than across it a plate is
    /// ([`BarkPattern::Plates`]; 0.5..8): 1 a spruce's scales, 3 the long
    /// slabs of an old pine.
    pub plate_length: f64,
    /// How much of it pale crusts of lichen cover (0..1).
    pub lichen: f64,
    /// The bark of its younger wood; `None`: as below.
    pub upper: Option<UpperBark>,
}

/// Young bark, thin flakes like paper, over the top of a trunk whose foot
/// has grown another, and on every limb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UpperBark {
    /// Linear colour of a flake.
    pub color: [f32; 3],
    /// Where up the trunk it begins, a share of its height (0..1), and the
    /// share over which its colour comes in.
    pub from: f64,
    pub fade: f64,
}

/// How the crown's leaves are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Canopy {
    /// Each leaf near, leaf-cluster cards farther (a realistic look).
    Leaves,
    /// Solid flat-shaded masses of the leaves' extent (a faceted look).
    Masses,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeafShape {
    /// A broad leaf cupped along its midrib: six vertices round its
    /// [`LeafOutline`], which its texture cuts and veins.
    Blade,
    /// A conifer's tuft: four thin needles fanned in a cone round the
    /// leaf's stem (the cone's half-width a share of their length,
    /// `width`), sharing one root vertex: four triangles, no texture.
    Needles,
    /// A conifer's needle cluster as two crossed cards, the first facing
    /// as the leaf faces, for an alpha texture of a branchlet's needles
    /// ([`super::tuft_texture`]; uv 0..1, the twig's foot at the bottom).
    Tuft,
    /// A conifer's shoot, `size` long: a twig and the lesser ones that leave
    /// it to half its `width`, each clad in needles [`Leaves::needle`] long,
    /// which a texture cuts ([`super::textures::Sprig`]).
    Shoot,
    /// A flower of [`Plant::flowers`] on its stalk, `size` across, whose
    /// petals a texture cuts: what [`Plant::blossom`] has for leaves.
    Flower,
}

/// A broad leaf's outline ([`LeafShape::Blade`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafOutline {
    /// Lobes to a side, besides the one at its tip (0..12); 0 an unlobed leaf.
    pub lobes: u32,
    /// How far the bays between them reach to the midrib (0..1).
    pub lobe_depth: f64,
    /// How round a lobe's end is (0..1): 0 a point, 1 a half circle.
    pub lobe_round: f64,
    /// The angle side veins leave the midrib at (15..90 degrees), and with
    /// them the lobes and teeth: smaller points them further to the tip.
    pub vein_angle: f64,
    /// Teeth to a side (0..60), and how deep they cut, a share of the
    /// leaf's half width there (0..0.5).
    pub teeth: u32,
    pub tooth_depth: f64,
    /// Where along it the leaf is widest (0.1..0.9).
    pub widest: f64,
    /// How it closes at its tip and its stem (0..1): 0 blunt, 1 drawn out.
    pub tip: f64,
    pub base: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaves {
    pub shape: LeafShape,
    /// Leaves along each last-level branch (a deciduous one adds one at
    /// its end, where they grow that far).
    pub count: u32,
    /// How many square metres of leaf stand over each square metre of the
    /// crown's ground (0..20; a broadleaf in full leaf has 4 to 6). Given,
    /// it says how many leaves grow in place of `count`: as many on every
    /// last-level branch as make it up of the leaves the shade keeps.
    pub area_index: Option<f64>,
    /// The part of the branch they grow along (0..1 each): 0 to 0.2 is a
    /// rosette at a stem's foot, 0.5 to 1 leaves a bough's inner half bare.
    pub start: f64,
    pub end: f64,
    /// Their angle from the branch (degrees).
    pub angle: f64,
    /// How far a leaf's face turns from the branch's side towards the
    /// light it sees (0..1): the sky, and in a crown the side of the crown
    /// it grows on; 0 as it grows, 1 flat to that light, as most
    /// broadleaves hold theirs.
    pub facing: f64,
    /// The rows the leaves stand in round the branch: 0 anywhere round
    /// it; 2 in two rows, one to each side of it and level with the
    /// ground (a palm's or a fern's frond, a conifer's flat spray); more
    /// are spaced evenly round it from there.
    pub rows: u32,
    /// A leaf's length (m) and its width as a share of it.
    pub size: f64,
    pub width: f64,
    pub outline: LeafOutline,
    /// How long a [`LeafShape::Shoot`]'s needles are (m): a spruce's 0.017,
    /// a Scots pine's 0.055.
    pub needle: f64,
    /// Each leaf's size varies by this share either way (0..1).
    pub size_variance: f64,
    /// Diffuse reflectance (linear): each leaf takes one between the two,
    /// lighter or darker by `color_variation` (0..1).
    pub color: [f32; 3],
    pub color2: [f32; 3],
    pub color_variation: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flowers {
    /// The share of last-level branch ends that flower (0..1).
    pub share: f64,
    /// More places along each last-level branch that flower.
    pub count: u32,
    /// How many flowers open from one place, each on a stalk so long (m).
    pub cluster: u32,
    pub stalk: f64,
    pub petals: u32,
    /// A petal's length (m) and its width as a share of it.
    pub size: f64,
    pub width: f64,
    /// How far the petals lift from flat (degrees: 0 a daisy, 60 a tulip).
    pub cup: f64,
    /// How deep the tip of a petal is notched (0..1), as a cherry's is.
    pub notch: f64,
    /// The days it stands in flower; 0: its flowers come and go with its
    /// leaves. A plant that has such days is drawn in flower by a calendar
    /// only on those, and without one on the day it flowers most.
    pub bloom: f64,
    /// How many days before its leaves bud its first flowers open; negative:
    /// after.
    pub early: f64,
    /// Linear colours: each flower takes one between the two.
    pub color: [f32; 3],
    pub color2: [f32; 3],
    pub center_color: [f32; 3],
}

/// An authored limb, parent before child. Radii and centres share ring indices.
#[derive(Clone, Debug, PartialEq)]
pub struct Branch {
    pub parent: i32,
    pub path: Vec<DVec3>,
    pub radii: Vec<f64>,
    pub segments: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plant {
    /// The style it is drawn in; [`Form::LIFE`]: as the rest says.
    pub form: Form,
    pub botanical: bool,
    pub seed: u32,
    pub growth: Growth,
    /// Its low limbs live on in shade that kills a pine's, as a fir's or a
    /// spruce's do; a conifer of such a kind keeps its lead for life.
    pub shade_tolerant: bool,
    /// Metres between it and its neighbours in the stand it grew up in,
    /// which shaded its lower limbs away; 0: it stood alone.
    pub stand: f64,
    pub veteran: Veteran,
    pub lean: Lean,
    pub loss: Loss,
    pub roots: Roots,
    /// How far moss has grown over its wood (0..1): over what looks up,
    /// round the foot of its stem, and higher up the side that faces away
    /// from the sun where it stands.
    pub moss: f64,
    pub variation: Variation,
    /// Levels of branches past the trunk, 0 to 3.
    pub levels: u32,
    pub level: [Level; LEVELS],
    /// The direction branches bend towards (away, with a negative
    /// strength: a conifer's drooping boughs) and how fast.
    pub force_direction: DVec3,
    pub force_strength: f64,
    /// How many metres of thickness its wander and its force are told for
    /// ([`UNIT`]): a kind grown thinner or stouter than it is told takes as
    /// much less or more, and keeps its shape.
    pub unit: f64,
    pub crown: Crown,
    pub bark: Bark,
    pub canopy: Canopy,
    pub leaves: Option<Leaves>,
    pub flowers: Option<Flowers>,
    /// Authored trunk ring centres in metres; children grow from this
    /// curve instead of a wandering trunk. Empty uses procedural growth.
    pub path: Vec<DVec3>,
    /// Complete authored skeleton, exclusive with `path` and procedural growth.
    pub branches: Vec<Branch>,
    /// Optional box that keeps centreline rings; foliage can extend beyond it.
    pub bounds: Option<[DVec3; 2]>,
    /// Unit foliage pieces: x across, y along, z facing; transformed by
    /// each leaf/flower's declared length and width. Wind stays generated.
    pub leaf_mesh: Option<Mesh>,
    pub flower_mesh: Option<Mesh>,
}

impl Default for Level {
    fn default() -> Self {
        Level {
            length: 1.0,
            radius: 0.6,
            sections: 4,
            segments: 4,
            taper: 0.6,
            gnarliness: 0.1,
            twist: 0.0,
            children: 3,
            angle: 50.0,
            start: 0.3,
            rows: 0,
        }
    }
}

impl Default for Crown {
    fn default() -> Self {
        Crown {
            shape: None,
            density: 0.5,
            competition: 0.6,
            fill: 0.0,
        }
    }
}

impl Default for Veteran {
    fn default() -> Self {
        Veteran {
            opening: 0.0,
            rounding: 0.0,
            snags: 0.0,
            snag_length: 0.6,
        }
    }
}

impl Default for Bark {
    fn default() -> Self {
        Bark {
            color: [0.16, 0.115, 0.08],
            roughness: 0.9,
            pattern: BarkPattern::Furrowed,
            plate_length: 3.0,
            lichen: 0.0,
            upper: None,
        }
    }
}

impl Default for LeafOutline {
    /// Pointed, toothed and widest under its middle.
    fn default() -> Self {
        LeafOutline {
            lobes: 0,
            lobe_depth: 0.5,
            lobe_round: 1.0,
            vein_angle: 50.0,
            teeth: 9,
            tooth_depth: 0.12,
            widest: 0.35,
            tip: 0.5,
            base: 0.3,
        }
    }
}

impl Default for Leaves {
    fn default() -> Self {
        Leaves {
            shape: LeafShape::Blade,
            count: 24,
            area_index: None,
            start: 0.1,
            end: 1.0,
            angle: 45.0,
            facing: 0.7,
            rows: 0,
            size: 0.22,
            width: 0.55,
            outline: LeafOutline::default(),
            needle: 0.03,
            size_variance: 0.35,
            color: [0.032, 0.067, 0.008],
            color2: [0.064, 0.097, 0.01],
            color_variation: 0.3,
        }
    }
}

impl Default for Flowers {
    fn default() -> Self {
        Flowers {
            share: 1.0,
            count: 0,
            petals: 5,
            size: 0.04,
            width: 0.6,
            cup: 20.0,
            cluster: 1,
            stalk: 0.0,
            notch: 0.0,
            bloom: 0.0,
            early: 0.0,
            color: [1.0, 1.0, 1.0],
            color2: [1.0, 1.0, 1.0],
            center_color: [1.0, 0.7, 0.05],
        }
    }
}

impl Default for Plant {
    /// A broadleaf tree about 8 m tall with a round crown.
    fn default() -> Self {
        let level =
            |length, radius, sections, segments, gnarliness, children, angle, start| Level {
                length,
                radius,
                sections,
                segments,
                gnarliness,
                children,
                angle,
                start,
                ..Level::default()
            };
        Plant {
            form: Form::LIFE,
            botanical: false,
            seed: 1,
            growth: Growth::Deciduous,
            shade_tolerant: false,
            stand: 0.0,
            veteran: Veteran::default(),
            lean: Lean::default(),
            loss: Loss::default(),
            roots: Roots::default(),
            moss: 0.0,
            variation: Variation::default(),
            levels: 3,
            level: [
                level(4.2, 0.2, 8, 8, 0.05, 6, 0.0, 0.0),
                level(2.4, 0.7, 6, 6, 0.12, 4, 52.0, 0.45),
                level(1.6, 0.65, 4, 4, 0.14, 3, 48.0, 0.2),
                level(0.9, 0.7, 2, 3, 0.12, 0, 40.0, 0.15),
            ],
            force_direction: DVec3::Y,
            force_strength: 0.015,
            unit: UNIT,
            crown: Crown::default(),
            bark: Bark::default(),
            canopy: Canopy::Leaves,
            leaves: Some(Leaves::default()),
            flowers: None,
            path: Vec::new(),
            branches: Vec::new(),
            bounds: None,
            leaf_mesh: None,
            flower_mesh: None,
        }
    }
}

impl Plant {
    /// Its crown's shape, its growth's when it names none.
    pub fn crown_shape(&self) -> CrownShape {
        self.crown.shape.unwrap_or(match self.growth {
            Growth::Evergreen if self.veteran.rounding == 0.0 => CrownShape::Cone,
            _ => CrownShape::Ellipsoid,
        })
    }

    /// Whether it is a conifer that keeps its lead for life, as a fir or a
    /// spruce told no rounding does.
    pub fn keeps_lead(&self) -> bool {
        self.shade_tolerant && self.growth == Growth::Evergreen && self.veteran.rounding == 0.0
    }

    /// How fast its stem's shaded limbs live on with room: `exp(-this × the
    /// metres to its neighbours / its height)` of the stem is bare. Firs
    /// and spruces bear more shade than pines: measured in the same stands,
    /// spruces keep 46% of their height in crown and pines 32% (European
    /// Journal of Forest Research 2022, doi 10.1007/s10342-022-01481-5).
    /// How much more is chosen to look right, not measured.
    pub fn clears(&self) -> f64 {
        if self.shade_tolerant { 3.5 } else { 2.6 }
    }

    /// Whether a level of its branches stands in rows of its own
    /// ([`Level::rows`]), which a force bends out of level: told none, such
    /// a plant takes none.
    pub fn in_rows(&self) -> bool {
        self.growth != Growth::Evergreen && self.level[1..].iter().any(|l| l.rows > 0)
    }

    /// The limits every plant is held to, whoever describes it: refuses
    /// the first number outside them, naming it.
    pub fn check(&self) -> Result<(), String> {
        let range = |name: &str, v: f64, lo: f64, hi: f64| {
            if v.is_finite() && v >= lo && v <= hi {
                Ok(())
            } else {
                Err(format!("plant {name} must be {lo} to {hi}, not {v}"))
            }
        };
        let colour = |name: &str, c: [f32; 3]| {
            if c.iter().all(|v| v.is_finite() && *v >= 0.0) {
                Ok(())
            } else {
                Err(format!("plant {name} must be finite and nonnegative"))
            }
        };
        if self.levels > 3 {
            return Err(format!("plant levels must be 0 to 3, not {}", self.levels));
        }
        for (i, l) in self.level.iter().enumerate() {
            let at = |f: &str| format!("level {i} {f}");
            range(&at("length"), l.length, 0.0, 200.0)?;
            range(&at("radius"), l.radius, 0.0, 20.0)?;
            range(&at("sections"), f64::from(l.sections), 1.0, 64.0)?;
            range(&at("segments"), f64::from(l.segments), 3.0, 32.0)?;
            range(&at("taper"), l.taper, 0.0, 1.0)?;
            range(&at("gnarliness"), l.gnarliness, -2.0, 2.0)?;
            range(
                &at("twist"),
                l.twist,
                -std::f64::consts::PI,
                std::f64::consts::PI,
            )?;
            range(&at("children"), f64::from(l.children), 0.0, 400.0)?;
            range(&at("angle"), l.angle, 0.0, 175.0)?;
            range(&at("start"), l.start, 0.0, 1.0)?;
            range(&at("rows"), f64::from(l.rows), 0.0, 16.0)?;
        }
        if !self.force_direction.is_finite() {
            return Err("plant force direction must be finite".into());
        }
        range("stand", self.stand, 0.0, 200.0)?;
        let v = &self.veteran;
        range("veteran opening", v.opening, 0.0, 1.0)?;
        range("veteran rounding", v.rounding, 0.0, 1.0)?;
        range("veteran snags", v.snags, 0.0, 1.0)?;
        range("veteran snag length", v.snag_length, 0.02, 10.0)?;
        let aged = v.opening > 0.0 || v.rounding > 0.0 || v.snags > 0.0;
        if aged && (self.growth == Growth::Rosette || !self.branches.is_empty()) {
            return Err(
                "plant veteran does nothing with a rosette or authored branches: leave it out"
                    .into(),
            );
        }
        if v.rounding > 0.0 && self.growth != Growth::Evergreen {
            return Err(
                "plant veteran rounding is an evergreen's: other crowns are round already".into(),
            );
        }
        if v.snags > 0.0 && v.opening == 0.0 && self.stand == 0.0 {
            return Err(
                "plant veteran snags needs limbs that died: give an opening or a stand".into(),
            );
        }
        let (lean, loss) = (&self.lean, &self.loss);
        let v = &self.variation;
        range("variation height", v.height, 0.0, 0.6)?;
        range("variation crown", v.crown, 0.0, 0.6)?;
        range("variation lean", v.lean, 0.0, 0.53)?;
        range("variation density", v.density, 0.0, 1.0)?;
        range("variation color", v.color, 0.0, 1.0)?;
        if !lean.bearing.is_finite() {
            return Err("plant lean bearing must be finite".into());
        }
        range("lean crown", lean.crown, 0.0, 1.0)?;
        range("lean sweep", lean.sweep, 0.0, 1.2)?;
        range("loss broken", loss.broken, 0.0, 1.0)?;
        range("loss dead", loss.dead, 0.0, 1.0)?;
        range("loss top", loss.top, 0.0, 0.9)?;
        range("roots count", f64::from(self.roots.count), 0.0, 16.0)?;
        range("roots reach", self.roots.reach, 0.0, 20.0)?;
        range("roots bare", self.roots.bare, 0.0, 1.0)?;
        range("moss", self.moss, 0.0, 1.0)?;
        if lean.sweep > 0.0 && !(self.path.is_empty() && self.branches.is_empty()) {
            return Err("plant lean sweep bends a stem of its own: leave it out with an authored path or branches".into());
        }
        let limbs = lean.crown > 0.0 || *loss != Loss::default();
        if limbs
            && (self.growth == Growth::Rosette || !self.branches.is_empty() || self.levels == 0)
        {
            return Err(
                "plant lean crown and loss need limbs that grow from a stem: leave them out of a rosette, authored branches or a plant of no levels"
                    .into(),
            );
        }
        range("force strength", self.force_strength, -2.0, 2.0)?;
        range("unit", self.unit, 1e-6, 100.0)?;
        range("crown density", self.crown.density, 0.0, 1.0)?;
        range("crown competition", self.crown.competition, 0.0, 1.0)?;
        range("crown fill", self.crown.fill, 0.0, 1.0)?;
        if self.crown.fill > 0.0 {
            // Only limbs competing inside an envelope have one to reach.
            let unused = if self.growth != Growth::Deciduous {
                "an evergreen or a rosette"
            } else if !self.branches.is_empty() {
                "authored branches"
            } else if self.crown.competition == 0.0 {
                "a crown competition of 0"
            } else {
                ""
            };
            if !unused.is_empty() {
                return Err(format!(
                    "plant crown fill does nothing with {unused}: leave it 0"
                ));
            }
        }
        colour("bark colour", self.bark.color)?;
        range("bark roughness", f64::from(self.bark.roughness), 0.0, 1.0)?;
        range("bark plate length", self.bark.plate_length, 0.5, 8.0)?;
        if self.bark.pattern != BarkPattern::Plates
            && self.bark.plate_length != Bark::default().plate_length
        {
            return Err("plant bark plate length is read by plates alone: leave it out".into());
        }
        range("bark lichen", self.bark.lichen, 0.0, 1.0)?;
        if let Some(u) = &self.bark.upper {
            colour("upper bark colour", u.color)?;
            range("upper bark from", u.from, 0.0, 1.0)?;
            range("upper bark fade", u.fade, 0.0, 1.0)?;
        }
        if let Some(l) = &self.leaves {
            range("leaves count", f64::from(l.count), 0.0, 2000.0)?;
            range("leaves area index", l.area_index.unwrap_or(0.0), 0.0, 20.0)?;
            range("leaves start", l.start, 0.0, 1.0)?;
            range("leaves end", l.end, l.start, 1.0)?;
            range("leaves angle", l.angle, 0.0, 175.0)?;
            range("leaves facing", l.facing, 0.0, 1.0)?;
            range("leaves rows", f64::from(l.rows), 0.0, 16.0)?;
            range("leaves size", l.size, 0.001, 20.0)?;
            range("leaves width", l.width, 0.02, 4.0)?;
            let o = &l.outline;
            range("leaves outline lobes", f64::from(o.lobes), 0.0, 12.0)?;
            range("leaves outline lobe depth", o.lobe_depth, 0.0, 1.0)?;
            range("leaves outline lobe round", o.lobe_round, 0.0, 1.0)?;
            range("leaves outline vein angle", o.vein_angle, 15.0, 90.0)?;
            range("leaves outline teeth", f64::from(o.teeth), 0.0, 60.0)?;
            range("leaves outline tooth depth", o.tooth_depth, 0.0, 0.5)?;
            range("leaves outline widest", o.widest, 0.1, 0.9)?;
            range("leaves outline tip", o.tip, 0.0, 1.0)?;
            range("leaves outline base", o.base, 0.0, 1.0)?;
            range("leaves needle length", l.needle, 0.004, 0.3)?;
            range("leaves size variance", l.size_variance, 0.0, 1.0)?;
            colour("leaves colour", l.color)?;
            colour("leaves colour2", l.color2)?;
            range(
                "leaves colour variation",
                f64::from(l.color_variation),
                0.0,
                1.0,
            )?;
        }
        if let Some(f) = &self.flowers {
            range("flowers share", f.share, 0.0, 1.0)?;
            range("flowers count", f64::from(f.count), 0.0, 200.0)?;
            range("flowers petals", f64::from(f.petals), 1.0, 32.0)?;
            range("flowers size", f.size, 0.001, 5.0)?;
            range("flowers width", f.width, 0.02, 4.0)?;
            range("flowers cup", f.cup, 0.0, 90.0)?;
            range("flowers cluster", f64::from(f.cluster), 1.0, 24.0)?;
            range("flowers stalk", f.stalk, 0.0, 1.0)?;
            range("flowers notch", f.notch, 0.0, 1.0)?;
            range("flowers bloom", f.bloom, 0.0, 120.0)?;
            range("flowers early", f.early, -120.0, 120.0)?;
            colour("flowers colour", f.color)?;
            colour("flowers colour2", f.color2)?;
            colour("flowers centre colour", f.center_color)?;
        }
        Ok(())
    }
}

/// The leaf area over the ground of a crown painted as closed masses, and the
/// length (m) of the leaves that draw one.
const FULL_CROWN: f64 = 14.0;
const BROAD_LEAF: f64 = 0.22;
/// The simplicity from which a style draws a crown as a few round masses, not
/// as leaves.
pub(super) const MASSED: f64 = 0.8;
/// The crown density from which a kind's own masses are closed enough.
const CLOSED: f64 = 0.7;

impl Plant {
    /// This plant in flower, where it has days of its own for it
    /// ([`Flowers::bloom`]): its flowers stand where leaves do, so a crown of
    /// them is drawn near and far as one of leaves is.
    pub fn blossom(&self) -> Option<Plant> {
        let f = self.flowers.filter(|f| f.bloom > 0.0)?;
        let mut p = self.clone();
        p.botanical = false;
        (p.leaf_mesh, p.flower_mesh) = (None, None);
        p.leaves = Some(Leaves {
            shape: LeafShape::Flower,
            area_index: None,
            size: 2.0 * f.size,
            width: 1.0,
            color: f.color,
            color2: f.color2,
            color_variation: 0.2,
            ..Leaves::default()
        });
        Some(p)
    }

    /// This plant with its style's proportions: a stem a little stouter, and
    /// fewer, larger leaves that shade as much ground between them. A tree
    /// whose crown light falls through closes into masses: more leaf over its
    /// ground, in broader leaves, on limbs that reach its outline. How it
    /// branches is its own, so a kind keeps that outline.
    pub(super) fn styled(&self) -> Plant {
        let mut p = self.clone();
        let form = self.form;
        if form.is_life() || !self.branches.is_empty() {
            return p;
        }
        if self.levels > 0 {
            p.level[0].radius *= form.push(1.0, 1.5);
            p.level[1].radius *= form.push(1.0, 1.3);
        }
        if let Some(l) = &mut p.leaves {
            let all = l.count.max(1);
            l.count = form.count(l.count, (l.count / 4).max(1));
            // Their area between them, and the style's larger leaf.
            let kept = f64::from(l.count.max(1)) / f64::from(all);
            l.size *= form.push(1.0, 1.25) / kept.sqrt();
            if let Some(i) = &mut l.area_index {
                // All of it at half that density and under.
                let thin = (2.0 * (1.0 - self.crown.density / CLOSED)).clamp(0.0, 1.0);
                let by = form.simplicity * thin;
                let towards = |v: f64, full: f64| v + (full - v).max(0.0) * by;
                *i = towards(*i, FULL_CROWN);
                l.size = towards(l.size, BROAD_LEAF);
                p.crown.density = towards(p.crown.density, 1.0);
                if self.growth == Growth::Deciduous && self.crown.competition > 0.0 {
                    p.crown.fill = towards(p.crown.fill, 1.0);
                }
            }
        }
        // Fewer tones, farther apart: light leaves on dark wood.
        let tone = |c: &mut [f32; 3], full: f32| {
            let by = 1.0 + (full - 1.0) * form.simplicity as f32;
            *c = c.map(|v| (v * by).min(1.0));
        };
        if let (true, Some(l)) = (self.levels > 0, &mut p.leaves) {
            tone(&mut l.color, 2.0);
            tone(&mut l.color2, 2.0);
            tone(&mut p.bark.color, 0.4);
        }
        if let (0, Some(f)) = (self.levels, &mut p.flowers) {
            f.petals = form.count(f.petals, 5);
            f.size *= form.push(1.0, 1.6);
        }
        p
    }
}
