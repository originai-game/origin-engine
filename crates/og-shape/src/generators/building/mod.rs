//! A whole building from a footprint: the mechanism, never a style. The
//! game states every number and names every piece; this lays them out.
//!
//! - **Foundation.** The ground under the footprint is sampled; the ground
//!   floor stands at its lowest, highest or mean height (or a fixed one)
//!   plus a plinth, on a foundation reaching `depth` below its lowest
//!   point, so a building on a slope shows its foundation downhill.
//! - **Massing.** Storeys stack, each its own height, slab and setback
//!   (an inset of the storey below's footprint, leaving a terrace).
//! - **Facades.** Every wall of every storey is split along its length
//!   into parts, as CGA's split (Müller, Wonka, Haegler, Ulmer and Van
//!   Gool, *Procedural Modeling of Buildings*, 2006): absolute, stretched
//!   to fill, or repeated as often as fits. A part may hold an opening,
//!   cut through the wall's thickness with its reveals, and placed as a
//!   piece (the game's window or door model). Which facade a wall takes
//!   is the last of the game's uses naming its storey and side. A ground
//!   floor door the next wall runs close behind, at an acute corner,
//!   changes places with the parts beside it until one can walk in; a
//!   building with no such place is an error.
//! - **Stonework** (`stonework.rs`). The outer walls may be laid stone by
//!   stone instead ([`super::masonry`]), openings arched, and broken down to
//!   a line: the floors, rooms and roof that lay on what fell go with it.
//! - **Roof.** Any of the roofs (`grammar::roof`) over the top storey's footprint
//!   (the straight skeleton's, so any simple footprint), or flat with a
//!   parapet. Chimneys stand along a pitched one's ridges (`chimney.rs`).
//! - **Interior.** The facades are solved first; each storey's floor is
//!   then planned into the game's rooms (`rooms.rs`), each cut a partition
//!   wall with doors so every room is reached, every cut meeting the outer
//!   walls on a pier (never through an opening, never across the hall
//!   behind a door, never through the stair well below). Stairs climb in a
//!   room the game names to a hole in the floor above, with a landing
//!   before the first step and past the last, clear of the doors'
//!   passages and of the flight below and its landing, so storeys stack;
//!   the hole's slab edge is closed and railed where it is open. A
//!   ground-floor door above the ground gets steps down to the ground
//!   where they end, inside the plot (along the facade from a landing
//!   when straight out would leave it, landing and run as wide clear as
//!   the steps straight out), with a stone cheek wall where they stand
//!   over a fall.
//! - **Eaves.** A pitched roof's soffit never cuts the top storey's
//!   openings: its walls rise (a knee wall) until it clears them.
//! - **Roles.** Each room takes a role from its storey's plan
//!   (`rooms::roles`): the hall the entrance opens into, the stair room,
//!   then living room, kitchen, bedrooms and stores by size and adjacency.
//! - **Furnishing.** The game's rules stand groups of its pieces in the
//!   rooms of the roles they name (`furnish.rs`): a main piece against a
//!   wall, in a corner or in the open with its satellites round it, clear
//!   of door swings, the ways between doors, the stairs and each other,
//!   under a window only below its sill.
//!
//! It makes meshes by label (`wall`, `interior`, `reveal`, `floor`,
//! `ceiling`, `terrace`, `foundation`, `roof`, `gable`, `eave`, `fascia`,
//! `coping`, `stairs`, `rail`, `steps`, an opening's `frame`, `glass`, `leaf`,
//! `sill`, `lintel` and `canopy` (`trim.rs`), `quoin`, and each course's
//! own label), one collision mesh of every solid surface, one walkable mesh
//! of every floor, tread and threshold (a navmesh bake's input), the
//! pieces placed, the rooms and the doors, each with the leaf its
//! dressing fills it with (a leaf is its own mesh). f64 throughout, basic
//! arithmetic and `og_core::math::double`, so every host makes the same
//! bytes.

mod acc;
mod chimney;
mod furnish;
mod leaf;
mod ledge;
pub mod modular;
mod reach;
mod rooms;
#[cfg(test)]
mod stair_tests;
mod stairs;
mod stonework;
mod trim;
mod winding;

use glam::{DVec2, DVec3};
use og_core::form::Form;
use og_core::hash;
use og_core::math::double;
use og_core::rng::Rng;

use self::acc::{Acc, FLOOR, SOLID, at, dir};
pub use self::chimney::Chimneys;
pub use self::furnish::{
    Facing, Furnish, FurnishAt, Furniture, PATH, Satellite, Side, Unfit, Unplaced,
};
pub use self::leaf::LeafMake;
use self::ledge::Ledge;
pub use self::rooms::{Role, STORE};
use self::stairs::{Flight, thick};
pub use self::stairs::{RAIL, Stairs};
pub use self::stonework::{Ruin, Stonework};
pub use self::trim::{Course, Dressing, Fill, Quoins, Trim, timber};
pub use self::winding::{Spiral, Turn};
use super::Mesh;
use super::grammar::face::{self, EPS, Face, Uv};
use super::grammar::roof::{self, Pitch};
use super::grammar::split;
pub use super::grammar::{RoofKind, Size};

/// The ground: heights over a lattice, sample `[i, j]` at
/// `((start.x + i) · spacing.x, (start.y + j) · spacing.y)` metres in x and
/// z, rows along z, each along x.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    pub spacing: DVec2,
    pub start: DVec2,
    pub columns: usize,
    pub rows: usize,
    pub heights: Vec<f32>,
}

impl Ground {
    /// The height at x, z on the triangle its cell is split into, as the
    /// terrain draws and collides with it
    /// (`og_core::math::heightfield_triangle`), held at the lattice's edge.
    pub fn sample(&self, x: f64, z: f64) -> f64 {
        let fx = (x / self.spacing.x - self.start.x).clamp(0.0, (self.columns - 1) as f64);
        let fz = (z / self.spacing.y - self.start.y).clamp(0.0, (self.rows - 1) as f64);
        let (i, j) = (
            (fx.floor() as usize).min(self.columns - 2),
            (fz.floor() as usize).min(self.rows - 2),
        );
        let (tx, tz) = ((fx - i as f64) as f32, (fz - j as f64) as f32);
        let h = |i: usize, j: usize| self.heights[j * self.columns + i];
        let corners = [h(i, j), h(i + 1, j), h(i, j + 1), h(i + 1, j + 1)];
        f64::from(og_core::math::heightfield_triangle(corners, tx, tz).0)
    }
}

/// Which height of the ground under it the ground floor stands at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Lowest,
    Highest,
    Mean,
    /// `Foundation::height`.
    Fixed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Foundation {
    pub level: Level,
    /// The level's height for `Fixed` (the height without a ground).
    pub height: f64,
    /// Metres the ground floor stands above its level.
    pub plinth: f64,
    /// Metres the foundation reaches below the lowest ground under it.
    pub depth: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Storey {
    /// Floor to floor.
    pub height: f64,
    /// Metres its footprint is set in from the storey below's.
    pub inset: f64,
    /// Its floor slab's thickness (the ceiling below it is this far down).
    pub slab: f64,
    /// Each of its rooms' share of its floor; empty: [`Interior::rooms`].
    pub rooms: Vec<f64>,
}

/// An opening a facade part holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    pub width: f64,
    pub height: f64,
    /// Its bottom above the storey's floor (0: a door).
    pub sill: f64,
    /// Its head's rise from where it springs, an arc (0: flat): only in
    /// [`Stonework`].
    pub rise: f64,
    /// The piece placed in it (the game's model), at the bottom middle of
    /// the opening, facing out.
    pub kind: u32,
    /// Metres the piece sits in from the wall's outer face.
    pub depth: f64,
    /// Its frame, fill, sill, lintel and canopy, built as parts.
    pub dressing: Option<Dressing>,
}

/// One part of a facade's split along a wall.
#[derive(Clone, Debug, PartialEq)]
pub struct FacadePart {
    pub size: Size,
    pub length: f64,
    /// The opening at its middle, by index.
    pub opening: Option<usize>,
}

/// Which walls of a storey.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sides {
    All,
    /// The footprint's first edge, and any other on a street.
    Front,
    /// The edges facing away from the front.
    Back,
    /// The others.
    Sides,
}

