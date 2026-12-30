//! Props: furniture, household things, what stands in a street and what drives
//! along it, each made from a few numbers as a joiner or a smith would make it. A prop faces +z
//! and stands on y = 0 about the middle of its footprint; one that hangs
//! from a ceiling hangs down from y = 0.
//!
//! - A kind (`Kind`) is a routine that puts members together ([`Maker`]):
//!   boards with their grain along them and eased edges, turned and bent
//!   members, cushions, cloth. No kind writes triangles.
//! - A make (`Make`) says how the work is done: its woods, how thick and how
//!   true its members are and which legs and backs it is given.
//! - The seed draws what the description leaves out, and moves each measure
//!   by `variation`; a measure given is met exactly.
//! - What can be sat on, opened, held or stood on is marked ([`Spot`],
//!   [`Move`]), and it collides as a few boxes and cylinders ([`Solid`]).

mod arms;
mod case;
mod facade;
mod guns;
mod household;
mod hulls;
mod lights;
pub mod maker;
mod seating;
mod street;
pub mod stuff;
mod support;
mod tables;
mod vehicles;
mod vessels;

use super::Mesh;
use glam::{DMat4, DQuat, DVec2, DVec3, Vec3};
use maker::Maker;
use og_core::form::Form;
use og_core::math::double::PI;
use std::collections::BTreeMap;
use stuff::{Finish, Slot, Stuff};

macro_rules! kinds {
    ($($name:ident: $x:literal $y:literal $z:literal,)*) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum Kind {
            #[default]
            $($name,)*
        }

        impl Kind {
            pub const ALL: &[Kind] = &[$(Kind::$name,)*];

            /// Its usual width, height and depth in metres.
            pub fn size(self) -> DVec3 {
                match self {
                    $(Kind::$name => DVec3::new($x, $y, $z),)*
                }
            }
        }
    };
}
#[rustfmt::skip]
mod list {
    use super::*;
    kinds! {
        Table: 1.6 0.75 0.85,
        Desk: 1.35 0.75 0.65,
        Chair: 0.46 0.92 0.5,
        Armchair: 0.74 0.95 0.78,
        Stool: 0.36 0.46 0.36,
        Bench: 1.5 0.46 0.36,
        Sofa: 1.9 0.84 0.88,
        Bed: 1.1 1.05 2.05,
        Cabinet: 1.1 1.0 0.45,
        Wardrobe: 1.2 2.0 0.58,
        Drawers: 0.95 0.9 0.48,
        Shelf: 1.0 1.9 0.32,
        Counter: 2.4 1.05 0.62,
        Chest: 0.95 0.52 0.5,
        Crate: 0.7 0.5 0.5,
        Barrel: 0.62 0.88 0.62,
        Bucket: 0.3 0.29 0.3,
        Basket: 0.42 0.27 0.42,
        Sack: 0.42 0.62 0.34,
        Jar: 0.17 0.24 0.17,
        Bottle: 0.078 0.29 0.078,
        Plate: 0.25 0.024 0.25,
        Bowl: 0.17 0.075 0.17,
        Mug: 0.085 0.115 0.085,
        Jug: 0.16 0.25 0.16,
        Pot: 0.32 0.27 0.32,
        Pan: 0.28 0.05 0.28,
        Book: 0.16 0.035 0.23,
        Candlestick: 0.1 0.3 0.1,
        Lamp: 0.3 0.5 0.3,
        FloorLamp: 0.42 1.6 0.42,
        Pendant: 0.38 0.9 0.38,
        Chandelier: 0.95 1.0 0.95,
        Lantern: 0.18 0.34 0.18,
        Sconce: 0.14 0.34 0.17,
        Stove: 0.8 0.85 0.62,
        Hearth: 1.7 1.35 0.65,
        Rug: 2.2 0.0 1.4,
        Mirror: 0.6 0.9 0.04,
        StreetLamp: 0.5 3.8 0.5,
        Sign: 0.9 0.75 0.06,
        Signpost: 1.0 2.3 0.2,
        NoticeBoard: 1.5 2.0 0.35,
        Stall: 2.4 2.4 1.5,
        Fence: 2.4 1.05 0.12,
        Gate: 1.1 1.1 0.12,
        Bollard: 0.18 0.9 0.18,
        Well: 1.5 2.4 1.5,
        Cart: 1.3 1.1 2.7,
        Bin: 0.48 0.95 0.48,
        Mailbox: 0.45 1.45 0.4,
        Planter: 0.9 0.45 0.4,
        Hydrant: 0.32 0.78 0.32,
        Trough: 1.5 0.5 0.5,
        Ladder: 0.45 2.6 0.09,
        Sedan: 1.8 1.45 4.6,
        Hatchback: 1.75 1.49 4.0,
        Van: 1.95 2.1 5.1,
        Truck: 2.1 2.6 6.4,
        Sword: 0.2 0.96 0.035,
        Dagger: 0.1 0.34 0.028,
        Axe: 0.2 0.75 0.035,
        Mace: 0.13 0.7 0.11,
        Spear: 0.09 2.1 0.035,
        Staff: 0.09 1.65 0.08,
        Bow: 0.035 1.5 0.24,
        Crossbow: 0.62 0.17 0.8,
        Arrow: 0.03 0.03 0.76,
        Shield: 0.6 0.76 0.12,
        Pistol: 0.034 0.14 0.21,
        Rifle: 0.055 0.24 0.98,
        Cannon: 1.35 1.1 2.4,
        Rowboat: 1.45 0.75 4.0,
        Motorboat: 2.4 2.1 6.8,
        Sailboat: 2.8 11.0 9.0,
        Ship: 7.6 26.0 32.0,
        Freighter: 14.0 22.0 88.0,
        Fascia: 3.0 0.6 0.16,
        Awning: 2.6 0.85 1.2,
        WindowBox: 1.0 0.2 0.22,
        Shutters: 1.0 1.25 0.05,
        Gutter: 4.0 0.15 0.13,
        Downpipe: 0.2 5.2 0.16,
        Letterbox: 0.34 0.32 0.12,
        WallLamp: 0.24 0.5 0.36,
        Clothesline: 4.2 1.15 0.1,
    }
}
pub use list::Kind;

