//! A dungeon (`use: "dungeon"`): chambers cut in the rock, one way in, and
//! passages between them. [`plan`] decides which chambers there are, how they
//! hang together and where each lies, on a grid of [`CELL`]s:
//!
//! - one way leads from the entry to the lair, and its last door is locked;
//! - the others branch off before that door, and the key lies in one of them;
//! - a second passage joins two of those, so not every way back is the way
//!   one came.
//!
//! A chamber has at most one door in the middle of each wall. The next one is
//! put at the end of a passage from such a door, so a passage meets its two
//! chambers at their doors alone, and rock is left between all the rest.
//! og-worldgen's `room_graph` lets a passage run along the wall of a chamber
//! it leads to, where two cells of floor would have nothing between them.
use og_core::Rng;

/// Metres across a cell, and so the width of a passage.
pub(super) const CELL: f64 = 2.0;
/// Cells across the rock it is laid out in, before what is left over is cut.
const ROCK: i32 = 96;
/// Layouts tried, a seed each.
const LAYOUTS: u32 = 64;
/// Places tried for a chamber.
const PLACES: u32 = 64;
/// Cells of the stairs down into the entry.
const STAIRS: i32 = 5;
/// The longest a second way between two chambers may be, in cells.
const DETOUR: usize = 16;

/// What a chamber is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Chamber {
    /// Where the stairs from above come down.
    Entry,
    Guardroom,
    Hall,
    Cells,
    Crypt,
    Store,
    Shrine,
    /// Where the way ends, behind the locked door.
    Lair,
}

impl Chamber {
    /// Its sizes in cells, along x and z or turned; each odd, so a door is in
    /// the middle of a wall.
    fn sizes(self) -> &'static [[u32; 2]] {
        match self {
            Chamber::Entry => &[[3, 3], [3, 5]],
            Chamber::Guardroom => &[[3, 5], [5, 5]],
            Chamber::Hall => &[[5, 7], [5, 9]],
            Chamber::Cells => &[[3, 7], [5, 7]],
            Chamber::Crypt => &[[3, 7], [5, 5]],
            Chamber::Store => &[[3, 3], [3, 5]],
            Chamber::Shrine => &[[5, 5]],
            Chamber::Lair => &[[7, 7], [7, 9]],
        }
    }
}

/// A chamber where it lies: its least cell and its size in cells.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Placed {
    pub of: Chamber,
    pub at: [u32; 2],
    pub size: [u32; 2],
    /// The key to the locked door lies here.
    pub key: bool,
}

/// A passage between two chambers: its cells in order, from `a` to `b`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Passage {
    pub a: usize,
    pub b: usize,
    pub cells: Vec<[u32; 2]>,
    pub locked: bool,
}

/// A dungeon's plan.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Plan {
    /// Cells along x and z.
    pub size: [u32; 2],
    /// Row-major along x then z: whether it is floor, or rock.
    pub open: Vec<bool>,
    /// The entry first, then the way through to the lair, then the others.
    pub chambers: Vec<Placed>,
    pub passages: Vec<Passage>,
    /// The cells of the stairs into the entry, the lowest first.
    pub stairs: Vec<[u32; 2]>,
}

/// What hangs together: the chambers, the pairs a passage joins, how many of
/// the chambers are on the way through, and which holds the key.
struct Graph {
    chambers: Vec<Chamber>,
    joins: Vec<(usize, usize)>,
    through: usize,
    key: usize,
}

fn below(rng: &mut Rng, n: usize) -> usize {
    rng.integer(0, n as i64 - 1) as usize
}

fn shuffle<T>(rng: &mut Rng, all: &mut [T]) {
    for i in (1..all.len()).rev() {
        all.swap(i, below(rng, i + 1));
    }
}

/// The chambers of a dungeon of `count`, and what joins them.
fn graph(rng: &mut Rng, count: usize) -> Graph {
    use Chamber::*;
    let through = (count * 5 / 9).clamp(3, count);
    let mut chambers = vec![Entry];
    chambers.extend((1..through - 1).map(|i| match i % 3 {
        1 => Guardroom,
        2 => Hall,
        _ => Shrine,
    }));
    chambers.push(Lair);
    let mut joins: Vec<_> = (1..through).map(|b| (b - 1, b)).collect();
    let mut sides = [Cells, Crypt, Store, Shrine];
    shuffle(rng, &mut sides);
    // They hang on the way before the locked door, or on one another.
    let mut before: Vec<usize> = (1..through - 1).collect();
    for _ in 0..count - through {
        let own = chambers.len();
        let to = before[below(rng, before.len())];
        joins.push((to, own));
        // What there is least of, and never the same as next door.
        let used = |c: &Chamber| chambers.iter().filter(|o| *o == c).count();
        let of = (sides.iter())
            .filter(|c| **c != chambers[to])
            .min_by_key(|c| used(c));
        chambers.push(*of.expect("another use"));
        before.push(own);
    }
    Graph {
        // Off the way through, where anything is.
        key: match count - through {
            0 => through - 2,
            _ => count - 1,
        },
        chambers,
        joins,
        through,
    }
}