/// Where a facade goes: storeys `from` to `to` (from 0), on `sides`.
#[derive(Clone, Debug, PartialEq)]
pub struct FacadeUse {
    pub facade: usize,
    pub from: u32,
    pub to: u32,
    pub sides: Sides,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Roof {
    pub kind: RoofKind,
    pub angle: f64,
    pub upper: f64,
    pub rise: f64,
    pub overhang: f64,
    /// Its build-up: soffits this far under the slopes, fascia and barge
    /// boards this deep.
    pub thickness: f64,
    /// A flat roof's parapet: its walls go on up this far.
    pub parapet: f64,
    /// The parapet's coping: metres it stands out past both faces (0:
    /// the wall's own cap).
    pub coping: f64,
    /// A pitched roof's chimneys.
    pub chimneys: Option<Chimneys>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Interior {
    /// Each room's share of a storey's floor.
    pub rooms: Vec<f64>,
    /// A partition wall's thickness.
    pub partition: f64,
    /// The opening of every door between rooms, by index.
    pub door: usize,
    /// The chance two neighbouring rooms already joined another way get a
    /// door too.
    pub loops: f64,
    pub stairs: Option<Stairs>,
    /// The rules that stand the game's pieces in the rooms, in order.
    pub furnish: Vec<Furnish>,
}

/// Steps down from a ground-floor door to the ground (a riser of 0: none).
#[derive(Clone, Debug, PartialEq)]
pub struct Steps {
    pub riser: f64,
    pub tread: f64,
    /// Metres they reach past the door on each side.
    pub margin: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Building {
    /// Corners in x and z, either way round; its first edge is the front.
    pub footprint: Vec<DVec2>,
    /// The plot it stands on, its corners in x and z, either way round:
    /// its outdoor steps stay inside it (empty: no bound).
    pub plot: Vec<DVec2>,
    /// What lies before its walls that face each of these ways (in x and z),
    /// where that is known: a street, the house next door. Empty: a wall's
    /// place about the first edge says.
    pub faces: Vec<(DVec2, Sides)>,
    /// Lines (in x and z) another's ground begins at: the way over each, and
    /// how far along it from the origin. No roof reaches over one, and a wall
    /// that stands on one has no eave.
    pub joined: Vec<(DVec2, f64)>,
    pub seed: u64,
    pub ground: Option<Ground>,
    pub foundation: Foundation,
    pub storeys: Vec<Storey>,
    /// The outer walls' thickness.
    pub wall: f64,
    /// Lays the outer walls of stones; none, flat panels.
    pub stonework: Option<Stonework>,
    pub openings: Vec<Opening>,
    pub facades: Vec<Vec<FacadePart>>,
    pub uses: Vec<FacadeUse>,
    pub roof: Roof,
    pub interior: Option<Interior>,
    pub steps: Steps,
    /// A piece at every corner of every storey (pilasters, drainpipes).
    pub corner: Option<u32>,
    /// Bands round the walls (a plinth, string courses, a cornice).
    pub courses: Vec<Course>,
    /// Blocks up every storey's convex corners.
    pub quoins: Option<Quoins>,
    /// The style's shape language. It changes what is drawn (a heavier roof,
    /// broad frames and trim, soft edges, fewer bars) and nothing else: the
    /// storeys, openings, rooms, collision and floors are life's.
    pub form: Form,
}

impl Building {
    /// What [`Building::faces`] says lies before a wall whose outside is
    /// `out` (in x and z).
    pub fn facing(&self, out: DVec2) -> Option<Sides> {
        let face = self.faces.iter().find(|(way, _)| way.dot(out) > 0.9999);
        face.map(|(_, side)| *side)
    }
}

/// A piece placed: a kind at a position, turned `yaw` radians about +y
/// (its +z out of its wall), `width` × `height` the opening it fills.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub kind: u32,
    pub position: DVec3,
    pub yaw: f64,
    pub width: f64,
    pub height: f64,
    pub storey: u32,
}

/// A room: its storey, its index in the interior's list, its role, its
/// floor's height and its polygon in x and z (counter-clockwise from
/// above).
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub storey: u32,
    pub room: u32,
    pub role: Role,
    pub floor: f64,
    pub polygon: Vec<DVec2>,
}

impl Room {
    /// Whether it lies round `p`.
    pub fn holds(&self, p: DVec2) -> bool {
        rooms::inside(&self.polygon, p)
    }
}

/// No room: the outside, through an outer door.
pub const OUTSIDE: u32 = u32::MAX;

/// A door: the rooms it joins (an outer door's second is [`OUTSIDE`]; an
/// inner door's second is the room its leaf swings toward), its
/// threshold's middle, its width and the leaf its dressing fills it with.
/// A door with a leaf is the one thing the game opens and a navmesh links
/// across.
#[derive(Clone, Debug, PartialEq)]
pub struct Door {
    pub storey: u32,
    pub rooms: [u32; 2],
    pub position: DVec3,
    pub width: f64,
    pub leaf: Option<Leaf>,
}

/// A door leaf: its own meshes, its boards (label `leaf`) and its ironwork
/// (`iron`, empty without any), in its own frame, the hinge's
/// foot at the origin, +x across the doorway, +y up and +z out of its wall
/// (out of the building, or toward its door's second room), placed at
/// `position` turned `yaw` about +y. It is no part of the building's
/// meshes or its collision: the game swings it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leaf {
    pub position: DVec3,
    pub yaw: f64,
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
    pub mesh: Mesh,
    pub iron: Mesh,
}

impl Leaf {
    /// A leaf `size` wide, high and thick made as `make` and drawn in `form`,
    /// its hinge's foot at `position`.
    pub fn new(make: &LeafMake, size: DVec3, form: Form, position: DVec3, yaw: f64) -> Leaf {
        let (mesh, iron) = leaf::leaf(make, size, form);
        Leaf {
            position,
            yaw,
            width: size.x,
            height: size.y,
            thickness: size.z,
            mesh,
            iron,
        }
    }

    fn of(s: trim::LeafShape, yaw: f64) -> Leaf {
        Leaf {
            position: s.hinge,
            yaw,
            width: s.width,
            height: s.height,
            thickness: s.thickness,
            mesh: s.mesh,
            iron: s.iron,
        }
    }
}

/// What an outer opening is, by its shape and storey.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutwardUse {
    /// Its sill is the floor.
    Door,
    Window,
    /// The ground floor's window [`SHOP`] wide or more.
    Shop,
}

/// Metres wide the ground floor's window is that shows a shop's goods.
pub const SHOP: f64 = 1.8;

/// An opening in an outer wall that stands: its bottom middle on the wall's
/// outer face, `yaw` turning +z out of the wall.
#[derive(Clone, Debug, PartialEq)]
pub struct Outward {
    /// Its index in [`Building::openings`].
    pub opening: u32,
    pub r#use: OutwardUse,
    pub storey: u32,
    /// The room behind it, or [`OUTSIDE`] without rooms.
    pub room: u32,
    /// Its wall in [`Built::walls`].
    pub wall: u32,
    pub position: DVec3,
    pub yaw: f64,
    pub width: f64,
    pub height: f64,
}

/// A pitched roof's edge over a wall, where it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eave {
    /// Its underside's height.
    pub height: f64,
    /// Metres it stands out from the wall's outer face.
    pub out: f64,
    /// How deep the board along it is.
    pub depth: f64,
}

/// A stretch of outer wall: an edge of a storey's outline, left to right seen
/// from outside.
#[derive(Clone, Debug, PartialEq)]
pub struct OuterWall {
    pub storey: u32,
    /// Its ends on the outer face, at its bottom.
    pub from: DVec3,
    pub to: DVec3,
    /// Radians about +y turning +z out of it.
    pub yaw: f64,
    /// Its top's height.
    pub top: f64,
    /// None under a gable, a parapet or another storey.
    pub eave: Option<Eave>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Built {
    /// One mesh per label, by label.
    pub parts: Vec<(String, Mesh)>,
    pub collision: Mesh,
    pub walkable: Mesh,
    pub pieces: Vec<Piece>,
    /// The furnishing groups no room was left for.
    pub unplaced: Vec<Unplaced>,
    pub rooms: Vec<Room>,
    pub doors: Vec<Door>,
    /// Every opening of the outer walls, doors too.
    pub outward: Vec<Outward>,
    /// The outer walls, storey by storey; a ruin's are left out.
    pub walls: Vec<OuterWall>,
    /// The ground floor's height.
    pub floor: f64,
    /// The top of the walls (where the roof starts).
    pub top: f64,
}

fn positive(v: f64, what: &str) -> Result<f64, String> {
    if v > 0.0 && v.is_finite() {
        Ok(v)
    } else {
        Err(format!("{what} is above 0, not {v}"))
    }
}

fn at_least_0(v: f64, what: &str) -> Result<f64, String> {
    if v >= 0.0 && v.is_finite() {
        Ok(v)
    } else {
        Err(format!("{what} is 0 or more, not {v}"))
    }
}

/// The footprint in plan coordinates (x, -z), counter-clockwise from
/// above, its front edge still first.
fn plan(footprint: &[DVec2]) -> Result<Vec<DVec2>, String> {
    if footprint.iter().any(|p| !p.is_finite()) {
        return Err("the footprint is not finite".into());
    }
    let mut q: Vec<DVec2> = footprint.iter().map(|p| DVec2::new(p.x, -p.y)).collect();
    if q.len() >= 3 && face::area2(&q) < 0.0 {
        let mut turned = vec![q[1], q[0]];
        turned.extend(q[2..].iter().rev());
        q = turned;
    }
    let q = face::simplify(&q);
    if q.len() < 3 || face::area2(&q) <= EPS {
        return Err("the footprint has no area".into());
    }
    let n = q.len();
    for i in 0..n {
        for j in i + 1..n {
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            if crosses(q[i], q[(i + 1) % n], q[j], q[(j + 1) % n]) {
                return Err(format!("the footprint's edges {i} and {j} cross"));
            }
        }
    }
    Ok(q)
}

fn crosses(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let s = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
    let (d1, d2, d3, d4) = (s(c, d, a), s(c, d, b), s(a, b, c), s(a, b, d));
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
}

/// The ground's lowest, highest and mean height under a plan polygon:
/// sampled at its corners, along its edges and inside it at the lattice's
/// spacing.
fn under(g: &Ground, poly: &[DVec2]) -> (f64, f64, f64) {
    let step = g.spacing.x.min(g.spacing.y).max(0.25);
    let mut samples = Vec::new();
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let k = ((a.distance(b) / step).ceil() as usize).max(1);
        for s in 0..k {
            samples.push(a + (b - a) * (s as f64 / k as f64));
        }
    }
    let (lo, hi) = face::bounds(poly);
    let (nx, ny) = (
        ((hi.x - lo.x) / step).ceil() as usize,
        ((hi.y - lo.y) / step).ceil() as usize,
    );
    if nx.saturating_mul(ny) <= 4_000_000 {
        for j in 0..ny {
            for i in 0..nx {
                let p = lo + DVec2::new((i as f64 + 0.5) * step, (j as f64 + 0.5) * step);
                if rooms::inside(poly, p) {
                    samples.push(p);
                }
            }
        }
    }
    let hs: Vec<f64> = samples.iter().map(|q| g.sample(q.x, -q.y)).collect();
    let low = hs.iter().copied().fold(f64::INFINITY, f64::min);
    let high = hs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (low, high, hs.iter().sum::<f64>() / hs.len() as f64)
}

