//! Ground made of cells, each filled or empty (og.voxels), that a grid or a
//! navmesh follows as it is dug and built on.
//!
//! A tile's polygons follow from the cells alone, not from the edits that led
//! there, and are baked when something next reads the mesh ([`Navs::settle`]).
//! What an edit does to the world's state, the salts of the tiles it reaches
//! and the mesh's version, it does at once ([`Navs::ground_changed`]). So a
//! snapshot holds nothing more: a restored world bakes the tiles whose cells
//! came back other than they were, and has the mesh the saved one had.

use super::*;
use og_core::glam::Vec3;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Which cells of the ground `ground` are filled, from `lo` to before `hi`:
/// x fastest, then y, then z. None are off the ground, or on one that is gone.
pub type CellReader = Arc<dyn Fn(u64, [i32; 3], [i32; 3]) -> Vec<bool> + Send + Sync>;

/// A box of cells: its first, and the one past its last.
type Cells = ([i32; 3], [i32; 3]);

/// The ground under a grid or a navmesh.
#[derive(Clone, Debug)]
pub struct Ground {
    /// The ground's own handle.
    pub cells: u64,
    /// Its cells across, up and deep.
    pub size: [u32; 3],
    /// Its first cell's low corner, in the frame of what stands on it.
    pub corner: Vec3,
    /// A cell's edge.
    pub cell: f32,
    /// Per tile of a navmesh, the cells it was baked from.
    baked: Vec<Vec<bool>>,
    /// The tiles whose cells may be others now.
    stale: BTreeSet<usize>,
}

impl Ground {
    pub fn new(cells: u64, size: [u32; 3], corner: Vec3, cell: f32) -> Ground {
        Ground {
            cells,
            size,
            corner,
            cell,
            baked: Vec::new(),
            stale: BTreeSet::new(),
        }
    }

    /// The cells tile `t` is baked from: those under it and its border, and
    /// one more on each side, which says whether the outermost show a face.
    fn under(&self, meta: &NavGridMeta, t: usize) -> Cells {
        let ts = meta.params.tile_size.max(4);
        let (t, border) = (t as u32, f32::from(meta.border_size));
        let along = |at: u32, count: u32| {
            let lo = (at * ts) as f32 - border;
            let hi = ((at + 1) * ts).min(count) as f32 + border;
            let cell = |x: f32| x * meta.params.cell_size / self.cell;
            (cell(lo).floor() as i32 - 1, cell(hi).ceil() as i32 + 1)
        };
        let (x0, x1) = along(t % meta.tiles_x, meta.width);
        let (z0, z1) = along(t / meta.tiles_x, meta.depth);
        ([x0, -1, z0], [x1, self.size[1] as i32 + 1, z1])
    }

    /// The faces of `filled`, the cells of `of`, as triangles: a run of cells
    /// along one axis is one rectangle. The outermost cells show none.
    ///
    /// Each is drawn in from its edges by a thousandth of a cell and its height
    /// is set half a voxel of the bake into the ground, so that it is voxelised
    /// where it is, whichever way the last bit of a coordinate rounds: a wall
    /// never takes a column of the gap beside it, nor a floor a voxel's height.
    fn faces(&self, (lo, hi): Cells, filled: &[bool], voxel: f32) -> Vec<[Vec3; 3]> {
        let n: [i32; 3] = std::array::from_fn(|i| hi[i] - lo[i]);
        let at = |c: [i32; 3]| filled[(c[0] + n[0] * (c[1] + n[1] * c[2])) as usize];
        let mut out = Vec::new();
        // Per side: the axis it faces along, which way, and the axis runs go along.
        for (axis, way, run) in [
            (1, 1, 0),
            (1, -1, 0),
            (0, 1, 2),
            (0, -1, 2),
            (2, 1, 0),
            (2, -1, 0),
        ] {
            let across = 3 - axis - run;
            let shows = |c: [i32; 3]| {
                let mut next = c;
                next[axis] += way;
                at(c) && !at(next)
            };
            for a in 1..n[axis] - 1 {
                for b in 1..n[across] - 1 {
                    let mut r = 1;
                    while r < n[run] - 1 {
                        let mut c = [0; 3];
                        (c[axis], c[across], c[run]) = (a, b, r);
                        if !shows(c) {
                            r += 1;
                            continue;
                        }
                        let first = c;
                        while c[run] < n[run] - 1 && shows(c) {
                            c[run] += 1;
                        }
                        r = c[run];
                        let mut past = first.map(|x| x + 1);
                        past[run] = r;
                        self.face(axis, way, lo, first, past, voxel, &mut out);
                    }
                }
            }
        }
        out
    }

