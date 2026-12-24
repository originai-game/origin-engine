//! Unsplit finite-volume Saint-Venant flow on square cells, which may differ
//! in size: water passes through each edge two of them share. Hydrostatic
//! reconstruction (Audusse et al., 2004) balances pressure against the bed
//! slope, including at the edge of a lake. Each cell's velocity runs on to
//! its edges along a slope no steeper than its neighbours ask for: taken as
//! the same all through, the cells held a river back harder than its bed.
//!
//! A cell takes as many steps in one of the grid's as its own waves cross it
//! in. Most take one, however small the few are that lie round a rock. What
//! passes between one of each is what the smaller steps add up to, so none
//! is lost.
//!
//! The bed holds the water back by `drag · u²`, a square law of its speed
//! (Chézy): what a slope `S` keeps moving at `u` in a depth `h` has
//! `drag = g S h / u²`.

use og_core::glam::Vec2;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    /// Bed elevation (m).
    pub bed: f32,
    /// Water column (m).
    pub depth: f32,
    /// Depth times velocity in increasing column and row directions (m²/s).
    pub momentum: Vec2,
}

const DRY: f32 = 1e-6;

/// How much of a cell its fastest wave may cross in a step.
const CROSSED: f32 = 0.24;

/// A change of a cell in one substep too small to be made (m and m²/s): a
/// few roundings of a river a metre deep, which never otherwise ended.
const STILL: f32 = 2e-7;

impl Cell {
    pub fn velocity(self) -> Vec2 {
        if self.depth > DRY {
            self.momentum / self.depth
        } else {
            Vec2::ZERO
        }
    }
}

/// What is under a cell and does not change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bed {
    /// How much of the cell holds water (m²).
    pub area: f32,
    /// The middle of that part.
    pub middle: Vec2,
    /// How wide that part is to water along x and along y (m).
    pub span: Vec2,
    /// How it holds the water back, over the square of the water's speed.
    pub drag: f32,
    /// The water that comes in over it (m/s).
    pub gain: f32,
}

/// An edge water passes through, from the cell on its low side to the one on
/// its high side along x (or y). What no face opens is bank.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub low: u32,
    pub high: u32,
    pub along_y: bool,
    /// How much of it is open (m).
    pub length: f32,
    /// The mean height of the bed under what is open, None where it steps
    /// between the two cells' own.
    pub bed: Option<f32>,
    /// Where it lies along the axis it faces.
    pub at: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    /// Edit the fluid cells in place without resizing.
    pub cells: Vec<Cell>,
    beds: Arc<[Bed]>,
    faces: Arc<[Face]>,
    kinds: Vec<Kind>,
    /// All of them.
    whole: Arc<Pace>,
    ways: Arc<[Way]>,
    /// From the middle of each face's cells to it, along the axis it faces.
    reaches: Arc<[[f32; 2]]>,
    /// The bank along each cell, out of the water and as long as it is: what
    /// the cell's open edges leave of a closed outline.
    banks: Arc<[Vec2]>,
    /// How much of each cell lies between banks that face each other along x
    /// and along y (m). They cancel in `banks`.
    between: Arc<[Vec2]>,
    /// The edges of each cell over its area (1/m).
    narrow: Arc<[f32]>,
    /// Integrated outlet volume per transverse strip, reset every step.
    pub(super) escaped: Vec<f32>,
    /// What each cell's depth has yet to be given (m): less than moves it, or
    /// than its depth can hold beside what is in it. Water that comes slowly
    /// comes all the same.
    pub(super) owed: Vec<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Fluid,
    Wall,
    Reservoir,
    Outfall(u16),
    /// Too small for a cell of its own: one with the cell of this index.
    Part(u32),
}

/// What passes through a face, as the kinds of its cells have it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Shut,
    Open,
    /// Into the fall its low or its high cell drains to.
    Low,
    High,
}

/// The edges worked out side by side: as many as wide registers hold.
const WIDTH: usize = 8;

/// Per-face flux in the solver, integrated over face length and time at an outfall.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Transfer {
    pub volume: f32,
    pub momentum: Vec2,
}

#[derive(Clone, Copy, Default)]
struct Change {
    depth: f32,
    momentum: Vec2,
}

#[derive(Default)]
struct Work {
    velocity: Vec<Vec2>,
    /// How a cell's velocity changes along x and y to its neighbours, each
    /// time the length of the edge between: x and y to the low side, then to
    /// the high. And the lengths they are over (m).
    changing: Vec<[([f32; 4], [f32; 2]); 2]>,
    /// The gentler of the two sides' changes per metre, along x and y.
    slopes: Vec<[Vec2; 2]>,
    /// What each cell has yet to be given (m³ and m⁴/s).
    changes: Vec<Change>,
}

/// Cells that step together, and the edges that are worked out as they do.
#[derive(Clone, Debug, Default, PartialEq)]
struct Pace {
    cells: Vec<u32>,
    faces: Vec<u32>,
}

