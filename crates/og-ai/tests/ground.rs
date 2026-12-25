//! Navigation over ground made of cells, through og-ai's public API.
//!
//! Ways it could fail: a path crosses ground dug away or keeps clear of a gap
//! dug open; a tile baked again is not the one a whole bake makes; a gap one
//! cell wide or one cell's step closes on the last bit of a coordinate; an
//! edit bakes the whole mesh again.

use og_ai::nav::{BLOCKED, CellReader, Grid, Ground, Nav, NavMesh, NavParams, Navs};
use og_core::glam::{Vec2, Vec3};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const CELLS: u64 = 7;

struct Block {
    size: [i32; 3],
    filled: Mutex<Vec<bool>>,
    /// How many boxes of cells were read.
    reads: AtomicUsize,
}

impl Block {
    fn new(size: [i32; 3], filled: impl Fn([i32; 3]) -> bool) -> Arc<Block> {
        let n = size[0] * size[1] * size[2];
        let at = |i: i32| [i % size[0], i / size[0] % size[1], i / size[0] / size[1]];
        Arc::new(Block {
            size,
            filled: Mutex::new((0..n).map(|i| filled(at(i))).collect()),
            reads: AtomicUsize::new(0),
        })
    }

    fn index(&self, c: [i32; 3]) -> Option<usize> {
        (0..3)
            .all(|i| (0..self.size[i]).contains(&c[i]))
            .then(|| (c[0] + self.size[0] * (c[1] + self.size[1] * c[2])) as usize)
    }

    fn reader(self: &Arc<Block>) -> CellReader {
        let b = self.clone();
        Arc::new(move |cells, lo, hi| {
            assert_eq!(cells, CELLS);
            b.reads.fetch_add(1, Ordering::Relaxed);
            let filled = b.filled.lock().unwrap();
            let mut out = Vec::new();
            for z in lo[2]..hi[2] {
                for y in lo[1]..hi[1] {
                    out.extend(
                        (lo[0]..hi[0]).map(|x| b.index([x, y, z]).is_some_and(|i| filled[i])),
                    );
                }
            }
            out
        })
    }

    fn fill(self: &Arc<Block>, navs: &mut Navs, lo: [i32; 3], hi: [i32; 3], value: bool) {
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                for x in lo[0]..=hi[0] {
                    if let Some(i) = self.index([x, y, z]) {
                        self.filled.lock().unwrap()[i] = value;
                    }
                }
            }
        }
        navs.ground_changed(CELLS, lo, hi, value);
        navs.settle(&self.reader());
    }
}

fn agent() -> NavParams {
    NavParams {
        cell_size: 0.2,
        ..NavParams::default()
    }
}

fn mesh(navs: &Navs, h: u64) -> &NavMesh {
    match navs.get(h) {
        Some(Nav::Mesh(m)) => m,
        _ => panic!("no navmesh"),
    }
}

fn stand(b: &Arc<Block>, corner: Vec3, cell: f32, params: NavParams) -> (Navs, u64) {
    let size = b.size.map(|n| n as u32);
    let mut ground = Ground::new(CELLS, size, corner, cell);
    let m = ground.mesh(params, &b.reader()).unwrap();
    let mut navs = Navs::default();
    let h = navs.insert_on(Nav::Mesh(Box::new(m)), ground, Vec3::ZERO);
    (navs, h)
}

fn goes(m: &NavMesh, from: Vec3, to: Vec3) -> bool {
    m.find_path(from, to, Vec3::new(0.5, 0.6, 0.5))
        .is_some_and(|p| p.complete)
}

#[test]
fn a_gap_one_cell_wide_opens_when_dug_and_closes_when_filled() {
    // At corners whose cells' edges are and are not whole in binary, and with
    // edges that are not a metre.
    for (corner, cell) in [
        (Vec3::ZERO, 1.0),
        (Vec3::new(-13.7, 2.3, 101.1), 1.0),
        (Vec3::new(0.1, -7.9, -0.3), 1.4),
    ] {
        // A wall four cells high across the middle of a floor two deep.
        let b = Block::new([20, 7, 9], |[x, y, _]| y < 2 || (x == 10 && y < 6));
        let (mut navs, h) = stand(&b, corner, cell, agent());
        let at = |x: f32, y: f32, z: f32| corner + Vec3::new(x, y, z) * cell;
        let (from, to) = (at(2.5, 2.0, 4.5), at(17.5, 2.0, 4.5));
        assert!(!goes(mesh(&navs, h), from, to), "a wall at {corner}");
        let (old, _) = mesh(&navs, h).nearest(from, Vec3::splat(0.5)).unwrap();
        let version = mesh(&navs, h).version();
        b.fill(&mut navs, [2, 1, 4], [2, 1, 4], false);
        b.fill(&mut navs, [2, 1, 4], [2, 1, 4], true);
        assert!(mesh(&navs, h).poly(old).is_none(), "a polygon dug away");
        assert!(mesh(&navs, h).version() > version, "agents plan again");
        b.fill(&mut navs, [10, 2, 4], [10, 3, 4], false);
        assert!(goes(mesh(&navs, h), from, to), "a gap at {corner}");
        // Standing on the floor where it is, to a few millimetres.
        let (_, on) = mesh(&navs, h).nearest(from, Vec3::splat(0.5)).unwrap();
        assert!((on.y - from.y).abs() < 0.06, "floor {} at {}", on.y, from.y);
        b.fill(&mut navs, [10, 2, 4], [10, 2, 4], true);
        assert!(!goes(mesh(&navs, h), from, to), "a gap too low at {corner}");
    }
}