    /// The rectangle on one side of the box of cells `first` to before `past`,
    /// counted from `lo`.
    #[allow(clippy::too_many_arguments)]
    fn face(
        &self,
        axis: usize,
        way: i32,
        lo: [i32; 3],
        first: [i32; 3],
        past: [i32; 3],
        voxel: f32,
        out: &mut Vec<[Vec3; 3]>,
    ) {
        let inset = Vec3::new(self.cell * 1e-3, voxel * 0.5, self.cell * 1e-3);
        let corner = |c: [i32; 3]| {
            let c = Vec3::from_array(std::array::from_fn(|i| (lo[i] + c[i]) as f32));
            self.corner + c * self.cell
        };
        let (mut a, mut b) = (corner(first) + inset, corner(past) - inset);
        if way > 0 {
            a[axis] = b[axis];
        } else {
            b[axis] = a[axis];
        }
        // Two corners between `a` and `b`, wound to be seen from above where
        // it faces up, from below where it faces down.
        let (c, d) = if axis == 1 {
            (Vec3::new(a.x, a.y, b.z), Vec3::new(b.x, a.y, a.z))
        } else {
            (Vec3::new(a.x, b.y, a.z), Vec3::new(b.x, a.y, b.z))
        };
        let (c, d) = if way > 0 { (c, d) } else { (d, c) };
        out.extend([[a, c, b], [a, b, d]]);
    }

    /// Tile `t`'s layer as the cells `filled` make it, and whether a column of
    /// it has more floors than a layer holds: those above are left out.
    #[cfg(feature = "bake")]
    fn layer(
        &self,
        meta: &NavGridMeta,
        t: usize,
        filled: &[bool],
    ) -> Result<(Vec<u8>, bool), String> {
        let faces = self.faces(self.under(meta, t), filled, meta.params.cell_height);
        let at = (t as u32 % meta.tiles_x, t as u32 / meta.tiles_x);
        let mut above = false;
        let layer = bake::single_tile(&faces, meta, at, Some(&mut above))?;
        Ok((layer, above))
    }

    /// The navmesh over the ground as it is now. Refused where some of it
    /// would be left out.
    #[cfg(feature = "bake")]
    pub fn mesh(&mut self, params: NavParams, read: &CellReader) -> Result<NavMesh, String> {
        let columns = |n: u32| (n as f32 * self.cell / params.cell_size - 1e-3).ceil() as u32;
        let (width, depth) = (columns(self.size[0]).max(1), columns(self.size[2]).max(1));
        bake::check_size(width, depth, params.cell_size)?;
        // Heights are counted in 16 bits, a floor's headroom above it included.
        let high = self.size[1] as f32 * self.cell;
        if high / params.cell_height > 65_000.0 {
            return Err(format!(
                "the ground is {high} m high, over 65000 times cellHeight ({}): raise cellHeight",
                params.cell_height
            ));
        }
        let ts = params.tile_size.max(4);
        let meta = NavGridMeta {
            params,
            origin: self.corner,
            width,
            depth,
            tiles_x: width.div_ceil(ts),
            tiles_z: depth.div_ceil(ts),
            border_size: (params.radius_cells().min(u32::from(u16::MAX)) as u16).saturating_add(3),
        };
        let mut layers_lz4 = Vec::with_capacity(meta.tile_count());
        self.baked.clear();
        for t in 0..meta.tile_count() {
            let (lo, hi) = self.under(&meta, t);
            let filled = read(self.cells, lo, hi);
            let (layer, above) = self.layer(&meta, t, &filled)?;
            if above {
                return Err(format!(
                    "the ground has more than {} floors with headroom one above another: a navmesh holds no more",
                    bake::MAX_FLOORS
                ));
            }
            layers_lz4.push(layer);
            self.baked.push(filled);
        }
        Ok(NavMesh::build(BakedGrid { meta, layers_lz4 }))
    }