impl Grid {
    /// A dry cell over each of `beds`, joined at `faces`.
    pub fn new(beds: Vec<Bed>, faces: Vec<Face>) -> Self {
        assert!(beds.iter().all(|b| b.area.is_finite() && b.area >= 0.0));
        let mut grid = Self {
            cells: vec![Cell::default(); beds.len()],
            kinds: vec![Kind::Fluid; beds.len()],
            owed: vec![0.0; beds.len()],
            beds: beds.into(),
            faces: faces.into(),
            whole: Arc::default(),
            ways: Arc::default(),
            reaches: Arc::default(),
            banks: Arc::default(),
            between: Arc::default(),
            narrow: Arc::default(),
            escaped: Vec::new(),
        };
        grid.face_banks();
        grid
    }

    /// Replace columns with slip walls, removing their water.
    pub fn set_walls(&mut self, walls: impl IntoIterator<Item = usize>) {
        for index in walls {
            self.kinds[index] = Kind::Wall;
            self.cells[index].depth = 0.0;
            self.cells[index].momentum = Vec2::ZERO;
        }
        self.face_banks();
    }

    /// Exchange water with neighbours but hold this cell's prescribed
    /// depth and momentum fixed throughout every substep.
    pub fn set_reservoirs(&mut self, cells: impl IntoIterator<Item = usize>) {
        for index in cells {
            self.kinds[index] = Kind::Reservoir;
        }
        self.face_banks();
    }

    /// Drain each cell given into its strip.
    pub fn set_outfalls(&mut self, cells: impl IntoIterator<Item = (usize, usize)>) {
        for (index, strip) in cells {
            let strip = u16::try_from(strip).expect("strip within channel grid");
            self.kinds[index] = Kind::Outfall(strip);
        }
        self.face_banks();
    }

    pub fn set_fluid(&mut self, cells: impl IntoIterator<Item = usize>) {
        for index in cells {
            self.kinds[index] = Kind::Fluid;
        }
        self.face_banks();
    }

    /// Give each cell that holds less than half of what its square would to
    /// the neighbour it opens widest on: a step as short as it asks for would
    /// hold up the whole river.
    pub(super) fn gather(&mut self, whole: impl Fn(usize) -> f32) {
        let count = self.cells.len();
        let mut widest = vec![(0.0f32, u32::MAX); count];
        let better = |i: usize, j: usize| {
            self.kinds[i] == Kind::Fluid
                && self.kinds[j] == Kind::Fluid
                && self.beds[i].area < 0.5 * whole(i)
                && (self.beds[j].area, j) > (self.beds[i].area, i)
        };
        for face in &*self.faces {
            for (i, j) in [(face.low, face.high), (face.high, face.low)] {
                if better(i as usize, j as usize) && face.length > widest[i as usize].0 {
                    widest[i as usize] = (face.length, j);
                }
            }
        }
        let root = |mut i: usize| {
            while widest[i].1 != u32::MAX {
                i = widest[i].1 as usize;
            }
            i
        };
        let mut beds = self.beds.to_vec();
        for i in 0..count {
            let j = root(i);
            if i == j {
                continue;
            }
            let (a, b) = (self.beds[i].area, beds[j].area);
            let (small, large) = (self.cells[i], self.cells[j]);
            let share = a / (a + b);
            let mix = |x: f32, y: f32| x + (y - x) * share;
            self.cells[j] = Cell {
                bed: mix(large.bed, small.bed),
                depth: mix(large.depth, small.depth),
                momentum: large.momentum.lerp(small.momentum, share),
            };
            beds[j].middle = beds[j].middle.lerp(self.beds[i].middle, share);
            beds[j].area += a;
            beds[j].span += self.beds[i].span;
            beds[i].area = 0.0;
            self.kinds[i] = Kind::Part(j as u32);
        }
        // Side by side across an edge, two parts are no wider for it.
        for face in &*self.faces {
            let j = root(face.low as usize);
            if j == root(face.high as usize) {
                beds[j].span[usize::from(face.along_y)] -= face.length;
            }
        }
        self.faces = self
            .faces
            .iter()
            .map(|f| Face {
                low: root(f.low as usize) as u32,
                high: root(f.high as usize) as u32,
                ..*f
            })
            .filter(|f| f.low != f.high)
            .collect();
        self.beds = beds.into();
        self.share();
        self.face_banks();
    }

    /// The cells that are parts of others read as those do.
    fn share(&mut self) {
        for i in 0..self.cells.len() {
            if let Kind::Part(j) = self.kinds[i] {
                self.cells[i] = self.cells[j as usize];
            }
        }
    }

    /// Add `depth` to cell `i`.
    pub(super) fn give(&mut self, i: usize, depth: f32) {
        let owed = self.owed[i] + depth;
        let cell = &mut self.cells[i];
        let was = cell.depth;
        cell.depth = (was + owed).max(0.0);
        self.owed[i] = owed - (cell.depth - was);
    }

    /// The cell that holds the water of cell `i`.
    pub(super) fn owner(&self, i: usize) -> usize {
        match self.kinds.get(i) {
            Some(Kind::Part(j)) => *j as usize,
            _ => i,
        }
    }