/// The yaw turning +z to plan direction `d`.
fn yaw(d: DVec2) -> f64 {
    let w = dir(d);
    double::atan2(w.x, w.z)
}

/// The perimeter's length to each corner, from the first.
fn perimeter(poly: &[DVec2]) -> Vec<f64> {
    let mut u = 0.0;
    (0..poly.len())
        .map(|i| {
            let at = u;
            u += poly[i].distance(poly[(i + 1) % poly.len()]);
            at
        })
        .collect()
}

/// The floor polygon with holes, as world points at `y`.
fn level(poly: &[DVec2], y: f64) -> Vec<DVec3> {
    poly.iter().map(|q| at(*q, y)).collect()
}

fn floor_uv(p: DVec3) -> DVec2 {
    DVec2::new(p.x, p.z)
}

/// What one storey is, laid out.
struct Laid {
    outer: Vec<DVec2>,
    inner: Vec<DVec2>,
    floor: f64,
    /// Its ceiling's height (the next slab's underside, or the top less
    /// a pitched roof's build-up).
    ceiling: f64,
    height: f64,
}

/// Builds `b`.
pub fn build(b: &Building) -> Result<Built, String> {
    let fp = plan(&b.footprint)?;
    if b.storeys.is_empty() {
        return Err("a building has one storey or more".into());
    }
    let wall = positive(b.wall, "the wall's thickness")?;
    let f = &b.foundation;
    let plinth = at_least_0(f.plinth, "the foundation's plinth")?;
    let depth = at_least_0(f.depth, "the foundation's depth")?;
    let (low, high, mean) = match &b.ground {
        Some(g) => {
            if g.columns < 2 || g.rows < 2 || g.heights.len() != g.columns * g.rows {
                return Err(format!(
                    "the ground's heights are columns × rows ({} × {}), not {}",
                    g.columns,
                    g.rows,
                    g.heights.len()
                ));
            }
            if !(g.spacing.x > 0.0 && g.spacing.y > 0.0) {
                return Err("the ground's spacing is above 0".into());
            }
            under(g, &fp)
        }
        None => (f.height, f.height, f.height),
    };
    let base = match f.level {
        Level::Lowest => low,
        Level::Highest => high,
        Level::Mean => mean,
        Level::Fixed => f.height,
    } + plinth;
    if !base.is_finite() {
        return Err("the ground under the footprint is not finite".into());
    }
    for (i, o) in b.openings.iter().enumerate() {
        positive(o.width, &format!("opening {i}'s width"))?;
        positive(o.height, &format!("opening {i}'s height"))?;
        at_least_0(o.sill, &format!("opening {i}'s sill"))?;
        at_least_0(o.rise, &format!("opening {i}'s rise"))?;
        if o.rise > 0.0 && (b.stonework.is_none() || o.dressing.is_some()) {
            return Err(format!(
                "opening {i} is arched: only stonework arches one, without a dressing"
            ));
        }
        if o.sill > 0.0 && o.dressing.as_ref().is_some_and(|d| d.fill == Fill::Leaf) {
            return Err(format!(
                "opening {i} has a sill: a leaf fills only a door (sill 0)"
            ));
        }
    }
    for u in &b.uses {
        if u.facade >= b.facades.len() {
            return Err(format!(
                "a facade use names facade {}, of {}",
                u.facade,
                b.facades.len()
            ));
        }
    }
    for (k, fa) in b.facades.iter().enumerate() {
        for p in fa {
            if let Some(o) = p.opening
                && o >= b.openings.len()
            {
                return Err(format!(
                    "facade {k} names opening {o}, of {}",
                    b.openings.len()
                ));
            }
        }
    }

    if b.stonework.is_some() && !(b.courses.is_empty() && b.quoins.is_none()) {
        return Err("stonework takes no courses or quoins".into());
    }

    // Massing: each storey's outer and inner footprint and heights.
    let mut laid: Vec<Laid> = Vec::with_capacity(b.storeys.len());
    let mut y = base;
    let mut outer = fp.clone();
    for (k, s) in b.storeys.iter().enumerate() {
        let height = positive(s.height, &format!("storey {k}'s height"))?;
        at_least_0(s.slab, &format!("storey {k}'s slab"))?;
        if k > 0 && at_least_0(s.inset, &format!("storey {k}'s inset"))? > 0.0 {
            outer = face::offset(&outer, s.inset).ok_or_else(|| {
                format!("storey {k}'s inset of {} m leaves no footprint", s.inset)
            })?;
        }
        let inner = face::offset(&outer, wall)
            .ok_or_else(|| format!("storey {k}'s walls of {wall} m leave no floor"))?;
        laid.push(Laid {
            outer: outer.clone(),
            inner,
            floor: y,
            ceiling: 0.0,
            height,
        });
        y += height;
    }
    let mut top = y;
    for k in 0..laid.len() {
        laid[k].ceiling = match b.storeys.get(k + 1) {
            Some(next) => laid[k + 1].floor - next.slab,
            // Under a pitched roof the top ceiling hangs its build-up
            // below the walls' top, so the slopes' undersides, which
            // dip that far at the outer face, stay above it.
            None if b.roof.kind != RoofKind::Flat => top - b.roof.thickness,
            None => top,
        };
        if laid[k].ceiling <= laid[k].floor {
            return Err(format!("storey {k}'s slab above leaves it no room"));
        }
    }

    let mut acc = Acc {
        datum: low.min(base),
        form: b.form,
        ..Acc::default()
    };
    let mut out = Built {
        floor: base,
        ..Default::default()
    };

    // Foundation: the ground floor's outer walls carried down below the
    // lowest ground.
    let found = low.min(base) - depth;
    let u0 = perimeter(&fp);
    let panels = b.stonework.is_none();
    for i in 0..if panels { fp.len() } else { 0 } {
        let (a, bq) = (fp[i], fp[(i + 1) % fp.len()]);
        let len = a.distance(bq);
        let e = (bq - a) / len;
        acc.panel(
            "foundation",
            at(a, 0.0),
            dir(e),
            dir(-e.perp()),
            [0.0, len],
            [found, base],
            &[],
            [u0[i], acc.datum],
            SOLID,
        );
    }

    // The facades first: every outer opening, storey by storey.
    let walls: Vec<Vec<stonework::Wall>> = (laid.iter())
        .map(|l| stonework::walls(&l.outer, !panels))
        .collect();
    let mut facades: Vec<Vec<Vec<Hole>>> = Vec::with_capacity(laid.len());
    for (k, l) in laid.iter().enumerate() {
        facades.push(facade(b, l, &walls[k], k)?);
    }
    let pitch = Pitch {
        angle: b.roof.angle,
        upper: b.roof.upper,
        rise: b.roof.rise,
        overhang: b.roof.overhang,
        thickness: b.roof.thickness,
        flare: 1.0,
    };
    // Eaves never cut the top storey's openings: its walls go on up (a
    // knee wall) until the fascia's bottom at the overhang's edge clears
    // every head and the trim over it.
    if b.roof.kind != RoofKind::Flat {
        let last = laid.len() - 1;
        let mut need: f64 = 0.0;
        for h in facades[last].iter().flatten() {
            let rise = b.openings[h.opening].dressing.as_ref().map_or(0.0, |d| {
                [&d.lintel, &d.canopy]
                    .into_iter()
                    .flatten()
                    .map(|t| t.height)
                    .sum()
            });
            need = need.max(h.h[3] + rise + 0.05 - pitch.soffit(top));
        }
        if need > 0.0 {
            top += need;
            laid[last].height += need;
            laid[last].ceiling += need;
        }
    }

    // What a break left whole: a storey's floor, and what it encloses, up
    // to the next floor or the roof.
    let whole = base + b.stonework.as_ref().map_or(f64::INFINITY, Stonework::whole);
    let floored = |k: usize| k == 0 || laid[k].floor <= whole;
    let closed = |k: usize| laid.get(k + 1).map_or(top, |l| l.floor) <= whole;

    // Then the interior: each storey's rooms keep clear of its openings and
    // the stair well from below; its stairs keep clear of its doors.
    let mut plans = Vec::new();
    let mut flights: Vec<Option<Flight>> = vec![None; laid.len()];
    if let Some(int) = &b.interior {
        let door = b.openings.get(int.door).ok_or_else(|| {
            format!(
                "the interior's door is opening {}, of {}",
                int.door,
                b.openings.len()
            )
        })?;
        let pw = positive(int.partition, "a partition's thickness")?;
        let front = (fp[1] - fp[0]).normalize();
        let shares = |k: usize| match &b.storeys[k].rooms[..] {
            [] => &int.rooms[..],
            own => own,
        };
        let stairs = int.stairs.as_ref();
        let heights = |k: usize| [laid[k].floor, laid[k + 1].floor, laid[k].ceiling];
        // Storey `k`'s rooms, the flight that goes on there from `below`,
        // and what stairs to climb there keep clear of.
        let lay = |k: usize, below: Option<&Flight>| -> Result<_, String> {
            let l = &laid[k];
            let mut keep = keep_of(l, &facades[k], wall, below);
            let mut blocks = below.map(Flight::open).unwrap_or_default();
            let mut well = blocks.clone();
            well.extend(below.into_iter().flat_map(Flight::landing));
            // Above the ground floor the well stacks: the next flight
            // turns back beside the one below (a dog-leg), sharing its
            // landing, planned before the rooms so no partition crosses it.
            let mut stacked = None;
            if let (Some(st), Some(fb)) = (stairs.filter(|_| k + 1 < laid.len()), below) {
                stacked = fb.on(st, [&l.inner, &laid[k + 1].inner], heights(k), &keep)?;
                if let Some(fl) = &stacked {
                    let next = [fl.steps(), fl.start(), fl.landing()].concat();
                    keep.extend(&next);
                    well.extend(next);
                    blocks.extend(fl.steps());
                }
            }
            let p = rooms::plan(
                &l.inner,
                shares(k),
                front,
                pw,
                door.width,
                int.loops,
                [&keep, &well],
                &blocks,
                b.seed ^ (k as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15),
            )?;
            Ok((p, stacked, keep))
        };
        let reaches = |k: usize,
                       plan: &rooms::Plan,
                       below: Option<&Flight>,
                       up: Option<&Flight>| {
            if !closed(k) {
                return Ok(());
            }
            let l = &laid[k];
            let entrances: Vec<DVec2> = (facades[k].iter().flatten())
                .filter(|h| h.h[2] <= l.floor + 1e-9)
                .map(|h| h.a + h.e * ((h.h[0] + h.h[1]) / 2.0) + h.e.perp() * (wall + PATH / 2.0))
                .collect();
            reach::Storey {
                inner: &l.inner,
                plan,
                wall: pw,
                door: door.width,
                stairs: stairs.map_or(f64::INFINITY, |s| s.width),
                entrances: &entrances,
                below,
                up,
            }
            .check()
        };
        for k in 0..laid.len() {
            let name = |e: String| format!("storey {k}: {e}");
            let below = k.checked_sub(1).and_then(|j| flights[j].clone());
            let (p, mut up, keep) = lay(k, below.as_ref()).map_err(name)?;
            if let (Some(st), None) = (stairs.filter(|_| k + 1 < laid.len()), &up) {
                if st.room >= p.rooms.len() {
                    return Err(name(format!(
                        "the stairs climb in room {}, of {}",
                        st.room,
                        p.rooms.len()
                    )));
                }
                // The doors' passages and the outer doors' halls.
                let mut avoid: Vec<[DVec2; 4]> = thick(&keep).collect();
                for d in &p.doors {
                    let cut = &p.cuts[d.cut];
                    let along = (cut.b - cut.a).normalize();
                    let a = cut.a + along * (d.at - door.width / 2.0)
                        - along.perp() * (pw / 2.0 + PASSAGE);
                    avoid.push(rect(a, along, door.width, pw + 2.0 * PASSAGE));
                }
                // How many storeys, from this one up, all of whose rooms
                // are reached with flights that go on from `fl`: one that
                // has to start elsewhere leaves two wells in a floor.
                let mut best = 0;
                let mut good = |fl: &Flight| {
                    // Where they go on at all, which is soon found, first.
                    let mut above: Vec<(rooms::Plan, Option<Flight>)> = Vec::new();
                    for j in k + 1..laid.len() {
                        let from = above.last().map_or(Some(fl), |(_, up)| up.as_ref());
                        let Some(Ok((p, next, _))) = from.map(|f| lay(j, Some(f))) else {
                            break;
                        };
                        above.push((p, next));
                    }
                    if above.len() < best {
                        return 0;
                    }
                    if reaches(k, &p, below.as_ref(), Some(fl)).is_err() {
                        return 0;
                    }
                    let mut from = Some(fl);
                    for (n, (p, next)) in above.iter().enumerate() {
                        if reaches(k + 1 + n, p, from, next.as_ref()).is_err() {
                            return n + 1;
                        }
                        from = next.as_ref();
                    }
                    best = best.max(above.len() + 1);
                    above.len() + 1
                };
                let mut most = 0;
                Flight::place(
                    st,
                    [&p.rooms[st.room], &laid[k + 1].inner],
                    pw,
                    heights(k),
                    &avoid,
                    &mut |fl| {
                        let n = good(&fl);
                        if up.is_none() || n > most {
                            (most, up) = (n, Some(fl));
                        }
                        n == laid.len() - k
                    },
                )
                .map_err(name)?;
            }
            reaches(k, &p, below.as_ref(), up.as_ref()).map_err(name)?;
            flights[k] = up;
            plans.push(p);
        }
    }

    out.top = top;

    // Floors, ceilings and terraces, up to the stones' dressed faces.
    let lapped: Vec<Vec<DVec2>> = laid
        .iter()
        .map(|l| match &b.stonework {
            Some(_) => face::offset(&l.outer, (wall - LAP).max(wall / 2.0)),
            None => Some(l.inner.clone()),
        })
        .collect::<Option<_>>()
        .ok_or("the walls leave no floor")?;
    for (k, l) in laid.iter().enumerate().filter(|(k, _)| floored(*k)) {
        let hole: Vec<Vec<DVec3>> = match k.checked_sub(1).and_then(|j| flights[j].as_ref()) {
            Some(fl) => vec![level(&fl.well(), l.floor)],
            None => Vec::new(),
        };
        acc.poly(
            "floor",
            &level(&lapped[k], l.floor),
            &hole,
            DVec3::Y,
            &floor_uv,
            FLOOR,
        );
        let up: Vec<Vec<DVec3>> = match flights[k].as_ref() {
            Some(fl) => vec![level(&fl.well(), l.ceiling)],
            None => Vec::new(),
        };
        if closed(k) {
            acc.poly(
                "ceiling",
                &level(&lapped[k], l.ceiling),
                &up,
                -DVec3::Y,
                &floor_uv,
                SOLID,
            );
        }
        if k > 0 && b.storeys[k].inset > 0.0 {
            // The roof of the storey below round this one.
            let below = &laid[k - 1].outer;
            let ring: Vec<DVec3> = l.outer.iter().rev().map(|q| at(*q, l.floor)).collect();
            acc.poly(
                "terrace",
                &level(below, l.floor),
                &[ring],
                DVec3::Y,
                &floor_uv,
                FLOOR,
            );
            // The slab's edge between the storey's floor and the terrace.
        }
    }

    // Walls, openings and pieces.
    let flat_roof = b.roof.kind == RoofKind::Flat;
    let parapet = if flat_roof {
        at_least_0(b.roof.parapet, "the roof's parapet")?
    } else {
        0.0
    };
    if let Some(st) = &b.stonework {
        let stepped: Vec<bool> = (b.storeys.iter().enumerate())
            .map(|(k, s)| k > 0 && s.inset > 0.0)
            .collect();
        let rises: Vec<f64> = b.openings.iter().map(|o| o.rise).collect();
        let site = stonework::Site {
            found,
            base,
            top: top + parapet,
            wall,
            ground: b.ground.as_ref(),
            level: f.height,
            seed: b.seed,
        };
        stonework::lay(&mut acc, st, &laid, &stepped, &facades, &rises, &site)?;
    }
    // The top storey's walls that stand under eaves, and where those start;
    // how much runs down this house, from the next.
    let joined: Vec<(DVec2, f64)> = (b.joined.iter())
        .map(|(way, c)| (DVec2::new(way.x, -way.y), *c))
        .collect();
    let top_walls = &laid.last().expect("a storey").outer;
    let eaved: Vec<bool> = (roof::eaved(top_walls, b.roof.kind).into_iter())
        .zip(trim::shared(top_walls, &joined))
        .map(|(eaved, shared)| eaved && !shared)
        .collect();
    let soffit = pitch.soffit(top);
    // What hangs from the eaves hangs from the drawn ones.
    let edge = pitch.swept(b.form);
    let share = 0.55 + 0.45 * (hash::splitmix64(b.seed ^ 0x5ed) >> 11) as f64 / (1u64 << 53) as f64;
    let mut blockers: Vec<Vec<furnish::Blocker>> = laid.iter().map(|_| Vec::new()).collect();
    for (k, l) in laid.iter().enumerate() {
        let last = k + 1 == laid.len();
        let n = l.outer.len();
        let u = perimeter(&l.outer);
        let wall_top = l.floor + l.height + if last { parapet } else { 0.0 };
        let own = stonework::round(&l.outer);
        let first = out.walls.len();
        // The walls the next house stands against.
        let shared = trim::shared(&l.outer, &joined);
        let ruined = b.stonework.as_ref().is_some_and(|s| s.ruin.is_some());
        for i in 0..if ruined { 0 } else { n } {
            let (a, bq) = (l.outer[i], l.outer[(i + 1) % n]);
            out.walls.push(OuterWall {
                storey: k as u32,
                from: at(a, l.floor),
                to: at(bq, l.floor),
                yaw: yaw(-(bq - a).normalize().perp()),
                top: wall_top,
                eave: (last && !flat_roof && eaved[i]).then(|| Eave {
                    height: edge.soffit(top),
                    out: edge.overhang,
                    depth: edge.thickness,
                }),
            });
        }
        for (i, (w, hs)) in walls[k].iter().zip(&facades[k]).enumerate() {
            for hole in hs {
                let &Hole {
                    opening: oi,
                    h,
                    mid,
                    a,
                    e,
                } = hole;
                let out_n = -e.perp();
                let o = &b.openings[oi];
                let holds = (b.stonework.as_ref())
                    .is_none_or(|s| s.holds(w, hole, [stonework::round(&fp), own], base));
                let door = o.sill == 0.0;
                blockers[k].push(furnish::Blocker {
                    a: a + e * h[0] - out_n * wall,
                    b: a + e * h[1] - out_n * wall,
                    sill: o.sill,
                });
                let foot = a + e * mid;
                let mut leaf = None;
                if holds {
                    out.pieces.push(Piece {
                        kind: o.kind,
                        position: at(foot, h[2]) - dir(out_n) * o.depth,
                        yaw: yaw(out_n),
                        width: o.width,
                        height: o.height,
                        storey: k as u32,
                    });
                    if let Some(dr) = &o.dressing {
                        leaf = trim::dress(&mut acc, a, e, wall, h, door, dr)
                            .map_err(|e| format!("storey {k} wall {i}: opening {oi}: {e}"))?;
                    }
                }
                if panels {
                    reveals(&mut acc, a, e, wall, h, door);
                } else if door && floored(k) {
                    threshold(&mut acc, a, e, wall, h, true);
                }
                let inside = foot - out_n * (wall + 0.05);
                let room = (plans.get(k).filter(|_| closed(k)))
                    .and_then(|p| p.rooms.iter().position(|r| rooms::inside(r, inside)))
                    .map_or(OUTSIDE, |r| r as u32);
                if holds && !ruined {
                    out.outward.push(Outward {
                        opening: oi as u32,
                        r#use: match () {
                            () if door => OutwardUse::Door,
                            () if k == 0 && o.width >= SHOP => OutwardUse::Shop,
                            () => OutwardUse::Window,
                        },
                        storey: k as u32,
                        room,
                        wall: (first + w.edge) as u32,
                        position: at(foot, h[2]),
                        yaw: yaw(out_n),
                        width: o.width,
                        height: o.height,
                    });
                }
                if !door || !floored(k) {
                    continue;
                }
                out.doors.push(Door {
                    storey: k as u32,
                    rooms: [room, OUTSIDE],
                    position: at(foot, l.floor),
                    width: o.width,
                    leaf: leaf.map(|lf| Leaf::of(lf, yaw(out_n))),
                });
                if k == 0 {
                    steps(&mut acc, b, foot, e, out_n, o.width, l.floor, depth)
                        .map_err(|e| format!("wall {i}: opening {oi}: {e}"))?;
                }
            }
        }
        // A panelled storey's walls are its outline's edges.
        let wall_holes: Vec<Vec<[f64; 4]>> = (facades[k].iter())
            .map(|hs| hs.iter().map(|h| h.h).collect())
            .collect();
        for i in 0..n {
            let (a, bq) = (l.outer[i], l.outer[(i + 1) % n]);
            let len = a.distance(bq);
            let e = (bq - a) / len;
            let out_n = -e.perp();
            if panels {
                let holes = &wall_holes[i][..];
                let mut ledges: Vec<Ledge> = facades[k][i]
                    .iter()
                    .filter_map(|h| Ledge::sill(h.h, b.openings[h.opening].dressing.as_ref()?))
                    .collect();
                ledges.extend(
                    b.courses
                        .iter()
                        .filter(|c| (c.from as usize..=c.to as usize).contains(&k))
                        .filter(|_| !shared[i])
                        .filter_map(|c| Ledge::course(c, len, l.floor)),
                );
                let stepped = b.storeys.get(k + 1).is_some_and(|s| s.inset > 0.0);
                if (last && eaved[i]) || stepped {
                    let y = if last && !flat_roof { soffit } else { wall_top };
                    ledges.push(Ledge::eaves(len, y));
                }
                acc.shed_panel(
                    "wall",
                    at(a, 0.0),
                    dir(e),
                    dir(out_n),
                    [0.0, len],
                    [l.floor, wall_top],
                    holes,
                    [u[i], acc.datum],
                    &ledges,
                    share,
                );
                if !b.form.is_life() {
                    // Over whatever runs along its foot.
                    let foot = (b.courses.iter())
                        .filter(|c| {
                            (c.from as usize..=c.to as usize).contains(&k) && c.bottom < 0.5
                        })
                        .map(|c| c.bottom + c.height)
                        .fold(0.0, f64::max);
                    let head = if last && eaved[i] { soffit } else { wall_top };
                    let mut rng = Rng::new(b.seed as u32).fork(&format!("bricks {k} {i}"));
                    trim::bricks(
                        &mut acc,
                        "wall",
                        [a, e, out_n],
                        len,
                        [l.floor + foot + 0.02, head],
                        holes,
                        b.quoins.is_none(),
                        &mut rng,
                    );
                }
                // The inner face, from corner to corner of the inner polygon.
                let (ia, ib) = (l.inner[i], l.inner[(i + 1) % n]);
                let (sa, sb) = ((ia - a).dot(e), (ib - a).dot(e));
                acc.panel(
                    "interior",
                    at(a - out_n * wall, 0.0),
                    dir(e),
                    dir(-out_n),
                    [sa, sb],
                    [l.floor, if last { wall_top } else { l.ceiling }],
                    holes,
                    [u[i], acc.datum],
                    SOLID,
                );
            }
            if !closed(k) {
                continue;
            }
            if let Some(kind) = b.corner {
                let prev = l.outer[(i + n - 1) % n];
                let pe = (a - prev).normalize();
                out.pieces.push(Piece {
                    kind,
                    position: at(a, l.floor),
                    yaw: yaw((-pe.perp() + out_n).normalize_or_zero()),
                    width: 0.0,
                    height: l.height,
                    storey: k as u32,
                });
            }
        }
        for c in &b.courses {
            if (c.from as usize..=c.to as usize).contains(&k) {
                let y0 = l.floor + c.bottom;
                trim::course(
                    &mut acc,
                    &c.label,
                    &l.outer,
                    [y0, y0 + c.height],
                    c.projection,
                    &wall_holes,
                    &joined,
                )
                .map_err(|e| format!("storey {k}: {e}"))?;
            }
        }
        if let Some(q) = &b.quoins {
            trim::quoins(
                &mut acc,
                &l.outer,
                &joined,
                [l.floor, l.floor + l.height],
                q,
            );
        }
        if last && parapet > 0.0 && panels {
            // The parapet's cap, or a coping standing out past both faces.
            let c = at_least_0(b.roof.coping, "the parapet's coping")?;
            let (o, i) = if c > 0.0 {
                (
                    (joined.iter()).fold(
                        face::offset(&l.outer, -c)
                            .ok_or("the coping turns the walls inside out")?,
                        |o, (way, at)| face::clip(&o, *way, *at),
                    ),
                    face::offset(&l.inner, c).ok_or("the coping closes over the roof")?,
                )
            } else {
                (l.outer.clone(), l.inner.clone())
            };
            let ring: Vec<DVec3> = i.iter().rev().map(|q| at(*q, wall_top)).collect();
            acc.poly(
                if c > 0.0 { "coping" } else { "wall" },
                &level(&o, wall_top),
                &[ring],
                DVec3::Y,
                &floor_uv,
                SOLID,
            );
            if c > 0.0 {
                let h = c.min(0.5 * parapet);
                let ring: Vec<DVec3> = i.iter().map(|q| at(*q, wall_top - h)).collect();
                let under: Vec<DVec3> = o.iter().rev().map(|q| at(*q, wall_top - h)).collect();
                acc.poly("coping", &under, &[ring], -DVec3::Y, &floor_uv, SOLID);
                for (poly, sign) in [(&o, 1.0), (&i, -1.0)] {
                    let m = poly.len();
                    let uu = perimeter(poly);
                    for j in 0..m {
                        let (p, q) = (poly[j], poly[(j + 1) % m]);
                        let len = p.distance(q);
                        let e = (q - p) / len;
                        acc.panel(
                            "coping",
                            at(p, 0.0),
                            dir(e),
                            dir(-e.perp() * sign),
                            [0.0, len],
                            [wall_top - h, wall_top],
                            &[],
                            [uu[j], 0.0],
                            SOLID,
                        );
                    }
                }
            }
        }
    }

    // Interior walls, doors and stairs.
    if let Some(int) = &b.interior {
        let door = &b.openings[int.door];
        // The hall: the room the ground floor's first outer door opens into.
        let hall = out
            .doors
            .iter()
            .find(|d| d.storey == 0 && d.rooms[1] == OUTSIDE && d.rooms[0] != OUTSIDE)
            .map(|d| d.rooms[0] as usize);
        let mut roles = Vec::with_capacity(plans.len());
        for (k, p) in plans.iter().enumerate().take_while(|(k, _)| closed(*k)) {
            let l = &laid[k];
            partitions(&mut acc, p, int.partition, door, l, k as u32, &mut out)?;
            // The well: the flight climbing from here, else the one arriving.
            let holder = flights[k]
                .as_ref()
                .or_else(|| k.checked_sub(1).and_then(|j| flights[j].as_ref()))
                .and_then(|f| {
                    let mid = f.middle();
                    p.rooms.iter().position(|r| rooms::inside(r, mid))
                });
            let role = rooms::roles(&p.rooms, k == 0, hall.filter(|_| k == 0), holder);
            for (r, poly) in p.rooms.iter().enumerate() {
                out.rooms.push(Room {
                    storey: k as u32,
                    room: r as u32,
                    role: role[r],
                    floor: l.floor,
                    polygon: poly.iter().map(|q| DVec2::new(q.x, -q.y)).collect(),
                });
            }
            if let Some(fl) = &flights[k] {
                fl.lay(
                    &mut acc,
                    holder.map(|r| &p.rooms[r][..]),
                    [l.ceiling, laid[k + 1].floor],
                    &laid[k + 1].inner,
                    flights[k + 1].as_ref().filter(|_| closed(k + 1)),
                );
            }
            roles.push(role);
        }
        // Then the furnishings, among the doors and stairs.
        for (k, p) in plans.iter().enumerate().take_while(|(k, _)| closed(*k)) {
            let mut doorways = std::mem::take(&mut blockers[k]);
            for d in &p.doors {
                let cut = &p.cuts[d.cut];
                let along = (cut.b - cut.a).normalize();
                let mid = cut.a + along * d.at;
                doorways.push(furnish::Blocker {
                    a: mid - along * (door.width / 2.0),
                    b: mid + along * (door.width / 2.0),
                    sill: 0.0,
                });
            }
            // The flights here and their landings, and the landing the one
            // from below arrives on.
            let (mut stairs, mut landings) = (Vec::new(), Vec::new());
            if let Some(f) = &flights[k] {
                stairs.extend(f.steps());
                landings.extend(f.start());
            }
            if let Some(f) = k.checked_sub(1).and_then(|j| flights[j].as_ref()) {
                stairs.extend(f.open());
                landings.extend(f.landing());
            }
            let (pieces, unplaced) = furnish::furnish(
                &int.furnish,
                k,
                &p.rooms,
                &roles[k],
                &laid[k].inner,
                int.partition,
                [door.width, door.height],
                &doorways,
                &stairs,
                &landings,
                [laid[k].floor, laid[k].ceiling],
                b.seed ^ (k as u64).wrapping_mul(0xd1b5_4a32_d192_ed03),
            )
            .map_err(|e| format!("storey {k}: {e}"))?;
            out.pieces.extend(pieces);
            out.unplaced.extend(unplaced);
        }
    }

    // The roof.
    let tl = laid.last().expect("a storey");
    if top > whole {
        // Nothing is left to carry one.
    } else if flat_roof {
        let poly = match parapet > 0.0 {
            true => &lapped[laid.len() - 1],
            false => &tl.outer,
        };
        acc.poly("roof", &level(poly, top), &[], DVec3::Y, &floor_uv, FLOOR);
    } else {
        let origin = DVec3::new(0.0, top, 0.0);
        let f = Face::new(
            origin,
            DVec3::X,
            DVec3::NEG_Z,
            tl.outer.clone(),
            Uv::world(origin, DVec3::X, DVec3::NEG_Z),
            b.seed,
            0,
        );
        let mut slopes = Vec::new();
        let life = roof::roof(&f, b.roof.kind, &pitch, base, &joined)?;
        // What a style draws is over what stops a body.
        let (drawn, how) = if b.form.is_life() {
            (life, SOLID)
        } else {
            for (role, piece) in life {
                let pts: Vec<DVec3> = piece.poly.iter().map(|p| piece.world(*p)).collect();
                acc.surface(None, &pts, &[], piece.n, &floor_uv, SOLID);
                if matches!(role, roof::Role::Slope) {
                    slopes.push(pts);
                }
            }
            (
                roof::heavy(&f, b.roof.kind, &pitch, base, b.form, &joined)?,
                trim::DRAWN,
            )
        };
        for (role, piece) in drawn {
            let label = match role {
                roof::Role::Slope => "roof",
                roof::Role::Gable => "gable",
                roof::Role::Eave => "eave",
                roof::Role::Fascia => "fascia",
            };
            let pts: Vec<DVec3> = piece.poly.iter().map(|p| piece.world(*p)).collect();
            if matches!(role, roof::Role::Slope) && b.form.is_life() {
                slopes.push(pts.clone());
            }
            let map = |p: DVec3| {
                let local = DVec2::new(
                    (p - piece.origin).dot(piece.x),
                    (p - piece.origin).dot(piece.y),
                );
                piece.uv.at(local)
            };
            acc.poly(label, &pts, &[], piece.n, &map, how);
        }
        if let Some(c) = &b.roof.chimneys {
            c.stand(&mut acc, slopes, &tl.outer, !panels, b.seed)?;
        }
    }

    for m in acc.parts.values_mut().filter(|m| !m.colors.is_empty()) {
        m.colors.resize(m.positions.len(), [1.0; 4]);
    }
    out.parts = acc.parts.into_iter().collect();
    out.collision = acc.collision;
    out.walkable = acc.walkable;
    Ok(out)
}