impl Kind {
    /// Whether no floor dirties it: it is carried in the hand, or floats.
    fn off_ground(self) -> bool {
        use Kind::*;
        matches!(
            self,
            Sword
                | Dagger
                | Axe
                | Mace
                | Spear
                | Staff
                | Bow
                | Crossbow
                | Arrow
                | Shield
                | Pistol
                | Rifle
                | Rowboat
                | Motorboat
                | Sailboat
                | Ship
                | Freighter
        )
    }
}

/// How the work is done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Make {
    Rustic,
    #[default]
    Country,
    Classic,
    Industrial,
    Modern,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegShape {
    Square,
    Taper,
    Turned,
    Round,
    Splayed,
    Trestle,
    Slab,
    Pedestal,
    Cross,
    Sled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Legs {
    pub shape: Option<LegShape>,
    /// Across a leg; 0 takes the make's.
    pub thickness: f64,
    /// Rails between them near the floor.
    pub rails: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackShape {
    None,
    Ladder,
    Spindles,
    Splat,
    Panel,
    Padded,
    Cross,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Back {
    pub shape: Option<BackShape>,
    /// How far it leans, in radians.
    pub lean: Option<f64>,
    /// Its slats or spindles; 0 as many as it has room for.
    pub count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outline {
    Rect,
    Round,
    Oval,
    Octagon,
    /// Flat above and pointed below, as a shield.
    Pointed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Top {
    pub outline: Option<Outline>,
    /// 0 takes the make's.
    pub thickness: f64,
    /// How far it stands out past what bears it.
    pub overhang: Option<f64>,
    /// The boards it is of; 0 as many as its depth asks for.
    pub boards: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fill {
    #[default]
    Open,
    Door,
    Doors,
    Glass,
    Drawer,
    Panel,
}

/// One cell of a bay, from the top down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub fill: Fill,
    /// Its share of the bay's height.
    pub share: f64,
    /// Boards inside it.
    pub shelves: u32,
}

/// A stack of cells between two uprights, from the left as one faces it.
#[derive(Clone, Debug, PartialEq)]
pub struct Bay {
    pub share: f64,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Goods {
    #[default]
    Mixed,
    Books,
    Jars,
    Bottles,
    Crockery,
    Boxes,
    Produce,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blade {
    /// Two edges, narrowing to a point.
    Straight,
    /// Two edges, widest beyond its middle.
    Leaf,
    /// One edge, bent back.
    Curved,
    /// One edge, widening to the point.
    Broad,
    /// Narrow, to thrust.
    Needle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    None,
    Cross,
    Disc,
    /// Bars round the hand.
    Basket,
}

/// What a haft carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    /// An axe's bit, one or two, or one drawn down.
    Single,
    Double,
    Bearded,
    /// A mace's: ribs, spikes, a ball, or a hammer with a beak.
    Flanged,
    Spiked,
    Ball,
    Hammer,
    /// A spear's: a blade, one with barbs, three prongs, or an axe under a
    /// point.
    Leaf,
    Barbed,
    Trident,
    Halberd,
    /// A staff's: a crook, a stone in claws, a knob.
    Crook,
    Orb,
    Knob,
}

/// How a gun is loaded and fired.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Flintlock,
    /// Barrels side by side that tip down.
    BreakOpen,
    Lever,
    Bolt,
    Pump,
    /// A cylinder of chambers.
    Revolver,
    /// It loads itself from a magazine.
    SelfLoading,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    None,
    Iron,
    Dot,
    Scope,
}

/// What is asked for of a weapon.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weapon {
    pub blade: Option<Blade>,
    /// How far the blade bends back from hilt to point, in radians.
    pub curve: Option<f64>,
    pub guard: Option<Guard>,
    pub head: Option<Head>,
    pub action: Option<Action>,
    pub sight: Option<Sight>,
    /// Metres of hilt; 0 one or two hands by its length.
    pub grip: f64,
    /// Metres of barrel; 0 the action's.
    pub barrel: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stern {
    /// Drawn in as the bow is.
    Pointed,
    /// Cut off flat.
    Transom,
    /// Flat, under decks raised aft.
    Castle,
}

/// What is asked for of a hull.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hull {
    pub stern: Option<Stern>,
    /// How far the bow leans out over the water, as a share of its height.
    pub rake: Option<f64>,
    /// How much of the hull's depth is under water.
    pub draught: Option<f64>,
    /// How far its sails are set, 0 furled.
    pub sails: Option<f64>,
}

/// What is asked for of a finish: its stuff, its colour, or both.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub slot: String,
    pub stuff: Option<Stuff>,
    pub color: Option<DVec3>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub kind: Kind,
    pub make: Make,
    /// Width, height and depth; 0 takes the kind's, moved by the seed.
    pub size: DVec3,
    pub seed: u32,
    /// How far what is not given strays: 0 the same every time.
    pub variation: f64,
    /// 0 new, 1 old.
    pub wear: f64,
    pub detail: f64,
    /// Members shorter than this share of it are left out: for a level seen
    /// from afar.
    pub least: f64,
    /// The style's shape language, the cook's to say: what it is and does,
    /// its size, places, moves and colliders are the same in all.
    pub form: Form,
    /// How far its doors, drawers and lids stand open.
    pub open: f64,
    /// How full it is.
    pub filled: f64,
    pub goods: Goods,
    /// Shelves, candles, boards of a signpost: what the kind counts. 0 its own.
    pub count: u32,
    pub legs: Legs,
    pub back: Back,
    pub top: Top,
    pub arms: Option<bool>,
    /// How thick a seat is padded; none the make's.
    pub padding: Option<f64>,
    pub bays: Vec<Bay>,
    pub weapon: Weapon,
    pub hull: Hull,
    pub finishes: Vec<Wanted>,
}

impl Default for Prop {
    fn default() -> Self {
        Prop {
            kind: Kind::default(),
            make: Make::default(),
            size: DVec3::ZERO,
            seed: 1,
            variation: 0.5,
            wear: 0.3,
            detail: 1.0,
            least: 0.0,
            form: Form::LIFE,
            open: 0.0,
            filled: 0.0,
            goods: Goods::default(),
            count: 0,
            legs: Legs::default(),
            back: Back::default(),
            top: Top::default(),
            arms: None,
            padding: None,
            bays: Vec::new(),
            weapon: Weapon::default(),
            hull: Hull::default(),
            finishes: Vec::new(),
        }
    }
}

/// Triangles of one slot that stand still, or move with `on`.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub slot: Slot,
    /// The index of the move it goes with.
    pub on: Option<usize>,
    pub mesh: Mesh,
}

/// Something of it that opens or turns.
#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub name: String,
    /// It slides `reach` metres, else turns `reach` radians.
    pub slide: bool,
    pub pivot: DVec3,
    pub axis: DVec3,
    pub reach: f64,
    /// It has no parts of its own: they are those of this move, about its
    /// own pivot.
    pub like: Option<usize>,
}

/// What a vehicle stands on: four wheels about its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheels {
    /// From axle to axle.
    pub base: f64,
    /// Between the middles of a pair.
    pub track: f64,
    pub radius: f64,
}