    /// How much of cell `i` holds water of its own (m²).
    pub(super) fn area(&self, i: usize) -> f32 {
        self.beds[i].area
    }

    /// The power the bed takes from the water of cell `i`, over its density
    /// (m⁵/s³).
    pub(super) fn lost(&self, i: usize) -> f32 {
        let speed = self.cells[i].velocity().length();
        self.beds[i].drag * self.beds[i].area * speed * speed * speed
    }

    /// The middle of what of cell `i` holds water.
    pub(super) fn middle(&self, i: usize) -> Vec2 {
        self.beds[i].middle
    }

    pub(super) fn is_outfall(&self, i: usize) -> bool {
        matches!(self.kinds.get(i), Some(Kind::Outfall(_)))
    }

    pub(super) fn is_wall(&self, i: usize) -> bool {
        self.kinds.get(i) == Some(&Kind::Wall)
    }

    pub(super) fn accepts_impulse(&self, i: usize) -> bool {
        self.kinds.get(i) == Some(&Kind::Fluid) && self.cells[i].depth > DRY
    }

    /// Advance in seconds. Bound the work for extreme inputs rather than
    /// taking an unstable last step if the CFL budget runs out. Also whether
    /// any water moved: where none did, none will until something else does.
    pub fn step(&mut self, dt: f32, gravity: f32) -> (Transfer, bool) {
        let mut out = Transfer::default();
        self.escaped.fill(0.0);
        if !(dt > 0.0 && dt.is_finite() && gravity.is_finite()) {
            return (out, false);
        }
        let g = gravity.max(0.0);
        let mut work = Work::default();
        self.steepen(&self.whole, &mut work);
        // How often the fastest wave crosses a cell in a second.
        let rate = |grid: &Self, work: &Work, i: usize| {
            let speed = work.velocity[i].abs().max_element() + (g * grid.cells[i].depth).sqrt();
            0.25 * speed * grid.narrow[i]
        };
        let rates: Vec<f32> = (0..self.cells.len())
            .map(|i| rate(self, &work, i))
            .collect();
        let most = rates.iter().copied().fold(0.0, f32::max);
        if most == 0.0 || !most.is_finite() {
            return (out, false);
        }
        let paces;
        let (slow, fast) = if most * dt > CROSSED {
            paces = self.paces(|i| rates[i] * dt > CROSSED);
            (&paces[0], &paces[1])
        } else {
            (&*self.whole.clone(), &Pace::default())
        };
        work.changes.resize(self.cells.len(), Change::default());
        self.pass(slow, g, dt, &mut work, &mut out);
        let mut moved = false;
        let mut remaining = dt;
        for _ in 0..64 {
            if remaining < dt {
                self.steepen(fast, &mut work);
            }
            let most = (fast.cells.iter())
                .map(|&i| rate(self, &work, i as usize))
                .fold(0.0, f32::max);
            if most == 0.0 || !most.is_finite() {
                break;
            }
            // Each of four sides exports at most speed * depth. Recompute
            // the bound after each update, keeping even a wet front positive.
            let sub_dt = remaining.min(CROSSED / most);
            self.pass(fast, g, sub_dt, &mut work, &mut out);
            moved |= self.settle(fast, sub_dt, &mut work);
            remaining -= sub_dt;
            if remaining <= 0.0 {
                break;
            }
        }
        moved |= self.settle(slow, dt, &mut work);
        self.share();
        (out, moved)
    }

    /// The cells that take one step, and those that take more, with the ones
    /// beside them: `fast` says which do of themselves.
    fn paces(&self, fast: impl Fn(usize) -> bool) -> [Pace; 2] {
        let mut quick: Vec<bool> = (0..self.cells.len()).map(&fast).collect();
        for face in &*self.faces {
            let (low, high) = (face.low as usize, face.high as usize);
            if fast(low) || fast(high) {
                quick[low] = true;
                quick[high] = true;
            }
        }
        let mut paces = [Pace::default(), Pace::default()];
        for (i, quick) in quick.iter().enumerate() {
            paces[usize::from(*quick)].cells.push(i as u32);
        }
        for (k, face) in self.faces.iter().enumerate() {
            let quick = quick[face.low as usize] || quick[face.high as usize];
            paces[usize::from(quick)].faces.push(k as u32);
        }
        paces
    }

    /// Give the cells of `pace` what `pass` found for them. Whether any
    /// water moved.
    fn settle(&mut self, pace: &Pace, dt: f32, work: &mut Work) -> bool {
        let mut moved = false;
        for &i in &pace.cells {
            let i = i as usize;
            let change = std::mem::take(&mut work.changes[i]);
            if self.kinds[i] != Kind::Fluid {
                continue;
            }
            let Bed {
                area, drag, gain, ..
            } = self.beds[i];
            let cell = &mut self.cells[i];
            moved |= gain > 0.0;
            let owed = self.owed[i] + change.depth / area + dt * gain;
            let depth = (cell.depth + owed).max(0.0);
            let mut momentum = cell.momentum + change.momentum / area;
            if depth <= DRY {
                momentum = Vec2::ZERO;
            } else {
                // Implicit in the momentum: it slows the water, never
                // turns it round.
                momentum /= 1.0 + dt * drag * momentum.length() / (depth * depth);
            }
            if (depth - cell.depth).abs() > STILL
                || (momentum - cell.momentum).abs().max_element() > STILL
            {
                moved = true;
                self.owed[i] = owed - (depth - cell.depth);
                cell.depth = depth;
                cell.momentum = momentum;
            } else {
                self.owed[i] = owed;
            }
        }
        moved
    }