/// An outer opening laid on a wall: which, where along the wall
/// (`[s0, s1, y0, y1]`), its middle, and the line along the wall there:
/// where its `s` of 0 is and its way.
struct Hole {
    opening: usize,
    h: [f64; 4],
    mid: f64,
    a: DVec2,
    e: DVec2,
}

/// Every outer opening of storey `k`, wall by wall: the facade its uses
/// give each wall, split along it.
fn facade(
    b: &Building,
    l: &Laid,
    walls: &[stonework::Wall],
    k: usize,
) -> Result<Vec<Vec<Hole>>, String> {
    let n = l.outer.len();
    let front_out = -(l.outer[1] - l.outer[0]).normalize().perp();
    let mut out = Vec::with_capacity(walls.len());
    for (i, w) in walls.iter().enumerate() {
        let (a, bq) = (l.outer[w.edge], l.outer[(w.edge + 1) % n]);
        let out_n = -(bq - a).normalize().perp();
        let len = w.length();
        let side = if let Some(side) = b.facing(DVec2::new(out_n.x, -out_n.y)) {
            side
        } else if w.edge == 0 {
            Sides::Front
        } else if out_n.dot(front_out) < -0.7 {
            Sides::Back
        } else {
            Sides::Sides
        };
        let fac = b
            .uses
            .iter()
            .rev()
            .find(|u| {
                (u.from as usize..=u.to as usize).contains(&k)
                    && (u.sides == Sides::All || u.sides == side)
            })
            .map(|u| &b.facades[u.facade]);
        // Its first wall lets one in; on a lot's others, some as short as its
        // corners leave them, an opening without room is left out.
        let spare = w.edge != 0 && !b.faces.is_empty();
        let mut holes = Vec::new();
        if let Some(fac) = fac {
            let parts: Vec<(Size, f64)> = fac
                .iter()
                .map(|p| Ok((p.size, positive(p.length, "a facade part's length")?)))
                .collect::<Result<_, String>>()?;
            let door = |pi: usize| {
                let o = &b.openings[fac[pi].opening?];
                (o.sill == 0.0).then_some(o.width)
            };
            let hall = |mid: f64, width: f64| {
                let (a, e) = w.line([mid - width / 2.0, mid + width / 2.0]);
                let from = a + e * (mid - width / 2.0) + e.perp() * b.wall;
                clear(&l.inner, from, e, width)
            };
            let mut pieces = split::pieces(&parts, len)?;
            if k == 0 {
                pieces = lead_in(pieces, &door, &hall);
            }
            for (pi, s0, s1) in pieces {
                let Some(oi) = fac[pi].opening else { continue };
                let o = &b.openings[oi];
                if o.width > s1 - s0 + 1e-9 {
                    if spare {
                        continue;
                    }
                    return Err(format!(
                        "storey {k} wall {i}: opening {oi} is {} m wide, its part {:.3} m",
                        o.width,
                        s1 - s0
                    ));
                }
                if o.sill + o.height > l.ceiling - l.floor + 1e-9 {
                    return Err(format!(
                        "storey {k}: opening {oi}'s top ({} m) is above its ceiling ({:.3} m)",
                        o.sill + o.height,
                        l.ceiling - l.floor
                    ));
                }
                let mid = (s0 + s1) / 2.0;
                if k == 0 && o.sill == 0.0 {
                    let deep = hall(mid, o.width);
                    if deep < HALL - 1e-6 {
                        if spare {
                            continue;
                        }
                        return Err(format!(
                            "storey {k} wall {i}: nowhere along it can one walk in at opening {oi}, a door: the floor behind it is {deep:.1} m deep at most, {HALL} m needed"
                        ));
                    }
                }
                let (a, e) = w.line([mid - o.width / 2.0, mid + o.width / 2.0]);
                holes.push(Hole {
                    opening: oi,
                    a,
                    e,
                    h: [
                        mid - o.width / 2.0,
                        mid + o.width / 2.0,
                        l.floor + o.sill,
                        l.floor + o.sill + o.height,
                    ],
                    mid,
                });
            }
        }
        out.push(holes);
    }
    Ok(out)
}