/// How a hull lies in the water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Afloat {
    /// The water's surface over its keel.
    pub waterline: f64,
    /// The density of water in which its colliders float it there.
    pub density: f64,
}

/// A line between two points at ±`half` along x, and the slot of what hangs
/// from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub half: f64,
    pub top: f64,
    /// How far under its ends its middle sags.
    pub dip: f64,
    pub slot: Slot,
}

impl Line {
    /// Its height at `x`.
    pub fn at(&self, x: f64) -> f64 {
        let q = x / self.half;
        self.top - self.dip * (1.0 - q * q)
    }
}

/// What a spot is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Sit,
    Lie,
    /// Something is put down or kept there.
    Put,
    /// A hand takes it there.
    Hold,
    /// Someone stands there to use it.
    Stand,
    /// It gives out: a muzzle, a flue, a tap.
    Emit,
    /// Something is fixed there.
    Mount,
    /// It strikes there: from its place up its own y.
    Strike,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub name: String,
    pub kind: Use,
    pub position: DVec3,
    /// Its +z is the way who uses it faces.
    pub rotation: DQuat,
    /// The room there: width, height, depth.
    pub size: DVec3,
    pub on: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Box(DVec3),
    /// Radius and height, about y.
    Cylinder(f64, f64),
}

impl Shape {
    fn volume(&self) -> f64 {
        match *self {
            Shape::Box(d) => d.x * d.y * d.z,
            Shape::Cylinder(r, h) => PI * r * r * h,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Collider {
    pub shape: Shape,
    pub position: DVec3,
    pub rotation: DQuat,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    pub on: Option<usize>,
    /// How heavy it is for its room: og.Collider.density.
    pub density: f64,
    pub collider: Collider,
}

impl Solid {
    fn weight(&self) -> f64 {
        self.collider.shape.volume() * self.density
    }
}

/// A light it gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Lamp {
    pub position: DVec3,
    /// The way a lamp that throws a cone shines; none shines all round.
    pub aim: Option<DVec3>,
    pub color: DVec3,
    pub candela: f64,
    pub radius: f64,
}

/// A finished prop.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub parts: Vec<Part>,
    /// One for each slot its parts are in.
    pub finishes: Vec<Finish>,
    pub moves: Vec<Move>,
    pub spots: Vec<Spot>,
    pub solids: Vec<Solid>,
    pub lamps: Vec<Lamp>,
    /// Width, height and depth of what it takes up standing closed.
    pub size: DVec3,
    /// Metres before it that its doors and whoever uses it need.
    pub front: f64,
    /// Its foot's usual height over the floor, or its top's under the ceiling.
    pub up: f64,
    pub wheels: Option<Wheels>,
    pub afloat: Option<Afloat>,
    /// What the wind moves hangs from it.
    pub line: Option<Line>,
}

/// One prop at work: what is asked for and what it is made with.
pub(crate) struct Work<'a> {
    pub d: &'a Prop,
    pub m: Maker,
    pub size: DVec3,
    /// What the make thickens or thins every member by.
    pub stout: f64,
    pub finishes: Vec<Finish>,
    pub front: f64,
    pub up: f64,
    pub wheels: Option<Wheels>,
    pub afloat: Option<Afloat>,
    pub line: Option<Line>,
}