    /// The force on each cell's water but its bed's drag, over the water's
    /// density (m⁴/s²).
    pub fn pull(&self, gravity: f32) -> Vec<Vec2> {
        let whole = &self.whole;
        let mut work = Work::default();
        self.steepen(whole, &mut work);
        work.changes.resize(self.cells.len(), Change::default());
        self.clone()
            .pass(whole, gravity, 1.0, &mut work, &mut Transfer::default());
        work.changes.iter().map(|c| c.momentum).collect()
    }

    pub fn set_drag(&mut self, drag: impl Fn(usize) -> f32) {
        for (i, bed) in Arc::make_mut(&mut self.beds).iter_mut().enumerate() {
            bed.drag = drag(i);
        }
    }

    /// What passes through the edges of `pace` in `dt`, put with what each
    /// cell has yet to be given.
    fn pass(&mut self, pace: &Pace, g: f32, dt: f32, work: &mut Work, out: &mut Transfer) {
        for faces in pace.faces.chunks(WIDTH) {
            let through = self.edges(faces, work).across(g);
            let changes = &mut work.changes;
            for (k, &f) in faces.iter().enumerate() {
                let face = &self.faces[f as usize];
                let (i, j) = (face.low as usize, face.high as usize);
                let (outfall, from, n) = match self.ways[f as usize] {
                    Way::Shut => continue,
                    Way::Open => {
                        let [low, high] = [&through.low, &through.high]
                            .map(|side| dt * Vec2::new(side[0].0[k], side[1].0[k]));
                        let depth = dt * through.depth.0[k];
                        changes[i].depth -= depth;
                        changes[j].depth += depth;
                        changes[i].momentum -= low;
                        changes[j].momentum += high;
                        continue;
                    }
                    Way::Low => (i, j, -1.0),
                    Way::High => (j, i, 1.0),
                };
                if let Kind::Outfall(strip) = self.kinds[outfall] {
                    let n = n * if face.along_y { Vec2::Y } else { Vec2::X };
                    self.escaped[usize::from(strip)] += out.drain(
                        self.cells[from],
                        self.cells[outfall].bed,
                        n,
                        &mut changes[from],
                        face.length,
                        (dt, g),
                    );
                }
            }
        }
        for &i in &pace.cells {
            let i = i as usize;
            if self.kinds[i] != Kind::Fluid {
                continue;
            }
            let (cell, change) = (self.cells[i], &mut work.changes[i]);
            if self.banks[i] != Vec2::ZERO {
                change.momentum -= dt * reflection(cell, self.banks[i], g);
            }
            let between = self.between[i];
            for bank in [Vec2::new(between.x, 0.0), Vec2::new(0.0, between.y)] {
                if bank != Vec2::ZERO {
                    change.momentum -=
                        dt * (reflection(cell, bank, g) + reflection(cell, -bank, g));
                }
            }
        }
    }

    /// The edges of index `faces` and the water either side.
    #[inline(always)]
    fn edges(&self, faces: &[u32], work: &Work) -> Edges {
        let mut edges = Edges::NONE;
        for (k, &f) in faces.iter().enumerate() {
            let face = &self.faces[f as usize];
            let (i, j) = (face.low as usize, face.high as usize);
            let (low, high) = (self.cells[i], self.cells[j]);
            let axis = usize::from(face.along_y);
            let [to_low, to_high] = self.reaches[f as usize];
            let vl = work.velocity[i] + work.slopes[i][axis] * to_low;
            let vr = work.velocity[j] + work.slopes[j][axis] * to_high;
            edges.normal[axis].0[k] = 1.0;
            edges.length.0[k] = face.length;
            edges.sill.0[k] = face.bed.unwrap_or_else(|| low.bed.max(high.bed));
            edges.bed[0].0[k] = low.bed;
            edges.bed[1].0[k] = high.bed;
            edges.depth[0].0[k] = low.depth;
            edges.depth[1].0[k] = high.depth;
            edges.velocity[0][0].0[k] = vl.x;
            edges.velocity[0][1].0[k] = vl.y;
            edges.velocity[1][0].0[k] = vr.x;
            edges.velocity[1][1].0[k] = vr.y;
        }
        edges
    }