    /// The tiles of `meta` baked from any cell of a box, both ends included.
    fn reached(&self, meta: &NavGridMeta, lo: [i32; 3], hi: [i32; 3]) -> Vec<usize> {
        let tile = meta.params.tile_size.max(4) as f32 * meta.params.cell_size;
        let far = f32::from(meta.border_size) * meta.params.cell_size + 2.0 * self.cell;
        let along = |i: usize, count: u32| {
            let lo = (lo[i] as f32 * self.cell - far) / tile;
            let hi = ((hi[i] + 1) as f32 * self.cell + far) / tile;
            lo.max(0.0) as u32..((hi.max(0.0) as u32) + 1).min(count)
        };
        let (xs, zs) = (along(0, meta.tiles_x), along(2, meta.tiles_z));
        zs.flat_map(|z| xs.clone().map(move |x| (z * meta.tiles_x + x) as usize))
            .filter(|&t| {
                let (from, past) = self.under(meta, t);
                [0, 2].iter().all(|&i| lo[i] < past[i] && hi[i] >= from[i])
            })
            .collect()
    }
}

impl Navs {
    /// Stores `nav`, which follows `ground`, as [`Self::insert_at`] does.
    pub fn insert_on(&mut self, nav: Nav, ground: Ground, at: Vec3) -> u64 {
        let h = self.insert_at(nav, at);
        self.grounds.insert(h, ground);
        h
    }

    /// What follows the ground `cells`.
    pub fn over(&self, cells: u64) -> Option<u64> {
        let mut on = self.grounds.iter().filter(|(_, g)| g.cells == cells);
        on.next().map(|(&h, _)| h)
    }

    /// Cells of the ground `cells` from `lo` to `hi`, both included, were
    /// `filled` or emptied: what follows it is another than it was. For a
    /// grid, every one of them.
    pub fn ground_changed(&mut self, cells: u64, lo: [i32; 3], hi: [i32; 3], filled: bool) {
        for (h, ground) in self.grounds.iter_mut().filter(|(_, g)| g.cells == cells) {
            match self.entries.get_mut(h) {
                Some(Nav::Mesh(m)) => {
                    let tiles = ground.reached(&m.meta, lo, hi);
                    m.outdate_tiles(&tiles);
                    ground.stale.extend(tiles);
                }
                Some(Nav::Grid(g)) => {
                    for y in lo[1]..=hi[1] {
                        for x in lo[0]..=hi[0] {
                            g.set(x as u32, y as u32, if filled { BLOCKED } else { 1 });
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Any cell of any ground may be another now: a snapshot was restored.
    pub(super) fn grounds_restored(&mut self) {
        for ground in self.grounds.values_mut() {
            ground.stale.extend(0..ground.baked.len());
        }
    }

    /// Brings the navmeshes in line with their grounds: what reads one calls
    /// this first.
    pub fn settle(&mut self, read: &CellReader) {
        for (h, ground) in self.grounds.iter_mut() {
            if ground.stale.is_empty() {
                continue;
            }
            let stale = std::mem::take(&mut ground.stale);
            #[cfg(feature = "bake")]
            if let Some(Nav::Mesh(m)) = self.entries.get_mut(h) {
                let mut layers = Vec::with_capacity(stale.len());
                for t in stale {
                    let (lo, hi) = ground.under(&m.meta, t);
                    let filled = read(ground.cells, lo, hi);
                    // A tile that cannot be baked has no floors: whatever is
                    // built, the cells alone decide.
                    let layer = (filled != ground.baked[t]).then(|| {
                        let layer = ground.layer(&m.meta, t, &filled);
                        layer.map(|(layer, _)| layer).unwrap_or_default()
                    });
                    ground.baked[t] = filled;
                    layers.push((t, layer));
                }
                m.renew_tiles(layers);
            }
            #[cfg(not(feature = "bake"))]
            let _ = (h, read, stale);
        }
    }
}