/// Metres of floor a body needs straight in from a door: a step past its
/// leaf, and itself.
const HALL: f64 = 1.4;

/// How far straight in from the inner face, up to [`HALL`], the floor runs
/// clear of the walls behind an opening `width` wide from `from` along `e`.
fn clear(inner: &[DVec2], from: DVec2, e: DVec2, width: f64) -> f64 {
    const STEP: f64 = 0.1;
    // Past the inner face, which on a round wall bows in before the way.
    const PAST: usize = 3;
    let from = from + e.perp() * (PAST as f64 * STEP);
    let n = inner.len();
    let free = |deep: f64| {
        let q = rect(from, e, width, deep);
        q.iter().all(|p| rooms::inside(inner, *p))
            && (0..n).all(|i| {
                (0..4).all(|k| !crosses(q[k], q[(k + 1) % 4], inner[i], inner[(i + 1) % n]))
            })
    };
    let steps = (HALL / STEP).round() as usize - PAST;
    match (1..=steps).take_while(|k| free(*k as f64 * STEP)).count() {
        0 => 0.0,
        k => (PAST + k) as f64 * STEP,
    }
}

/// A wall's `pieces` (each its part and its span) with every door where one
/// can walk in: behind one near an acute corner the next wall runs across the
/// way, so it changes places with the parts beside it until its `hall` (by
/// its middle and width) is [`HALL`] deep, the fewest that will do; on a wall
/// with no such place it is where the hall is deepest.
fn lead_in(
    pieces: Vec<(usize, f64, f64)>,
    door: &dyn Fn(usize) -> Option<f64>,
    hall: &dyn Fn(f64, f64) -> f64,
) -> Vec<(usize, f64, f64)> {
    let start = pieces.first().map_or(0.0, |p| p.1);
    let laid = |order: &[(usize, f64)]| {
        let mut at = start;
        (order.iter())
            .map(|(part, len)| {
                at += len;
                (*part, at - len, at)
            })
            .collect::<Vec<_>>()
    };
    // The shallowest of its halls, as whole steps so that alike are equal.
    let worst = |laid: &[(usize, f64, f64)]| {
        (laid.iter())
            .filter_map(|(part, s0, s1)| Some(hall((s0 + s1) / 2.0, door(*part)?)))
            .map(|deep| (deep * 100.0).round() as u32)
            .min()
    };
    let enough = (HALL * 100.0).round() as u32;
    let Some(mut deepest) = worst(&pieces).filter(|deep| *deep < enough) else {
        return pieces;
    };
    let order: Vec<(usize, f64)> = pieces.iter().map(|(k, s0, s1)| (*k, s1 - s0)).collect();
    let doors: Vec<usize> = (0..order.len())
        .filter(|i| door(order[*i].0).is_some())
        .collect();
    let mut best = pieces;
    for by in 1..order.len() {
        for from in &doors {
            for to in [from.checked_add(by), from.checked_sub(by)] {
                let Some(to) = to.filter(|to| *to < order.len()) else {
                    continue;
                };
                let mut moved = order.clone();
                let part = moved.remove(*from);
                moved.insert(to, part);
                let moved = laid(&moved);
                let deep = worst(&moved).unwrap_or(enough);
                if deep > deepest {
                    (best, deepest) = (moved, deep);
                }
            }
        }
        if deepest >= enough {
            break;
        }
    }
    best
}