impl Work<'_> {
    pub fn make(&self) -> Make {
        self.d.make
    }

    /// The finish of `slot` unless one is asked for.
    pub fn finish(&mut self, slot: Slot, stuff: Stuff) {
        let asked = self.d.finishes.iter().find(|w| w.slot == slot);
        let stuff = asked.and_then(|w| w.stuff).unwrap_or(stuff);
        let drawn = stuff.colour(&mut self.m);
        let color = asked.and_then(|w| w.color).unwrap_or(drawn);
        self.finishes.retain(|f| f.slot != slot);
        self.finishes.push(Finish { slot, stuff, color });
    }

    /// As [`Work::finish`], in a colour of the kind's own.
    pub fn coloured(&mut self, slot: Slot, stuff: Stuff, color: DVec3) {
        self.finish(slot, stuff);
        let asked = self.d.finishes.iter().find(|w| w.slot == slot);
        if asked.is_none_or(|w| w.color.is_none() && w.stuff.is_none()) {
            let last = self.finishes.last_mut().expect("just added");
            last.color = color;
        }
    }

    /// The finishes a make is in: its wood, fittings and covers.
    pub fn joinery(&mut self) {
        let make = self.make();
        let wood = stuff::wood(make, &mut self.m);
        self.finish(stuff::MAIN, wood);
        let metal = stuff::fittings(make, &mut self.m);
        self.finish(stuff::METAL, metal);
        let covers = stuff::covers(make, &mut self.m);
        self.finish(stuff::SOFT, covers);
        self.coloured(stuff::GOODS, Stuff::Ceramic, DVec3::ONE);
        self.finish(stuff::GLASS, Stuff::Glass);
    }

    /// A measure of its own, moved by the seed.
    pub fn about(&mut self, v: f64, by: f64) -> f64 {
        let k = by * self.d.variation * 2.0;
        v * (1.0 + self.m.stray(k))
    }

    /// Between two numbers by the seed, their middle without variation.
    pub fn range_of(&mut self, lo: f64, hi: f64) -> f64 {
        let mid = (lo + hi) / 2.0;
        mid + self.m.stray((hi - lo) / 2.0) * (self.d.variation * 2.0).min(1.0)
    }

    /// Stands what was made freely about its place, as wide, high and deep as
    /// was asked for each way that was, and says how big it came out. What it
    /// collides as is what it measures.
    pub fn fit(&mut self) {
        let (lo, hi) = extents(&self.m.solids);
        let is = hi - lo;
        let by = DVec3::from_array(std::array::from_fn(|i| {
            if self.d.size[i] > 0.0 {
                self.d.size[i] / is[i]
            } else {
                1.0
            }
        }));
        self.size = is * by;
        self.m.rescale(
            by,
            DVec3::new(-(lo.x + hi.x) / 2.0, -lo.y, -(lo.z + hi.z) / 2.0),
        );
        if let Some(a) = &mut self.afloat {
            a.waterline = (a.waterline - lo.y) * by.y;
            let (under, middle) = displaced(&self.m.solids, a.waterline);
            // Ballasted along its keel for its weight to lie over the middle
            // of what it displaces: else it trims by the bow or the stern.
            let (mut moment, mut lever) = (0.0, 0.0);
            for s in &self.m.solids {
                let (weight, off) = (s.weight(), s.collider.position.z - middle);
                moment += weight * off;
                if s.density == 1.0 {
                    lever += weight * off * off;
                }
            }
            let k = moment / lever.max(1e-9);
            for s in self.m.solids.iter_mut().filter(|s| s.density == 1.0) {
                s.density = (1.0 - k * (s.collider.position.z - middle)).clamp(0.3, 1.7);
            }
            let weight: f64 = self.m.solids.iter().map(Solid::weight).sum();
            a.density = weight / under.max(1e-9);
        }
    }

    /// One of several by the seed, the first without variation.
    pub fn choose<T: Copy>(&mut self, of: &[T]) -> T {
        let drawn = self.m.pick(of);
        if self.d.variation > 0.0 { drawn } else { of[0] }
    }
}