type Cell = [i32; 2];

/// Out of a chamber by each of its walls.
const WAYS: [Cell; 4] = [[0, -1], [1, 0], [0, 1], [-1, 0]];

fn step(p: Cell, way: Cell, n: i32) -> Cell {
    [p[0] + way[0] * n, p[1] + way[1] * n]
}

/// A chamber being placed, and by which walls it has a door.
struct Room {
    at: Cell,
    size: Cell,
    doors: [bool; 4],
}

impl Room {
    /// The cell outside the middle of its wall `side`.
    fn before(&self, side: usize) -> Cell {
        let mid = [0, 1].map(|k| self.at[k] + self.size[k] / 2);
        step(mid, WAYS[side], self.size[side_axis(side)] / 2 + 1)
    }

    fn holds(&self, p: Cell) -> bool {
        (0..2).all(|k| (self.at[k]..self.at[k] + self.size[k]).contains(&p[k]))
    }
}

/// The axis a door in wall `side` leads along.
fn side_axis(side: usize) -> usize {
    1 - side % 2
}

/// The rock, and what is cut in it.
struct Rock(Vec<bool>);

impl Rock {
    fn index(p: Cell) -> Option<usize> {
        let inside = p.iter().all(|v| (0..ROCK).contains(v));
        inside.then_some((p[1] * ROCK + p[0]) as usize)
    }

    /// Whether `p` and all round it is rock, but for what is of `but`.
    fn whole(&self, p: Cell, but: Option<&Room>) -> bool {
        (-1..=1).all(|z| {
            (-1..=1).all(|x| {
                let q = [p[0] + x, p[1] + z];
                Self::index(q).is_some_and(|i| !self.0[i] || but.is_some_and(|r| r.holds(q)))
            })
        })
    }

    fn cut(&mut self, p: Cell) {
        self.0[Self::index(p).expect("a cell of the rock")] = true;
    }

    fn room(&mut self, r: &Room) {
        for z in 0..r.size[1] {
            for x in 0..r.size[0] {
                self.cut([r.at[0] + x, r.at[1] + z]);
            }
        }
    }

    /// Whether `r` can be cut here.
    fn takes(&self, r: &Room) -> bool {
        (0..r.size[1]).all(|z| (0..r.size[0]).all(|x| self.whole([r.at[0] + x, r.at[1] + z], None)))
    }

    /// The shortest way through whole rock from the cell before a door of `a`
    /// to that before a door of `b`.
    fn way(&self, (a, from): (&Room, Cell), (b, to): (&Room, Cell)) -> Option<Vec<Cell>> {
        if !self.whole(from, Some(a)) || !self.whole(to, Some(b)) {
            return None;
        }
        let mut came: Vec<Option<Cell>> = vec![None; self.0.len()];
        came[Self::index(from)?] = Some(from);
        let mut todo = std::collections::VecDeque::from([from]);
        while let Some(p) = todo.pop_front() {
            if p == to {
                let mut cells = vec![p];
                while cells[cells.len() - 1] != from {
                    let last = cells[cells.len() - 1];
                    cells.push(came[Self::index(last)?]?);
                }
                cells.reverse();
                return Some(cells);
            }
            for q in WAYS.map(|w| step(p, w, 1)) {
                let Some(i) = Self::index(q) else { continue };
                if came[i].is_none() && (q == to || self.whole(q, None)) {
                    came[i] = Some(p);
                    todo.push_back(q);
                }
            }
        }
        None
    }
}

/// A chamber for `of` at the end of a passage from one of `a`'s free walls,
/// and the passage's cells.
fn beside(rng: &mut Rng, rock: &Rock, a: &Room, of: Chamber) -> Option<(Room, usize, Vec<Cell>)> {
    (0..PLACES).find_map(|_| {
        let side = below(rng, 4);
        if a.doors[side] {
            return None;
        }
        let size = drawn(rng, of);
        let long = rng.integer(2, 5) as i32;
        // Every other one bends, off the walls at both its ends.
        let (turn, slide) = match long >= 3 && rng.integer(0, 1) == 1 {
            true => (
                rng.integer(2, i64::from(long) - 1) as i32,
                rng.integer(-4, 4) as i32,
            ),
            false => (long, 0),
        };
        let (out, over) = (WAYS[side], WAYS[(side + 1) % 4]);
        let first = a.before(side);
        let mut cells: Vec<Cell> = (0..turn).map(|n| step(first, out, n)).collect();
        let bend = cells[cells.len() - 1];
        cells.extend((1..=slide.abs()).map(|n| step(bend, over, n * slide.signum())));
        let past = cells[cells.len() - 1];
        cells.extend((1..=long - turn).map(|n| step(past, out, n)));
        let door = step(cells[cells.len() - 1], out, 1);
        let axis = side_axis(side);
        let middle = step(door, out, size[axis] / 2);
        let mut b = Room {
            at: [0, 1].map(|k| middle[k] - size[k] / 2),
            size,
            doors: [false; 4],
        };
        b.doors[(side + 2) % 4] = true;
        let clear = (cells.iter().enumerate()).all(|(i, p)| rock.whole(*p, (i == 0).then_some(a)));
        (clear && rock.takes(&b)).then_some((b, side, cells))
    })
}