/// The least metres a landing reaches before a straight flight's first
/// step and past its last, and the depth of a hall before a door.
pub const LANDING: f64 = 1.1;
/// Metres kept clear before a doorway (either side), the stairs' landings
/// excepted.
pub const PASSAGE: f64 = 0.85;
/// How far floors run on into walls of stones, whose faces stand uneven.
const LAP: f64 = 0.06;

/// A plan rectangle from `a` along unit `e` for `len`, `d` to its left.
fn rect(a: DVec2, e: DVec2, len: f64, d: f64) -> [DVec2; 4] {
    let s = e.perp();
    [a, a + e * len, a + e * len + s * d, a + s * d]
}

/// The rectangles of storey `k` its cuts keep clear of: each outer
/// opening's span on the walls' inner face (a door's with a hall
/// [`LANDING`] deep), and the stair well from below with its landing.
fn keep_of(l: &Laid, holes: &[Vec<Hole>], wall: f64, below: Option<&Flight>) -> Vec<[DVec2; 4]> {
    let mut keep = Vec::new();
    for hs in holes {
        for h in hs {
            let (a, e) = (h.a, h.e);
            let depth = if h.h[2] <= l.floor + 1e-9 {
                LANDING
            } else {
                0.05
            };
            // From the inner face into the room (e.perp() is inward).
            keep.push(rect(
                a + e * h.h[0] + e.perp() * wall,
                e,
                h.h[1] - h.h[0],
                depth,
            ));
        }
    }
    if let Some(fl) = below {
        keep.extend(fl.open());
        keep.extend(fl.landing());
    }
    keep
}