/// The box about all of them.
fn extents(solids: &[Solid]) -> (DVec3, DVec3) {
    let (mut lo, mut hi) = (DVec3::MAX, DVec3::MIN);
    for s in solids {
        let c = &s.collider;
        let half = match c.shape {
            Shape::Box(size) => size / 2.0,
            Shape::Cylinder(r, h) => DVec3::new(r, h / 2.0, r),
        };
        let turn = glam::DMat3::from_quat(c.rotation);
        let reach =
            turn.x_axis.abs() * half.x + turn.y_axis.abs() * half.y + turn.z_axis.abs() * half.z;
        (lo, hi) = (lo.min(c.position - reach), hi.max(c.position + reach));
    }
    (lo, hi)
}

/// What they displace in water up to `level` and its middle along z, as og.Buoyancy counts it with
/// `samples` 8: their volume shared evenly among the cells of their box whose
/// middles are in one. A hull's thin walls fill few cells or many, so by its
/// true volume it would float beside its waterline.
fn displaced(solids: &[Solid], level: f64) -> (f64, f64) {
    const SAMPLES: u32 = 8;
    let (lo, hi) = extents(solids);
    let cell = (hi - lo) / f64::from(SAMPLES);
    let (mut filled, mut under, mut along) = (0.0, 0.0, 0.0);
    for i in 0..SAMPLES.pow(3) {
        let at = [i % SAMPLES, i / SAMPLES % SAMPLES, i / SAMPLES.pow(2)];
        let p = lo + cell * (DVec3::from_array(at.map(f64::from)) + 0.5);
        let inside = |s: &Solid| {
            let c = &s.collider;
            let q = (c.rotation.inverse() * (p - c.position)).abs();
            match c.shape {
                Shape::Box(size) => q.cmple(size / 2.0).all(),
                Shape::Cylinder(r, h) => q.y <= h / 2.0 && q.x * q.x + q.z * q.z <= r * r,
            }
        };
        if solids.iter().any(inside) {
            filled += 1.0;
            let wet = ((level - p.y) / cell.y + 0.5).clamp(0.0, 1.0);
            under += wet;
            along += wet * p.z;
        }
    }
    let volume: f64 = solids.iter().map(|s| s.collider.shape.volume()).sum();
    (
        volume * under / f64::max(filled, 1.0),
        along / f64::max(under, 1e-9),
    )
}