#[test]
fn a_step_of_one_cell_is_climbed_by_an_agent_that_climbs_it_wherever_it_lies() {
    // Stairs of one cell each, from every height a coordinate rounds at.
    let b = Block::new([24, 20, 5], |[x, y, _]| y <= x.clamp(4, 18) - 4);
    for corner in [0.0, 0.05, 2.3, -117.7, 1000.1] {
        let corner = Vec3::new(0.3, corner, 0.7);
        for (climb, climbs) in [(1.0, true), (0.9, false)] {
            let params = NavParams {
                agent_climb: climb,
                ..agent()
            };
            let (navs, h) = stand(&b, corner, 1.0, params);
            let (from, to) = (Vec3::new(1.5, 1.0, 2.5), Vec3::new(22.5, 15.0, 2.5));
            let went = goes(mesh(&navs, h), corner + from, corner + to);
            assert_eq!(went, climbs, "climbing {climb} at {corner}");
        }
    }
}

#[test]
fn caves_are_walked_and_solid_ground_is_not() {
    // A tunnel two cells high through a hill, and a floor on top of it.
    let b = Block::new([20, 9, 7], |[_, y, z]| {
        y < 7 && !((2..4).contains(&y) && z == 3)
    });
    let (navs, h) = stand(&b, Vec3::ZERO, 1.0, agent());
    let m = mesh(&navs, h);
    let along = |y: f32| goes(m, Vec3::new(1.0, y, 3.5), Vec3::new(19.0, y, 3.5));
    assert!(along(2.0), "the tunnel");
    assert!(along(7.0), "the hill");
    for y in [0.0, 1.0, 5.0] {
        let inside = m.nearest(Vec3::new(10.5, y, 3.5), Vec3::new(2.0, 0.4, 2.0));
        assert!(
            inside.is_none(),
            "floor inside the ground at {y}: {inside:?}"
        );
    }
}

/// A bake tells 62 floors of a column apart, and a column's floors are not
/// bounded by the ground's size: a tower is built past them while it is used.
#[test]
fn floors_past_the_62nd_of_a_column_are_not_walked_until_one_below_is_gone() {
    let low = NavParams {
        agent_radius: 0.2,
        agent_height: 0.9,
        ..agent()
    };
    // Slabs a cell thick with a cell between: floor `k` is at 2k + 1.
    let tower =
        |floors: i32| Block::new([3, 540, 3], move |[_, y, _]| y % 2 == 0 && y < 2 * floors);
    let slab = |b: &Arc<Block>, navs: &mut Navs, k: i32, there: bool| {
        b.fill(navs, [0, 2 * k, 0], [2, 2 * k, 2], there);
    };
    let walked = |navs: &Navs, h: u64, k: i32| {
        let y = (2 * k + 1) as f32;
        goes(
            mesh(navs, h),
            Vec3::new(0.7, y, 0.7),
            Vec3::new(2.3, y, 2.3),
        )
    };
    let b = tower(60);
    let (mut navs, h) = stand(&b, Vec3::ZERO, 1.0, low);
    for k in 60..66 {
        slab(&b, &mut navs, k, true);
        for floor in [0, 30, k - 1, k] {
            assert_eq!(walked(&navs, h, floor), floor < 62, "{floor} of {}", k + 1);
        }
    }
    // The cells alone decide: the same tower built in one go is the same mesh.
    let c = tower(60);
    let (mut once, o) = stand(&c, Vec3::ZERO, 1.0, low);
    *c.filled.lock().unwrap() = tower(66).filled.lock().unwrap().clone();
    once.ground_changed(CELLS, [0, 120, 0], [2, 131, 2], true);
    once.settle(&c.reader());
    let mut same = mesh(&once, o).clone();
    same.restore_salts(&mesh(&navs, h).tile_salts);
    assert!(same.tiles == mesh(&navs, h).tiles);
    let refused = Ground::new(CELLS, [3, 540, 3], Vec3::ZERO, 1.0).mesh(low, &b.reader());
    assert!(refused.unwrap_err().contains("62 floors"));
    // One slab fewer below brings one more floor above within reach.
    slab(&b, &mut navs, 10, false);
    assert!(walked(&navs, h, 62) && !walked(&navs, h, 63));
    slab(&b, &mut navs, 10, true);
    for k in (62..66).rev() {
        slab(&b, &mut navs, k, false);
    }
    let (fresh, f) = stand(&b, Vec3::ZERO, 1.0, low);
    let mut fresh = mesh(&fresh, f).clone();
    fresh.restore_salts(&mesh(&navs, h).tile_salts);
    assert!(
        fresh.tiles == mesh(&navs, h).tiles,
        "within the limit again"
    );
    // More floors than a byte counts.
    *b.filled.lock().unwrap() = tower(270).filled.lock().unwrap().clone();
    navs.ground_changed(CELLS, [0, 124, 0], [2, 539, 2], true);
    navs.settle(&b.reader());
    assert!(walked(&navs, h, 61) && !walked(&navs, h, 62) && !walked(&navs, h, 269));
}