/// An opening's reveals through a wall `wall` thick: its jambs, its head
/// and its sill (a door's threshold, walkable).
fn reveals(acc: &mut Acc, a: DVec2, e: DVec2, wall: f64, h: [f64; 4], door: bool) {
    let inward = e.perp();
    let p = |s: f64, d: f64, y: f64| at(a + e * s + inward * d, y);
    let map = |p0: DVec3| move |q: DVec3| DVec2::new((q - p0).length(), q.y);
    let jamb_l = [
        p(h[0], 0.0, h[2]),
        p(h[0], wall, h[2]),
        p(h[0], wall, h[3]),
        p(h[0], 0.0, h[3]),
    ];
    acc.poly("reveal", &jamb_l, &[], dir(e), &map(jamb_l[0]), SOLID);
    let jamb_r = [
        p(h[1], 0.0, h[2]),
        p(h[1], 0.0, h[3]),
        p(h[1], wall, h[3]),
        p(h[1], wall, h[2]),
    ];
    acc.poly("reveal", &jamb_r, &[], dir(-e), &map(jamb_r[0]), SOLID);
    let head = [
        p(h[0], 0.0, h[3]),
        p(h[0], wall, h[3]),
        p(h[1], wall, h[3]),
        p(h[1], 0.0, h[3]),
    ];
    acc.poly("reveal", &head, &[], -DVec3::Y, &floor_uv, SOLID);
    threshold(acc, a, e, wall, h, door);
}

/// An opening's bottom through the wall: a door's is floor.
fn threshold(acc: &mut Acc, a: DVec2, e: DVec2, wall: f64, h: [f64; 4], door: bool) {
    let p = |s: f64, d: f64| at(a + e * s + e.perp() * d, h[2]);
    let sill = [p(h[0], 0.0), p(h[1], 0.0), p(h[1], wall), p(h[0], wall)];
    acc.poly(
        if door { "floor" } else { "reveal" },
        &sill,
        &[],
        DVec3::Y,
        &floor_uv,
        if door { FLOOR } else { SOLID },
    );
}

/// An outdoor step (or landing): its plan quadrilateral, its top and its
/// bottom, and a rail along each open edge (its ends and the direction
/// into the step).
struct Step {
    q: [DVec2; 4],
    top: f64,
    bottom: f64,
    rails: Vec<(DVec2, DVec2, DVec2)>,
}