    /// Find the bank along each cell, once its kinds are set. A cell's open
    /// edges and its bank close about it, so still water pushes it nowhere
    /// whatever way the bank runs.
    fn face_banks(&mut self) {
        let mut banks = vec![Vec2::ZERO; self.cells.len()];
        let mut round = vec![0.0f32; self.cells.len()];
        // What is open along x and y, to the low side and the high.
        let mut open = vec![[Vec2::ZERO; 2]; self.cells.len()];
        for face in &*self.faces {
            let n = face.length * if face.along_y { Vec2::Y } else { Vec2::X };
            let wall = |i: u32| self.kinds.get(i as usize).is_none_or(|k| *k == Kind::Wall);
            if wall(face.low) || wall(face.high) {
                continue;
            }
            for (i, way) in [(face.low as usize, 1.0), (face.high as usize, -1.0)] {
                banks[i] -= way * n;
                round[i] += face.length;
                open[i][usize::from(way > 0.0)][usize::from(face.along_y)] += face.length;
            }
        }
        let between: Vec<Vec2> = self
            .beds
            .iter()
            .zip(&open)
            .map(|(bed, [low, high])| (bed.span - low.max(*high)).max(Vec2::ZERO))
            .collect();
        for (round, between) in round.iter_mut().zip(&between) {
            *round += 2.0 * between.element_sum();
        }
        for ((bank, round), bed) in banks.iter_mut().zip(&mut round).zip(&*self.beds) {
            if bank.length_squared() < 1e-8 * bed.area {
                *bank = Vec2::ZERO;
            }
            *round = if bed.area > 0.0 {
                (*round + bank.length()) / bed.area
            } else {
                0.0
            };
        }
        // A held cell is as wide as those it hands its water to.
        let mut narrow = round.clone();
        for (i, kind) in self.kinds.iter().enumerate() {
            if *kind != Kind::Fluid {
                narrow[i] = 0.0;
            }
        }
        for face in &*self.faces {
            for (i, j) in [(face.low, face.high), (face.high, face.low)] {
                let (i, j) = (i as usize, j as usize);
                if self.kinds.get(i) == Some(&Kind::Reservoir)
                    && self.kinds.get(j) == Some(&Kind::Fluid)
                {
                    narrow[i] = narrow[i].max(round[j]);
                }
            }
        }
        self.whole = Arc::new(Pace {
            cells: (0..self.cells.len() as u32).collect(),
            faces: (0..self.faces.len() as u32).collect(),
        });
        self.ways = self
            .faces
            .iter()
            .map(
                |face| match [face.low, face.high].map(|i| self.kinds[i as usize]) {
                    [Kind::Outfall(_), Kind::Fluid] => Way::Low,
                    [Kind::Fluid, Kind::Outfall(_)] => Way::High,
                    [Kind::Wall | Kind::Outfall(_), _] | [_, Kind::Wall | Kind::Outfall(_)] => {
                        Way::Shut
                    }
                    _ => Way::Open,
                },
            )
            .collect();
        self.reaches = self
            .faces
            .iter()
            .map(|face| {
                [face.low, face.high]
                    .map(|i| face.at - self.beds[i as usize].middle[usize::from(face.along_y)])
            })
            .collect();
        self.banks = banks.into();
        self.between = between.into();
        self.narrow = narrow.into();
    }

    /// Find the velocity of the cells of `pace` and how it changes across
    /// them. The others are as they were found last.
    fn steepen(&self, pace: &Pace, work: &mut Work) {
        let Work {
            velocity,
            changing,
            slopes,
            ..
        } = work;
        velocity.resize(self.cells.len(), Vec2::ZERO);
        changing.resize(self.cells.len(), Default::default());
        slopes.resize(self.cells.len(), Default::default());
        for &i in &pace.cells {
            velocity[i as usize] = self.cells[i as usize].velocity();
            changing[i as usize] = Default::default();
        }
        for faces in pace.faces.chunks(WIDTH) {
            // The run between the middles, the change over it, x and y.
            let mut run = [0.0f32; WIDTH];
            let mut change = [[0.0f32; WIDTH]; 2];
            let mut length = [0.0f32; WIDTH];
            for (k, &f) in faces.iter().enumerate() {
                let face = &self.faces[f as usize];
                let [to_low, to_high] = self.reaches[f as usize];
                let over = velocity[face.high as usize] - velocity[face.low as usize];
                run[k] = to_low - to_high;
                change[0][k] = over.x;
                change[1][k] = over.y;
                length[k] = face.length;
            }
            for change in &mut change {
                for k in 0..WIDTH {
                    change[k] = change[k] / run[k] * length[k];
                }
            }
            for (k, &f) in faces.iter().enumerate() {
                let face = &self.faces[f as usize];
                let (i, j) = (face.low as usize, face.high as usize);
                if self.ways[f as usize] != Way::Open
                    || run[k] <= 0.0
                    || self.cells[i].depth <= DRY
                    || self.cells[j].depth <= DRY
                {
                    continue;
                }
                let axis = usize::from(face.along_y);
                let (sum, open) = &mut changing[i][axis];
                sum[2] += change[0][k];
                sum[3] += change[1][k];
                open[1] += length[k];
                let (sum, open) = &mut changing[j][axis];
                sum[0] += change[0][k];
                sum[1] += change[1][k];
                open[0] += length[k];
            }
        }
        for &i in &pace.cells {
            slopes[i as usize] = changing[i as usize].map(|(sum, open)| {
                let open = open.map(|o| o.max(1e-6));
                let slope = [
                    sum[0] / open[0],
                    sum[1] / open[0],
                    sum[2] / open[1],
                    sum[3] / open[1],
                ];
                Vec2::new(gentler(slope[0], slope[2]), gentler(slope[1], slope[3]))
            });
        }
    }
}