fn check(d: &Prop) -> Result<(), String> {
    if !d.size.is_finite() || d.size.min_element() < 0.0 || d.size.max_element() > 200.0 {
        return Err("size is 0 to 200 m each way".into());
    }
    for (name, v, lo, hi) in [
        ("variation", d.variation, 0.0, 1.0),
        ("wear", d.wear, 0.0, 1.0),
        ("detail", d.detail, 0.1, 4.0),
        ("open", d.open, 0.0, 1.0),
        ("filled", d.filled, 0.0, 1.0),
        ("weapon.curve", d.weapon.curve.unwrap_or(0.0), -1.6, 1.6),
        ("weapon.grip", d.weapon.grip, 0.0, 3.0),
        ("weapon.barrel", d.weapon.barrel, 0.0, 10.0),
        ("hull.rake", d.hull.rake.unwrap_or(0.0), -0.5, 2.0),
        ("hull.draught", d.hull.draught.unwrap_or(0.5), 0.1, 0.9),
        ("hull.sails", d.hull.sails.unwrap_or(0.0), 0.0, 1.0),
    ] {
        if !(lo..=hi).contains(&v) {
            return Err(format!("{name} is {lo} to {hi}, not {v}"));
        }
    }
    if d.count > 64 || d.back.count > 64 || d.top.boards > 64 {
        return Err("a count is at most 64".into());
    }
    if d.bays.len() > 32 || d.bays.iter().any(|b| b.cells.len() > 32) {
        return Err("a prop has at most 32 bays of 32 cells".into());
    }
    if let Some(head) = d.weapon.head {
        use Head::*;
        let of: &[Head] = match d.kind {
            Kind::Axe => &[Single, Double, Bearded],
            Kind::Mace => &[Flanged, Spiked, Ball, Hammer],
            Kind::Spear => &[Leaf, Barbed, Trident, Halberd],
            Kind::Staff => &[Crook, Orb, Knob],
            _ => &[],
        };
        if !of.contains(&head) {
            return Err(format!(
                "weapon.head of this kind is one of {of:?}, not {head:?}"
            ));
        }
    }
    if d.kind == Kind::Pistol
        && matches!(
            d.weapon.action,
            Some(Action::Lever | Action::Bolt | Action::Pump)
        )
        || d.kind == Kind::Rifle && d.weapon.action == Some(Action::Revolver)
    {
        return Err("a pistol's weapon.action is flintlock, breakOpen, revolver or selfLoading, a rifle's any but revolver".into());
    }
    for (i, b) in d.bays.iter().enumerate() {
        let shares = std::iter::once(b.share).chain(b.cells.iter().map(|c| c.share));
        if b.cells.is_empty() || shares.into_iter().any(|s| !(s > 0.0 && s.is_finite())) {
            return Err(format!("bay {i} needs a cell, and shares above 0"));
        }
    }
    Ok(())
}

/// Makes a prop. Refused for a number out of its range, a finish of a slot
/// the prop has not, or parts its kind does not take.
pub fn prop(d: &Prop) -> Result<Made, String> {
    check(d)?;
    let stout = match d.make {
        Make::Rustic => 1.35,
        Make::Country => 1.0,
        Make::Classic => 0.92,
        Make::Industrial => 0.95,
        Make::Modern => 0.78,
    };
    let seed = og_core::hash::mix64(u64::from(d.seed) << 8 | d.kind as u64);
    let mut m = Maker::new(seed, d.detail, d.wear);
    (m.ease, m.rough) = match d.make {
        Make::Rustic => (0.007, 0.006 + 0.014 * d.wear),
        Make::Country => (0.0035, 0.004 * d.wear),
        Make::Classic => (0.003, 0.002 * d.wear),
        Make::Industrial => (0.003, 0.003 * d.wear),
        Make::Modern => (0.0025, 0.0),
    };
    let mut w = Work {
        d,
        m,
        size: DVec3::ZERO,
        stout,
        finishes: Vec::new(),
        front: 0.0,
        up: 0.0,
        wheels: None,
        afloat: None,
        line: None,
    };
    let usual = d.kind.size();
    for i in 0..3 {
        let drawn = w.about(usual[i], 0.11);
        w.size[i] = if d.size[i] > 0.0 { d.size[i] } else { drawn };
    }
    w.m.least = d.least * w.size.max_element();
    w.m.form = d.form;
    w.m.plain = 0.15 * d.form.simplicity * w.size.max_element();
    // What is round is round until told otherwise.
    if usual.x == usual.z {
        match (d.size.x > 0.0, d.size.z > 0.0) {
            (_, false) => w.size.z = w.size.x,
            (false, true) => w.size.x = w.size.z,
            _ => {}
        }
    }
    w.joinery();
    use Kind::*;
    match d.kind {
        Table | Desk => tables::table(&mut w),
        Chair | Armchair | Stool | Bench | Sofa => seating::seat(&mut w),
        Bed => seating::bed(&mut w),
        Cabinet | Wardrobe | Drawers | Shelf | Counter => case::case(&mut w),
        Chest => case::chest(&mut w),
        Crate | Barrel | Bucket | Basket | Sack | Jar | Bottle => vessels::container(&mut w),
        Plate | Bowl | Mug | Jug | Pot | Pan => vessels::tableware(&mut w),
        Candlestick | Lamp | FloorLamp | Pendant | Chandelier | Lantern | Sconce => {
            lights::light(&mut w)
        }
        StreetLamp => lights::street(&mut w),
        Book | Stove | Hearth | Rug | Mirror => household::household(&mut w),
        Sign | Signpost | NoticeBoard | Stall | Fence | Gate | Bollard | Well | Cart | Bin
        | Mailbox | Planter | Hydrant | Trough | Ladder => street::street(&mut w),
        Sedan | Hatchback | Van | Truck => vehicles::vehicle(&mut w),
        Sword | Dagger | Axe | Mace | Spear | Staff | Bow | Crossbow | Arrow | Shield => {
            arms::arm(&mut w)
        }
        Pistol | Rifle | Cannon => guns::gun(&mut w),
        Rowboat | Motorboat | Sailboat | Ship | Freighter => hulls::hull(&mut w),
        Fascia | Awning | WindowBox | Shutters | Gutter | Downpipe | Letterbox | WallLamp
        | Clothesline => facade::facade(&mut w),
    }
    let mut made = finish(w)?;
    if d.form.exaggeration > 0.0 {
        let life = prop(&Prop {
            form: Form::LIFE,
            ..d.clone()
        })?;
        hold(&mut made.parts, &life.parts);
    }
    Ok(made)
}