/// The most an outdoor step's open side stands above the ground before it
/// takes a cheek wall [`RAIL`] high and [`CHEEK`] thick.
const FALL: f64 = 0.6;
const CHEEK: f64 = 0.2;

impl Step {
    fn lay(self, acc: &mut Acc) {
        acc.block("steps", self.q, self.top, self.bottom, true);
        for (a, b, inward) in self.rails {
            // A cheek wall of the steps' own stone standing on the step,
            // its outer face on the step's edge.
            let q = [a, b, b + inward * CHEEK, a + inward * CHEEK];
            let q = if face::area2(&q) < 0.0 {
                [q[3], q[2], q[1], q[0]]
            } else {
                q
            };
            acc.block("steps", q, self.top + RAIL, self.top, false);
        }
    }
}

/// Steps from an outer door at `floor` down to the ground before it: as
/// many as the ground where they end needs (solved again until they
/// meet it), straight out, the door's width plus `margin` each side wide;
/// when those leave `Building::plot`, a landing before the door and the
/// steps down along the facade, to whichever side stays inside it, both
/// that width clear between the wall and their cheek wall. Refused when
/// neither fits the plot.
#[allow(clippy::too_many_arguments)]
fn steps(
    acc: &mut Acc,
    b: &Building,
    foot: DVec2,
    e: DVec2,
    out_n: DVec2,
    width: f64,
    floor: f64,
    depth: f64,
) -> Result<(), String> {
    let s = &b.steps;
    if s.riser <= 0.0 {
        return Ok(());
    }
    let tread = positive(s.tread, "a step's tread")?;
    let margin = at_least_0(s.margin, "the steps' margin")?;
    let Some(g) = &b.ground else { return Ok(()) };
    let half = width / 2.0 + margin;
    let low = |q: DVec2, across: DVec2, hw: f64| {
        let (l, r) = (q - across * hw, q + across * hw);
        g.sample(l.x, -l.y).min(g.sample(r.x, -r.y))
    };
    let mut plot: Vec<DVec2> = b.plot.iter().map(|p| DVec2::new(p.x, -p.y)).collect();
    if face::area2(&plot) < 0.0 {
        plot.reverse();
    }
    let inside = |q: &[DVec2; 4]| plot.len() < 3 || q.iter().all(|c| rooms::inside(&plot, *c));
    // A run down from `top` at the line through `c` across `across`
    // (`hw` either side), along `d`: its blocks, or None outside the plot.
    let run = |c: DVec2,
               d: DVec2,
               across: DVec2,
               hw: f64,
               top: f64,
               sides: &[f64]|
     -> Result<Option<Vec<Step>>, String> {
        let at_d = |x: f64| low(c + d * x, across, hw);
        let mut n = ((top - at_d(tread)) / s.riser).ceil().max(0.0) as usize;
        for _ in 0..32 {
            let m = ((top - at_d(n.saturating_sub(1) as f64 * tread + tread * 0.5)) / s.riser)
                .ceil()
                .max(0.0) as usize;
            if m == n {
                break;
            }
            n = m;
        }
        if n > 256 {
            return Err(format!(
                "the steps down from a door fall {:.2} m: more than 256 steps",
                top - at_d(0.0)
            ));
        }
        if n <= 1 {
            return Ok(Some(Vec::new()));
        }
        let h = (top - at_d((n - 1) as f64 * tread)) / n as f64;
        let mut blocks = Vec::new();
        for j in 1..n {
            let (d0, d1) = ((j - 1) as f64 * tread, j as f64 * tread);
            let q = [
                c - across * hw + d * d1,
                c + across * hw + d * d1,
                c + across * hw + d * d0,
                c - across * hw + d * d0,
            ];
            let q = if face::area2(&q) < 0.0 {
                [q[3], q[2], q[1], q[0]]
            } else {
                q
            };
            if !inside(&q) {
                return Ok(None);
            }
            let bottom = at_d(d1).min(at_d(d0)) - depth;
            let t = top - j as f64 * h.max(0.0);
            // Each open side a rail where it stands above the fall.
            let rails = sides
                .iter()
                .filter(|_| t - (bottom + depth) > FALL)
                .map(|&sg| {
                    let edge = c + across * (hw * sg);
                    (edge + d * d0, edge + d * d1, -across * sg)
                })
                .collect();
            blocks.push(Step {
                q,
                top: t,
                bottom,
                rails,
            });
        }
        Ok(Some(blocks))
    };
    let rise = floor - low(foot + out_n * tread, e, half);
    if rise <= s.riser * 0.25 {
        return Ok(());
    }
    if let Some(blocks) = run(foot, out_n, e, half, floor, &[-1.0, 1.0])? {
        for st in blocks {
            st.lay(acc);
        }
        return Ok(());
    }
    // A landing at the door, then down along the wall: both as wide,
    // clear between the wall and their cheek wall, as the steps straight
    // out are (`2 * half`), so what can walk those can walk these.
    let deep = 2.0 * half + CHEEK;
    let land = [
        foot - e * half,
        foot + e * half,
        foot + e * half + out_n * deep,
        foot - e * half + out_n * deep,
    ];
    let land = if face::area2(&land) < 0.0 {
        [land[3], land[2], land[1], land[0]]
    } else {
        land
    };
    if inside(&land) {
        let mid = foot + out_n * (deep / 2.0);
        for d in [e, -e] {
            if let Some(blocks) = run(mid + d * half, d, out_n, deep / 2.0, floor, &[1.0])? {
                let ground = land
                    .iter()
                    .map(|q| g.sample(q.x, -q.y))
                    .fold(f64::INFINITY, f64::min);
                // The landing's open sides: its outer edge and the end
                // away from the run.
                let (o0, o1) = (foot + out_n * deep, foot - d * half + out_n * deep);
                let rails = if floor - ground > FALL {
                    vec![(o0 + d * half, o1, -out_n), (o1, foot - d * half, d)]
                } else {
                    Vec::new()
                };
                Step {
                    q: land,
                    top: floor,
                    bottom: ground - depth,
                    rails,
                }
                .lay(acc);
                for st in blocks {
                    st.lay(acc);
                }
                return Ok(());
            }
        }
    }
    Err(format!(
        "the steps down {rise:.2} m from a door leave the plot, straight out or along the wall from a landing {deep:.2} m deep"
    ))
}

/// A storey's partition walls along its plan's cuts, `t` thick, with
/// their doors; walls end at the face of any earlier wall they meet.
fn partitions(
    acc: &mut Acc,
    p: &rooms::Plan,
    t: f64,
    door: &Opening,
    l: &Laid,
    k: u32,
    out: &mut Built,
) -> Result<(), String> {
    for (ci, cut) in p.cuts.iter().enumerate() {
        let along = (cut.b - cut.a).normalize();
        let len = cut.a.distance(cut.b);
        let on_earlier = |q: DVec2| {
            p.cuts[..ci].iter().any(|c| {
                (q.dot(c.g) - c.c).abs() <= 1e-6
                    && (q - c.a).dot(c.b - c.a) >= -1e-9
                    && (q - c.b).dot(c.a - c.b) >= -1e-9
            })
        };
        let s0 = if on_earlier(cut.a) { t / 2.0 } else { 0.0 };
        let s1 = len - if on_earlier(cut.b) { t / 2.0 } else { 0.0 };
        let mut holes = Vec::new();
        for d in p.doors.iter().filter(|d| d.cut == ci) {
            let h = [
                d.at - door.width / 2.0,
                d.at + door.width / 2.0,
                l.floor,
                l.floor + door.height.min(l.ceiling - l.floor),
            ];
            holes.push(h);
            let mid = cut.a + along * d.at;
            out.pieces.push(Piece {
                kind: door.kind,
                position: at(mid, l.floor),
                yaw: yaw(cut.g),
                width: door.width,
                height: door.height,
                storey: k,
            });
            // Reveals through the partition, and its dressing: a leaf
            // swings toward the room +z faces.
            let face = cut.a - along.perp() * (t / 2.0);
            reveals(acc, face, along, t, h, true);
            let leaf = match &door.dressing {
                Some(dr) => trim::dress(acc, face, along, t, h, true, dr)
                    .map_err(|e| format!("storey {k}: an inner door: {e}"))?,
                None => None,
            };
            let z = -along.perp();
            let [lo, hi] = [d.rooms[0] as u32, d.rooms[1] as u32];
            out.doors.push(Door {
                storey: k,
                rooms: if z.dot(cut.g) > 0.0 {
                    [lo, hi]
                } else {
                    [hi, lo]
                },
                position: at(mid, l.floor),
                width: door.width,
                leaf: leaf.map(|lf| Leaf::of(lf, yaw(z))),
            });
        }
        for sgn in [-1.0, 1.0] {
            let n = cut.g * sgn;
            acc.panel(
                "interior",
                at(cut.a + n * (t / 2.0), 0.0),
                dir(along),
                dir(n),
                [s0, s1],
                [l.floor, l.ceiling],
                &holes,
                [0.0, acc.datum],
                SOLID,
            );
        }
    }
    Ok(())
}