/// The gentler of two slopes of one sign, none between two that differ:
/// along it to a cell's edge a value stays between its neighbours'.
fn gentler(a: f32, b: f32) -> f32 {
    if a * b <= 0.0 {
        0.0
    } else if a.abs() < b.abs() {
        a
    } else {
        b
    }
}

impl Transfer {
    // A free overfall: nothing downstream holds the water back, so what comes
    // slower than its own waves goes over critical, at two thirds of its head
    // over the lip (Chow 1959, §3-3), which stands at `bed`. What comes
    // faster leaves as it is. Omit the cell's own static pressure as in
    // across().
    fn drain(
        &mut self,
        cell: Cell,
        bed: f32,
        n: Vec2,
        change: &mut Change,
        length: f32,
        (dt, g): (f32, f32),
    ) -> f32 {
        let velocity = cell.velocity();
        let out = velocity.dot(n);
        let over = (cell.depth + (cell.bed - bed).min(0.0)).max(0.0);
        let (mut q, mut leaving, mut pull) = (over * out, out, 0.0);
        if g > 0.0 && out < (g * over).sqrt() {
            let down = out.max(0.0);
            let depth = (2.0 * over + down * down / g) / 3.0;
            leaving = (g * depth).sqrt();
            q = depth * leaving;
            pull = 0.5 * g * (over * over - depth * depth);
        }
        let momentum = q * (velocity + n * (leaving - out));
        let area_time = length * dt;
        change.depth -= area_time * q;
        change.momentum += area_time * (n * pull - momentum);
        self.volume += q * area_time;
        self.momentum += momentum * area_time;
        q * area_time
    }
}

// Rusanov flux against a ghost with reversed velocity across the bank. Mass and
// tangential flux vanish; omit the cell's own static pressure as in across().
fn reflection(cell: Cell, bank: Vec2, g: f32) -> Vec2 {
    let length = bank.length();
    let u = cell.velocity().dot(bank) / length;
    let speed = u.abs() + (g * cell.depth).sqrt();
    bank * (cell.depth * u * (u + speed))
}

/// A number for each of [`WIDTH`] edges. Every operation runs over all of
/// them on its own, which is what the compiler gives to wide registers.
#[derive(Clone, Copy)]
struct Wide([f32; WIDTH]);

impl Wide {
    const ZERO: Self = Self([0.0; WIDTH]);

    #[inline(always)]
    fn with(self, other: Self, f: impl Fn(f32, f32) -> f32) -> Self {
        Self(std::array::from_fn(|k| f(self.0[k], other.0[k])))
    }

    #[inline(always)]
    fn map(self, f: impl Fn(f32) -> f32) -> Self {
        Self(self.0.map(f))
    }

    #[inline(always)]
    fn max(self, other: Self) -> Self {
        self.with(other, |a, b| if a > b { a } else { b })
    }

    /// All ones where it is above `other`.
    #[inline(always)]
    fn above(self, other: Self) -> [u32; WIDTH] {
        std::array::from_fn(|k| u32::from(self.0[k] > other.0[k]).wrapping_neg())
    }

    #[inline(always)]
    fn pick(mask: [u32; WIDTH], a: Self, b: Self) -> Self {
        Self(std::array::from_fn(|k| {
            f32::from_bits((a.0[k].to_bits() & mask[k]) | (b.0[k].to_bits() & !mask[k]))
        }))
    }
}

macro_rules! widely {
    ($($name:ident $call:ident $op:tt),*) => {$(
        impl std::ops::$name for Wide {
            type Output = Self;
            #[inline(always)]
            fn $call(self, other: Self) -> Self {
                self.with(other, |a, b| a $op b)
            }
        }
    )*};
}
widely!(Add add +, Sub sub -, Mul mul *, Div div /);

impl std::ops::Mul<Wide> for f32 {
    type Output = Wide;
    #[inline(always)]
    fn mul(self, wide: Wide) -> Wide {
        wide.map(|x| self * x)
    }
}

/// [`WIDTH`] edges and the water either side of each, the low side's first.
struct Edges {
    /// 1 along the axis each faces, x or y, 0 along the other.
    normal: [Wide; 2],
    length: Wide,
    /// The bed it passes over.
    sill: Wide,
    bed: [Wide; 2],
    depth: [Wide; 2],
    /// At the edge, along x and y.
    velocity: [[Wide; 2]; 2],
}

/// What passes through [`Edges`]: water to the high side, and the momentum
/// the low side loses and the high gains by it and by the pressure there.
struct Through {
    depth: Wide,
    low: [Wide; 2],
    high: [Wide; 2],
}

impl Edges {
    const NONE: Self = Self {
        normal: [Wide::ZERO; 2],
        length: Wide::ZERO,
        sill: Wide::ZERO,
        bed: [Wide::ZERO; 2],
        depth: [Wide::ZERO; 2],
        velocity: [[Wide::ZERO; 2]; 2],
    };