/// Keeps what a style thickened within what the same prop takes up in life:
/// it goes through the same door and against the same wall.
fn hold(parts: &mut [Part], life: &[Part]) {
    let mut room: BTreeMap<Option<usize>, (Vec3, Vec3)> = BTreeMap::new();
    for p in life {
        let (lo, hi) = room.entry(p.on).or_insert((Vec3::MAX, Vec3::MIN));
        for v in &p.mesh.positions {
            (*lo, *hi) = (lo.min(Vec3::from(*v)), hi.max(Vec3::from(*v)));
        }
    }
    for p in parts {
        let Some(&(lo, hi)) = room.get(&p.on) else {
            continue;
        };
        for v in &mut p.mesh.positions {
            *v = Vec3::from(*v).clamp(lo, hi).to_array();
        }
    }
}

/// What a workbench holds, as a finished prop: opened as far as asked, its
/// slots checked against the finishes given.
pub(crate) fn finish(mut w: Work<'_>) -> Result<Made, String> {
    let mut parts = w.m.parts();
    // What stands on the floor is dirtied from it up.
    if w.d.wear > 0.0 && w.up == 0.0 && w.size.y > 0.4 && !w.d.kind.off_ground() {
        let hard = |p: &&mut Part| matches!(p.slot, stuff::MAIN | stuff::TRIM | stuff::METAL);
        for p in parts.iter_mut().filter(hard) {
            soil(&mut p.mesh, 0.7 * w.d.wear);
        }
    }
    let (moves, mut spots, mut solids) = (w.m.moves, w.m.spots, w.m.solids);
    if w.d.open > 0.0 {
        for (i, v) in moves.iter().enumerate() {
            let by = moved(v, w.d.open * v.reach);
            for p in parts.iter_mut().filter(|p| p.on == Some(i)) {
                let placed = super::place(&p.mesh, by)?;
                p.mesh.positions = placed
                    .positions
                    .iter()
                    .map(|q| q.as_vec3().to_array())
                    .collect();
                p.mesh.normals = placed
                    .normals
                    .iter()
                    .map(|q| q.as_vec3().to_array())
                    .collect();
            }
            let turn = DQuat::from_mat4(&by);
            for s in spots.iter_mut().filter(|s| s.on == Some(i)) {
                (s.position, s.rotation) = (by.transform_point3(s.position), turn * s.rotation);
            }
            for s in solids.iter_mut().filter(|s| s.on == Some(i)) {
                let c = &mut s.collider;
                (c.position, c.rotation) = (by.transform_point3(c.position), turn * c.rotation);
            }
        }
    }
    let mut finishes = w.finishes;
    finishes.retain(|f| parts.iter().any(|p| p.slot == f.slot));
    // A coarse level has slots whose every member is too fine for it.
    parts.retain(|p| !p.mesh.indices.is_empty());
    for want in &w.d.finishes {
        if !finishes.iter().any(|f| f.slot == want.slot) {
            let has: Vec<&str> = finishes.iter().map(|f| f.slot).collect();
            return Err(format!(
                "it has no slot '{}' to finish; it has {}",
                want.slot,
                has.join(", ")
            ));
        }
    }
    if let Some(p) = parts
        .iter()
        .find(|p| !finishes.iter().any(|f| f.slot == p.slot))
    {
        return Err(format!("its slot '{}' has no finish", p.slot));
    }
    Ok(Made {
        parts,
        finishes,
        moves,
        spots,
        solids,
        lamps: w.m.lamps,
        size: w.size,
        front: w.front,
        up: w.up,
        wheels: w.wheels,
        afloat: w.afloat,
        line: w.line,
    })
}