/// One of the sizes of `of`, along x or along z.
fn drawn(rng: &mut Rng, of: Chamber) -> Cell {
    let all = of.sizes();
    let [a, b] = all[below(rng, all.len())].map(|v| v as i32);
    match rng.integer(0, 1) {
        0 => [a, b],
        _ => [b, a],
    }
}

/// The dungeon of `count` chambers `seed` draws, 3 or more.
pub(super) fn plan(seed: u32, count: usize) -> Result<Plan, String> {
    (0..LAYOUTS)
        .find_map(|n| lay_out(&mut Rng::new(seed).fork(&format!("dungeon-{n}")), count))
        .ok_or_else(|| format!("no layout holds its {count} chambers; ask for fewer"))
}

/// None: a chamber or a passage found no place.
fn lay_out(rng: &mut Rng, count: usize) -> Option<Plan> {
    let g = graph(rng, count);
    let mut rock = Rock(vec![false; (ROCK * ROCK) as usize]);
    let size = drawn(rng, g.chambers[0]);
    let mut entry = Room {
        at: size.map(|s| (ROCK - s) / 2),
        size,
        doors: [false; 4],
    };
    let up = below(rng, 4);
    entry.doors[up] = true;
    let stairs: Vec<Cell> = (0..STAIRS)
        .map(|n| step(entry.before(up), WAYS[up], n))
        .collect();
    rock.room(&entry);
    stairs.iter().for_each(|p| rock.cut(*p));
    let mut rooms = vec![entry];
    let mut passages = Vec::new();
    // Every chamber but the entry is the second of one join, in order.
    for &(a, b) in &g.joins {
        let (room, side, cells) = beside(rng, &rock, &rooms[a], g.chambers[b])?;
        rock.room(&room);
        cells.iter().for_each(|p| rock.cut(*p));
        rooms[a].doors[side] = true;
        rooms.push(room);
        passages.push((a, b, cells));
    }
    // A second way round, between two before the locked door that none joins.
    let lair = g.through - 1;
    let mut apart: Vec<(usize, usize)> = (1..count)
        .flat_map(|a| (a + 1..count).map(move |b| (a, b)))
        .filter(|(a, b)| *a != lair && *b != lair && !g.joins.contains(&(*a, *b)))
        .filter(|(a, b)| g.chambers[*a] != g.chambers[*b])
        .collect();
    shuffle(rng, &mut apart);
    let round = (apart.iter())
        .flat_map(|&(a, b)| (0..16).map(move |k| (a, b, k / 4, k % 4)))
        .filter(|&(a, b, from, to)| !rooms[a].doors[from] && !rooms[b].doors[to])
        .find_map(|(a, b, from, to)| {
            let ends = (rooms[a].before(from), rooms[b].before(to));
            let cells = rock.way((&rooms[a], ends.0), (&rooms[b], ends.1))?;
            (cells.len() <= DETOUR).then_some((a, b, cells))
        });
    if !apart.is_empty() {
        let round = round?;
        round.2.iter().for_each(|p| rock.cut(*p));
        passages.push(round);
    }
    Some(cropped(&g, &rock, &rooms, passages, &stairs))
}

/// The plan, with a cell of rock left about it.
fn cropped(
    g: &Graph,
    rock: &Rock,
    rooms: &[Room],
    passages: Vec<(usize, usize, Vec<Cell>)>,
    stairs: &[Cell],
) -> Plan {
    let cut = (rock.0.iter().enumerate())
        .filter(|(_, open)| **open)
        .map(|(i, _)| [i as i32 % ROCK, i as i32 / ROCK]);
    let (lo, hi) = cut.fold(([ROCK; 2], [0; 2]), |(lo, hi), p| {
        (
            [0, 1].map(|k| p[k].min(lo[k])),
            [0, 1].map(|k| p[k].max(hi[k])),
        )
    });
    let from = |p: &Cell| [0, 1].map(|k| (p[k] - lo[k] + 1) as u32);
    let size = [0, 1].map(|k| (hi[k] - lo[k] + 3) as u32);
    let at = |x: u32, z: u32| [lo[0] + x as i32 - 1, lo[1] + z as i32 - 1];
    Plan {
        size,
        open: (0..size[1])
            .flat_map(|z| (0..size[0]).map(move |x| at(x, z)))
            .map(|p| Rock::index(p).is_some_and(|i| rock.0[i]))
            .collect(),
        chambers: (rooms.iter().zip(&g.chambers).enumerate())
            .map(|(i, (r, of))| Placed {
                of: *of,
                at: from(&r.at),
                size: r.size.map(|v| v as u32),
                key: i == g.key,
            })
            .collect(),
        passages: (passages.iter())
            .map(|(a, b, cells)| Passage {
                a: *a,
                b: *b,
                cells: cells.iter().map(from).collect(),
                locked: *b == g.through - 1,
            })
            .collect(),
        stairs: stairs.iter().map(from).collect(),
    }
}