    fn across(&self, g: f32) -> Through {
        let over = |side: usize| {
            let left = (self.depth[side] - (self.sill - self.bed[side])).max(Wide::ZERO);
            Wide::pick(self.depth[side].above(Wide([DRY; WIDTH])), left, Wide::ZERO)
        };
        let (hl, hr) = (over(0), over(1));
        let [vl, vr] = self.velocity;
        let n = self.normal;
        let ul = vl[0] * n[0] + vl[1] * n[1];
        let ur = vr[0] * n[0] + vr[1] * n[1];
        let wave = |u: Wide, h: Wide| u.map(f32::abs) + (g * h).map(f32::sqrt);
        let speed = wave(ul, hl).max(wave(ur, hr));
        // The momentum along the edge goes with the water through it (the
        // contact wave of Toro's HLLC). Spread as fast as a wave runs, a
        // river's banks held back its middle many times harder than its bed
        // does.
        let depth = 0.5 * (hl * ul + hr * ur - speed * (hr - hl));
        // Over an edge deeper than the cell is, no more leaves than it holds.
        let up = depth.above(Wide::ZERO);
        let held = 2.0 * Wide::pick(up, self.depth[0], self.depth[1]);
        let edge = Wide::pick(up, hl, hr);
        let kept = Wide::pick(edge.above(held), held / edge, Wide([1.0; WIDTH]));
        let depth = depth * kept;
        let through = 0.5 * (hl * ul * ul + hr * ur * ur - speed * (hr * ur - hl * ul)) * kept;
        // Hydrostatic source correction adds p(original) - p(reconstructed)
        // on each side. The original pressures cancel on opposite faces of a
        // cell, leaving half the reconstructed pressure jump pushing both
        // cells.
        let pressure = (0.25 * g) * (hr - hl) * (hr + hl);
        let [low, high] = [1.0, -1.0].map(|way: f32| {
            [0, 1].map(|axis| {
                let n = n[axis];
                let along = Wide::pick(up, vl[axis] - n * ul, vr[axis] - n * ur);
                self.length * (n * through + along * depth + way * (n * pressure))
            })
        });
        Through {
            depth: self.length * depth,
            low,
            high,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Row by row, `spacing` apart.
    fn lattice(columns: usize, rows: usize, spacing: f32) -> Grid {
        let mut faces = Vec::new();
        for i in 0..columns * rows {
            let (x, y) = (i % columns, i / columns);
            let mut join = |low: usize, high: usize, along_y| {
                faces.push(Face {
                    low: low as u32,
                    high: high as u32,
                    along_y,
                    length: spacing,
                    bed: None,
                    at: spacing
                        * (if along_y {
                            low / columns
                        } else {
                            low % columns
                        } + 1) as f32,
                });
            };
            for (at, stride, count, along_y) in [(x, 1, columns, false), (y, columns, rows, true)] {
                if at + 1 < count {
                    join(i, i + stride, along_y);
                }
            }
        }
        let beds = (0..columns * rows)
            .map(|i| Bed {
                area: spacing * spacing,
                middle: spacing * Vec2::new((i % columns) as f32 + 0.5, (i / columns) as f32 + 0.5),
                span: Vec2::splat(spacing),
                drag: 0.0,
                gain: 0.0,
            })
            .collect();
        Grid::new(beds, faces)
    }

    fn totals(grid: &Grid) -> (f64, Vec2) {
        let area = grid.beds[0].area;
        let mut volume = 0.0;
        let mut momentum = Vec2::ZERO;
        for cell in &grid.cells {
            assert!(cell.depth.is_finite() && cell.depth >= 0.0);
            assert!(cell.momentum.is_finite());
            volume += f64::from(cell.depth * area);
            momentum += cell.momentum * area;
        }
        (volume, momentum)
    }

    #[test]
    fn banks_a_cell_apart_stop_water_between_them() {
        for (columns, rows, across) in [(9, 1, Vec2::Y), (1, 9, Vec2::X)] {
            let mut grid = lattice(columns, rows, 0.5);
            grid.cells.fill(Cell {
                bed: 0.0,
                depth: 1.0,
                momentum: 0.5 * across,
            });
            let (volume, before) = totals(&grid);
            for _ in 0..6 {
                grid.step(0.1, 9.81);
            }
            let (after, momentum) = totals(&grid);
            assert!((after - volume).abs() < 1e-6);
            assert!(momentum.dot(across).abs() < 0.05 * before.dot(across));
        }
    }

    #[test]
    fn outfalls_are_free_overfalls_and_carry_tangential_momentum() {
        // A wave runs 2.71 m/s in it: 4 m/s leaves as it comes. Water at rest
        // leaves at two thirds of its depth over the lip.
        for (index, n) in [(1, -Vec2::Y), (3, -Vec2::X), (5, Vec2::X), (7, Vec2::Y)] {
            for (speed, lip, q, leaving) in [
                (4.0, 0.0, 3.0, 4.0),
                (0.0, 0.0, 0.5 * 4.905f32.sqrt(), 4.905f32.sqrt()),
                (0.0, 0.3, 0.3 * 2.943f32.sqrt(), 2.943f32.sqrt()),
                (0.0, 0.8, 0.0, 0.0),
            ] {
                let mut grid = lattice(3, 3, 2.0);
                grid.cells.fill(Cell {
                    depth: 0.75,
                    momentum: (n * speed + n.perp() * 0.5) * 0.75,
                    bed: 0.0,
                });
                for i in 0..9 {
                    if i != 4 {
                        grid.set_walls([i]);
                    }
                }
                grid.escaped.resize(1, 0.0);
                grid.set_outfalls([(index, 0)]);
                grid.cells[index].bed = lip;
                let (out, _) = grid.step(0.001, 9.81);
                let volume = q * 2.0 * 0.001;
                assert!(
                    (out.volume - volume).abs() < 1e-6,
                    "{} {volume}",
                    out.volume
                );
                let momentum = (n * leaving + n.perp() * 0.5) * volume;
                assert!((out.momentum - momentum).length() < 1e-6);
                assert!((4.0 * grid.cells[4].depth + volume - 3.0).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn prescribed_inlet_and_outlet_sustain_uniform_flow_across_substeps() {
        let mut grid = lattice(7, 1, 0.5);
        for cell in &mut grid.cells {
            cell.depth = 1.0;
            cell.momentum = Vec2::X;
        }
        grid.set_reservoirs([0, 6]);
        let before = grid.clone();
        grid.step(0.5, 9.81);
        assert_eq!(grid, before);
        grid.cells[0].depth = 2.0;
        grid.step(0.1, 9.81);
        assert_eq!(grid.cells[0].depth, 2.0);
        assert_eq!(grid.cells[0].momentum, Vec2::X);
        assert!(grid.cells[1].depth > 1.0);
    }

    #[test]
    fn lake_at_rest_on_a_slope_with_dry_banks() {
        let mut grid = lattice(13, 9, 0.5);
        for (i, c) in grid.cells.iter_mut().enumerate() {
            c.bed = (i % 13 + 2 * (i / 13)) as f32 / 16.0;
            c.depth = (1.0 - c.bed).max(0.0);
        }
        grid.set_walls([30]);
        let before = grid.clone();
        grid.step(1.0, 9.81);
        assert_eq!(grid, before);
    }

    #[test]
    fn off_centre_dam_break_wraps_around_a_wall() {
        let mut grid = lattice(19, 13, 0.25);
        for y in 0..13 {
            if y < 7 {
                for x in 0..5 {
                    grid.cells[y * 19 + x].depth = 1.5;
                }
            }
            if y < 9 {
                grid.set_walls([y * 19 + 6]);
            }
        }
        let (volume, _) = totals(&grid);
        let mut replay = grid.clone();
        for _ in 0..10 {
            grid.step(0.1, 9.81);
            replay.step(0.1, 9.81);
            assert!((totals(&grid).0 - volume).abs() < 1e-5);
        }
        assert_eq!(grid, replay);
        for y in 0..9 {
            assert_eq!(grid.cells[y * 19 + 6], Cell::default());
        }
        assert!(grid.cells[10 * 19 + 8].momentum.x > 0.0);
        assert!(grid.cells[9 * 19 + 4].momentum.y > 0.0);
    }

    /// Deep water that crosses its cells several times in a step runs out
    /// over shallow water that does not: as it would were all of it to take
    /// the smaller steps, and none is lost on the way over.
    #[test]
    fn water_passes_whole_between_cells_that_step_apart() {
        let mut grid = lattice(24, 6, 1.0);
        for (i, cell) in grid.cells.iter_mut().enumerate() {
            cell.depth = if i % 24 < 6 { 2.0 } else { 0.3 };
        }
        let volume = totals(&grid).0;
        let mut small = grid.clone();
        for _ in 0..12 {
            grid.step(0.1, 9.81);
            for _ in 0..5 {
                small.step(0.02, 9.81);
            }
            assert!((totals(&grid).0 - volume).abs() < 2e-5 * volume);
            for (a, b) in grid.cells.iter().zip(&small.cells) {
                assert!((a.depth - b.depth).abs() < 0.05, "{a:?} {b:?}");
            }
        }
        // The front has come past where it was let go.
        assert!(grid.cells[2 * 24 + 9].depth > 0.6);
    }

    #[test]
    fn flat_bed_conserves_both_momentum_components_before_waves_hit_walls() {
        let mut grid = lattice(15, 11, 0.5);
        for cell in &mut grid.cells {
            cell.depth = 1.0;
        }
        grid.cells[5 * 15 + 7].depth = 2.0;
        grid.cells[5 * 15 + 7].momentum = Vec2::new(1.5, -0.5);
        let (volume, momentum) = totals(&grid);
        grid.step(0.08, 9.81);
        let (after, impulse) = totals(&grid);
        assert!((after - volume).abs() < 1e-5);
        assert!((impulse - momentum).length() < 1e-6);
        assert!(grid.cells[5 * 15 + 8].momentum.y < 0.0);
    }
}