/// How high dirt climbs from the floor, in metres.
const SOILED: f32 = 0.22;

/// Darkens a mesh from the floor up by `much`. A long board has corners only
/// at its ends, so its faces are cut where the dirt ends.
fn soil(mesh: &mut Mesh, much: f64) {
    let mut cuts: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for t in std::mem::take(&mut mesh.indices).as_chunks::<3>().0 {
        let above = t.map(|i| mesh.positions[i as usize][1] > SOILED);
        let Some(lone) =
            (0..3).find(|&i| above[i] != above[(i + 1) % 3] && above[i] != above[(i + 2) % 3])
        else {
            mesh.indices.extend(t);
            continue;
        };
        // The corner alone on its side, and the two over the line from it.
        let [a, b, c] = [0, 1, 2].map(|k| t[(lone + k) % 3]);
        let mut cut = |b: u32| {
            *cuts.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let (a, b) = (a.min(b) as usize, a.max(b) as usize);
                let (p, q) = (mesh.positions[a][1], mesh.positions[b][1]);
                let k = (SOILED - p) / (q - p);
                fn mix<const N: usize>(v: &mut Vec<[f32; N]>, a: usize, b: usize, k: f32) {
                    let (a, b) = (v[a], v[b]);
                    v.push(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k));
                }
                mix(&mut mesh.positions, a, b, k);
                mix(&mut mesh.normals, a, b, k);
                mix(&mut mesh.uvs, a, b, k);
                mix(&mut mesh.colors, a, b, k);
                mesh.positions.len() as u32 - 1
            })
        };
        let (ab, ac) = (cut(b), cut(c));
        mesh.indices.extend([a, ab, ac, ab, b, c, ab, c, ac]);
    }
    let dirt = DVec3::new(0.42, 0.36, 0.29);
    for (p, c) in mesh.positions.iter().zip(&mut mesh.colors) {
        let low = 1.0 - f64::from(p[1] / SOILED).clamp(0.0, 1.0);
        let k = DVec3::ONE.lerp(dirt, much * low).as_vec3();
        for (c, k) in c.iter_mut().zip(k.to_array()) {
            *c *= k;
        }
    }
}

/// Where a move takes its parts when it has gone `by`.
pub fn moved(v: &Move, by: f64) -> DMat4 {
    if v.slide {
        return DMat4::from_translation(v.axis * by);
    }
    maker::at(v.pivot.x, v.pivot.y, v.pivot.z)
        .turn(v.axis, by)
        .go(-v.pivot.x, -v.pivot.y, -v.pivot.z)
        .0
}

/// The four corners of a rectangle, `half` from its middle: front right
/// (+x +z) first, round to back right.
pub(crate) fn corners(half: DVec2) -> [DVec2; 4] {
    [
        half,
        DVec2::new(-half.x, half.y),
        -half,
        DVec2::new(half.x, -half.y),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game asks for a prop's places and colliders apart from the model
    /// the cook wrote of it, and draws a coarser one from afar: what is not
    /// its mesh must not depend on how finely it is drawn, nor on the style,
    /// which only the cook knows.
    #[test]
    fn a_coarser_or_styled_prop_is_the_same_prop() {
        let makes = [
            Make::Rustic,
            Make::Country,
            Make::Classic,
            Make::Industrial,
            Make::Modern,
        ];
        for &kind in Kind::ALL {
            for (seed, make) in (3..).zip(makes) {
                let at = |detail, least, form| {
                    let d = Prop {
                        kind,
                        make,
                        seed,
                        detail,
                        least,
                        form,
                        wear: 0.8,
                        filled: 0.7,
                        ..Default::default()
                    };
                    let mut m = prop(&d).unwrap();
                    let n: usize = m.parts.iter().map(|p| p.mesh.triangle_count()).sum();
                    m.parts.clear();
                    (m, n)
                };
                let (full, most) = at(1.0, 0.0, Form::LIFE);
                let (far, few) = at(0.15, 0.05, Form::LIFE);
                assert_eq!(full, far, "{kind:?} {make:?}");
                assert!(few < most, "{kind:?} {make:?}: {few} of {most} triangles");
                let bold = Form {
                    roundness: 1.0,
                    simplicity: 1.0,
                    exaggeration: 1.0,
                };
                assert_eq!(full, at(1.0, 0.0, bold).0, "{kind:?} {make:?} in a style");
            }
        }
    }
}