/// After any edits the mesh is, to the bit, the one a fresh bake of the same
/// cells makes, and an edit reads the cells of the tiles round it alone.
#[test]
fn a_mesh_dug_and_built_on_is_the_mesh_its_cells_bake_to() {
    let size = [40, 10, 40];
    let b = Block::new(size, |[x, y, z]| y < 3 + (x * 7 + z * 5) % 3 / 2);
    let params = NavParams {
        agent_climb: 1.0,
        tile_size: 24,
        ..agent()
    };
    let corner = Vec3::new(-20.0, 0.0, 3.3);
    let (mut navs, h) = stand(&b, corner, 1.0, params);
    let tiles = mesh(&navs, h).tiles.len();
    let mut s = 0x2545_f491u32;
    let mut roll = |n: i32| {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        (s % n as u32) as i32
    };
    for round in 0..12 {
        for _ in 0..3 {
            let lo = [roll(40), roll(9), roll(40)];
            let hi = [lo[0] + roll(4), lo[1] + roll(3), lo[2] + roll(4)];
            b.fill(&mut navs, lo, hi, roll(2) == 0);
        }
        let (fresh, f) = stand(&b, corner, 1.0, params);
        let (was, is) = (mesh(&navs, h), mesh(&fresh, f));
        let mut is = is.clone();
        is.restore_salts(&was.tile_salts);
        assert!(was.tiles == is.tiles, "round {round}");
    }
    // One cell on the ground of one tile's middle.
    let before = b.reads.load(Ordering::Relaxed);
    navs.ground_changed(CELLS, [2, 3, 2], [2, 3, 2], true);
    navs.settle(&b.reader());
    let read = b.reads.load(Ordering::Relaxed) - before;
    assert!((1..=4).contains(&read), "{read} of {tiles} tiles read");
    navs.settle(&b.reader());
    assert_eq!(b.reads.load(Ordering::Relaxed) - before, read, "read again");
}

#[test]
fn a_flat_ground_is_a_grid_whose_cells_open_and_close() {
    let ground = Ground::new(CELLS, [6, 4, 1], Vec3::ZERO, 1.0);
    let mut costs = vec![1; 24];
    costs[8] = BLOCKED;
    let mut navs = Navs::default();
    let grid = Grid::from_costs(6, 4, 1.0, Vec2::ZERO, costs).unwrap();
    let h = navs.insert_on(Nav::Grid(grid), ground, Vec3::ZERO);
    let cost = |navs: &Navs, x, y| match navs.get(h) {
        Some(Nav::Grid(g)) => g.cost(x, y),
        _ => panic!("no grid"),
    };
    if let Some(Nav::Grid(g)) = navs.get_mut(h) {
        g.set(3, 1, 9);
    }
    navs.ground_changed(CELLS, [2, 1, 0], [2, 1, 0], false);
    assert_eq!((cost(&navs, 2, 1), cost(&navs, 3, 1)), (1, 9));
    navs.ground_changed(CELLS, [3, 1, 0], [3, 2, 0], true);
    assert_eq!((cost(&navs, 3, 1), cost(&navs, 3, 2)), (BLOCKED, BLOCKED));
}
