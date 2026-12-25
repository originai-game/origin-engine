//! Static ground made of cells ([`crate::SHAPE_VOXELS`]): which are filled,
//! and with what. World state, saved in the `og.physics` block of a world
//! that has made some.
//!
//! A grid is cut in chunks, each one rapier collider that knows the cells
//! beside it in the next ones, so nothing trips where two meet. A chunk's
//! shape follows from the cells alone, not from the edits that led there: a
//! restored world builds what the saved one had. For the same reason a grid
//! keeps, of each chunk edited since the last step, what its collider still
//! is ([`VoxelGrid::built`]).

use super::*;
use og_core::block_form::Field;
use og_core::bytes::{ByteReader, ByteWriter};
use std::sync::OnceLock;

/// Marks the handles of voxel grids among the meshes a collider names; the
/// rest is the world's count of grids made.
const HANDLE: u64 = 0xd6 << 40;
/// The most cells one grid has.
const MOST: u64 = 1 << 24;
/// The cells of a chunk, whatever its sides.
const CHUNK_CELLS: usize = 4096;

/// A grid of cells to make: `size` across, up and deep (1 deep in 2D).
#[derive(Clone, Debug)]
pub struct VoxelsDesc {
    pub size: [u32; 3],
    /// The edge of a cell (m).
    pub cell: f32,
    /// Each cell's material, 0 for none: x fastest, then y, then z. Empty
    /// for a grid of empty cells.
    pub cells: Vec<u8>,
}

/// One chunk's cells; those past the grid's end are empty.
#[derive(Debug)]
struct Chunk {
    cells: Vec<u8>,
    /// `cells` as a save has them, made by the first save.
    packed: OnceLock<Vec<u8>>,
}

impl Chunk {
    fn new(cells: Vec<u8>) -> Arc<Chunk> {
        Arc::new(Chunk {
            cells,
            packed: OnceLock::new(),
        })
    }

    /// Runs of one material: it, then how many less one, in two bytes.
    fn packed(&self) -> &[u8] {
        self.packed.get_or_init(|| {
            let runs = self.cells.chunk_by(|a, b| a == b);
            runs.flat_map(|r| {
                let [a, b] = ((r.len() - 1) as u16).to_le_bytes();
                [r[0], a, b]
            })
            .collect()
        })
    }

    fn unpack(r: &mut ByteReader<'_>) -> Result<Arc<Chunk>> {
        let mut cells = Vec::with_capacity(CHUNK_CELLS);
        while cells.len() < CHUNK_CELLS {
            let (value, more) = (r.u8()?, r.u16()?);
            cells.resize(cells.len() + usize::from(more) + 1, value);
        }
        if cells.len() > CHUNK_CELLS {
            return Err(r.error("a chunk of voxels has too many cells"));
        }
        Ok(Chunk::new(cells))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct VoxelGrid {
    pub size: [u32; 3],
    pub cell: f32,
    chunks: Vec<Arc<Chunk>>,
    /// The chunks edited since the last step, as their colliders are.
    edited: BTreeMap<u32, Arc<Chunk>>,
}

impl VoxelGrid {
    fn new(size: [u32; 3], cell: f32) -> Result<VoxelGrid> {
        let refuse = |e: String| Err(Error::new(ErrorKind::Invalid, e));
        let count = size.iter().try_fold(1u64, |n, &s| n.checked_mul(s.into()));
        let [x, y, z] = size;
        if !count.is_some_and(|n| (1..=MOST).contains(&n)) {
            return refuse(format!(
                "voxels of {x} x {y} x {z} cells: 1 to {MOST} of them"
            ));
        }
        if !(cell > 0.0 && cell.is_finite()) {
            return refuse(format!(
                "a voxel's edge must be finite and above 0, got {cell}"
            ));
        }
        Ok(VoxelGrid {
            size,
            cell,
            chunks: Vec::new(),
            edited: BTreeMap::new(),
        })
    }

    /// The cells along each side of a chunk: flat ones for a flat grid.
    fn side(&self) -> [u32; 3] {
        if self.size[2] == 1 {
            [64, 64, 1]
        } else {
            [16; 3]
        }
    }

    /// The chunks along each side.
    fn across(&self) -> [u32; 3] {
        let side = self.side();
        std::array::from_fn(|i| self.size[i].div_ceil(side[i]))
    }

    pub fn chunks(&self) -> usize {
        self.across().iter().map(|&n| n as usize).product()
    }

    /// The chunk of a cell of the grid, and the cell's place in it.
    fn find(&self, at: [u32; 3]) -> (usize, usize) {
        let (side, across) = (self.side(), self.across());
        let index = |at: [u32; 3], n: [u32; 3]| (at[0] + n[0] * (at[1] + n[1] * at[2])) as usize;
        (
            index(std::array::from_fn(|i| at[i] / side[i]), across),
            index(std::array::from_fn(|i| at[i] % side[i]), side),
        )
    }

    /// `at` where it is a cell of the grid.
    fn on(&self, at: [i32; 3]) -> Option<[u32; 3]> {
        let inside = (0..3).all(|i| at[i] >= 0 && (at[i] as u32) < self.size[i]);
        inside.then(|| at.map(|x| x as u32))
    }

    /// What `at` holds; 0 off the grid.
    pub fn get(&self, at: [i32; 3]) -> u8 {
        self.on(at).map_or(0, |at| {
            let (chunk, cell) = self.find(at);
            self.chunks[chunk].cells[cell]
        })
    }

    /// What `at` held when the colliders were last brought in line.
    pub fn built(&self, at: [i32; 3]) -> u8 {
        self.on(at).map_or(0, |at| {
            let (chunk, cell) = self.find(at);
            let was = self.edited.get(&(chunk as u32));
            was.unwrap_or(&self.chunks[chunk]).cells[cell]
        })
    }

    /// Chunk `k`'s first cell and the one past its last.
    pub fn bounds(&self, k: u32) -> [[i32; 3]; 2] {
        let (side, [x, y, _]) = (self.side(), self.across());
        let at = [k % x, k / x % y, k / x / y];
        let lo: [u32; 3] = std::array::from_fn(|i| at[i] * side[i]);
        let hi = std::array::from_fn(|i| (lo[i] + side[i]).min(self.size[i]) as i32);
        [lo.map(|x| x as i32), hi]
    }

    /// Fills `lo` to `hi`, both included, as far as the grid goes. Boxes, both
    /// ends included, of the cells that were empty and are not now or the
    /// other way about: in 2D of those alone, in 3D one round them all.
    fn fill(&mut self, lo: [i32; 3], hi: [i32; 3], value: u8) -> Vec<[[i32; 3]; 2]> {
        let lo = lo.map(|x| x.max(0) as u32);
        if (0..3).any(|i| hi[i] < lo[i] as i32 || lo[i] >= self.size[i]) {
            return Vec::new();
        }
        let flat = self.size[2] == 1;
        let mut changed: Vec<[[i32; 3]; 2]> = Vec::new();
        let hi: [u32; 3] = std::array::from_fn(|i| (hi[i] as u32).min(self.size[i] - 1));
        let (side, [x, y, _]) = (self.side(), self.across());
        let [from, to] =
            [lo, hi].map(|at| -> [u32; 3] { std::array::from_fn(|i| at[i] / side[i]) });
        for c in boxed(from, to) {
            let k = c[0] + x * (c[1] + y * c[2]);
            let old = self.chunks[k as usize].clone();
            let mut cells = old.cells.clone();
            let first: [u32; 3] = std::array::from_fn(|i| c[i] * side[i]);
            let from = std::array::from_fn(|i| lo[i].max(first[i]) - first[i]);
            let to = std::array::from_fn(|i| (hi[i] - first[i]).min(side[i] - 1));
            for at in boxed(from, to) {
                let held = &mut cells[(at[0] + side[0] * (at[1] + side[1] * at[2])) as usize];
                if (*held == 0) != (value == 0) {
                    let at: [i32; 3] = std::array::from_fn(|i| (first[i] + at[i]) as i32);
                    match changed.last_mut() {
                        Some([lo, hi]) if !flat || (at[0] == hi[0] + 1 && at[1] == hi[1]) => {
                            for i in 0..3 {
                                lo[i] = lo[i].min(at[i]);
                                hi[i] = hi[i].max(at[i]);
                            }
                        }
                        _ => changed.push([at, at]),
                    }
                }
                *held = value;
            }
            if cells != old.cells {
                self.chunks[k as usize] = Chunk::new(cells);
                self.edited.entry(k).or_insert(old);
            }
        }
        changed
    }

    /// The colliders take in the edits: the chunks whose shapes change.
    fn take(&mut self) -> BTreeSet<u32> {
        let mut changed = BTreeSet::new();
        let (side, across) = (self.side(), self.across());
        for (k, was) in std::mem::take(&mut self.edited) {
            let now = &self.chunks[k as usize];
            let at = [
                k % across[0],
                k / across[0] % across[1],
                k / across[0] / across[1],
            ];
            for (i, (a, b)) in was.cells.iter().zip(&now.cells).enumerate() {
                if (*a == 0) == (*b == 0) {
                    continue;
                }
                changed.insert(k);
                let i = i as u32;
                let cell = [i % side[0], i / side[0] % side[1], i / side[0] / side[1]];
                // A cell on the chunk's side shows in the chunk beside it.
                let mut step = 1;
                for d in 0..3 {
                    if cell[d] == 0 && at[d] > 0 {
                        changed.insert(k - step);
                    }
                    if cell[d] + 1 == side[d] && at[d] + 1 < across[d] {
                        changed.insert(k + step);
                    }
                    step *= across[d];
                }
            }
        }
        changed
    }
}

/// Every point from `lo` to `hi`, both included, x fastest.
fn boxed(lo: [u32; 3], hi: [u32; 3]) -> impl Iterator<Item = [u32; 3]> {
    (lo[2]..=hi[2]).flat_map(move |z| {
        (lo[1]..=hi[1]).flat_map(move |y| (lo[0]..=hi[0]).map(move |x| [x, y, z]))
    })
}

/// The world's voxel grids by handle.
#[derive(Clone, Debug, Default)]
pub(crate) struct Voxels {
    /// How many were ever made.
    made: u64,
    grids: BTreeMap<u64, Arc<VoxelGrid>>,
}

impl Voxels {
    /// Whether the world never made any.
    pub fn is_empty(&self) -> bool {
        self.made == 0
    }

    pub fn get(&self, handle: u64) -> Result<&Arc<VoxelGrid>> {
        self.grids.get(&handle).ok_or_else(|| {
            Error::new(
                ErrorKind::NotFound,
                format!("{handle} is no voxel grid of this world, or was destroyed"),
            )
        })
    }

    /// The grids as a comparison of two saves reads them, in the order they
    /// were made: one made again after a restart has another handle.
    pub fn form(&self) -> impl Iterator<Item = Vec<(String, Field)>> + '_ {
        self.grids.values().map(|g| {
            let mut fields = vec![
                ("size".to_owned(), Field::of(&g.size)),
                ("cell".to_owned(), Field::of(&g.cell)),
            ];
            for (k, c) in g.chunks.iter().enumerate() {
                fields.push((format!("chunk {k}"), Field::of(&c.packed())));
            }
            for (k, c) in &g.edited {
                fields.push((format!("chunk {k} as it collides"), Field::of(&c.packed())));
            }
            fields
        })
    }

    /// The colliders of every grid take in its edits: by handle, the chunks
    /// whose shapes change.
    pub fn take(&mut self) -> impl Iterator<Item = (u64, BTreeSet<u32>)> + '_ {
        let edited = self.grids.iter_mut().filter(|(_, g)| !g.edited.is_empty());
        edited.map(|(&handle, g)| (handle, Arc::make_mut(g).take()))
    }

    pub fn encode(&self, out: &mut Vec<u8>) {
        let mut w = ByteWriter::new(out);
        w.u64(self.made);
        w.length(self.grids.len());
        for (&handle, g) in &self.grids {
            w.u64(handle);
            g.size.iter().for_each(|&n| w.u32(n));
            w.f32(g.cell);
            g.chunks.iter().for_each(|c| w.bytes(c.packed()));
            w.length(g.edited.len());
            for (&k, was) in &g.edited {
                w.u32(k);
                w.bytes(was.packed());
            }
        }
    }

    pub fn decode(bytes: &[u8]) -> Result<Voxels> {
        let r = &mut ByteReader::new(bytes, "the voxels of an og.physics block");
        let mut all = Voxels {
            made: r.u64()?,
            ..Voxels::default()
        };
        for _ in 0..r.length()? {
            let handle = r.u64()?;
            let size = [r.u32()?, r.u32()?, r.u32()?];
            let mut g = VoxelGrid::new(size, r.f32()?)?;
            for _ in 0..g.chunks() {
                g.chunks.push(Chunk::unpack(r)?);
            }
            for _ in 0..r.length()? {
                let k = r.u32()?;
                if k as usize >= g.chunks.len() {
                    return Err(r.error(format!("no voxel chunk {k}")));
                }
                g.edited.insert(k, Chunk::unpack(r)?);
            }
            all.grids.insert(handle, Arc::new(g));
        }
        r.finish()?;
        Ok(all)
    }
}

impl PhysicsSystem {
    /// Makes a grid of cells and answers its handle, which a
    /// [`SHAPE_VOXELS`] collider names as its `mesh`. Its first cell's low
    /// corner lies at the collider.
    pub fn create_voxels(&self, desc: &VoxelsDesc) -> Result<u64> {
        let mut g = VoxelGrid::new(desc.size, desc.cell)?;
        let [x, y, z] = desc.size.map(|n| n as usize);
        if !desc.cells.is_empty() && desc.cells.len() != x * y * z {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("{} cells given for {x} x {y} x {z}", desc.cells.len()),
            ));
        }
        for k in 0..g.chunks() as u32 {
            let mut cells = vec![0; CHUNK_CELLS];
            if !desc.cells.is_empty() {
                let (side, [lo, hi]) = (g.side(), g.bounds(k).map(|at| at.map(|x| x as usize)));
                let wide = hi[0] - lo[0];
                for l in lo[2]..hi[2] {
                    for j in lo[1]..hi[1] {
                        let to = side[0] as usize * (j - lo[1] + side[1] as usize * (l - lo[2]));
                        let from = lo[0] + x * (j + y * l);
                        cells[to..to + wide].copy_from_slice(&desc.cells[from..from + wide]);
                    }
                }
            }
            g.chunks.push(Chunk::new(cells));
        }
        let voxels = &mut lock(&self.shared).voxels;
        voxels.made += 1;
        let handle = HANDLE | voxels.made;
        voxels.grids.insert(handle, Arc::new(g));
        Ok(handle)
    }

    /// Fills the cells from `lo` to `hi`, both included, with `value`, 0 to
    /// empty them; those off the grid are passed over. [`Self::voxel`] answers
    /// so at once; what collides and every query follow at the next step. Boxes,
    /// both ends included, of the cells that are filled or empty now and were
    /// not: in 2D of those alone, in 3D one round them all.
    pub fn fill_voxels(
        &self,
        handle: u64,
        lo: [i32; 3],
        hi: [i32; 3],
        value: u8,
    ) -> Result<Vec<[[i32; 3]; 2]>> {
        let mut shared = lock(&self.shared);
        shared.voxels.get(handle)?;
        let built = has_sim(&shared);
        let g = shared.voxels.grids.get_mut(&handle).expect("just found");
        let g = Arc::make_mut(g);
        let changed = g.fill(lo, hi, value);
        if !built {
            g.edited.clear();
        }
        Ok(changed)
    }

    /// What a cell holds: 0 when empty or off the grid.
    pub fn voxel(&self, handle: u64, at: [i32; 3]) -> Result<u8> {
        Ok(lock(&self.shared).voxels.get(handle)?.get(at))
    }

    /// How many cells a grid has across, up and deep, and a cell's edge.
    pub fn voxels_size(&self, handle: u64) -> Result<([u32; 3], f32)> {
        let shared = lock(&self.shared);
        let g = shared.voxels.get(handle)?;
        Ok((g.size, g.cell))
    }

    /// Which cells from `lo` to before `hi` are filled, x fastest, then y,
    /// then z: none off the grid, or of one that is gone.
    pub fn voxels_filled(&self, handle: u64, lo: [i32; 3], hi: [i32; 3]) -> Vec<bool> {
        let n: [usize; 3] = std::array::from_fn(|i| (hi[i] - lo[i]).max(0) as usize);
        let mut out = vec![false; n[0] * n[1] * n[2]];
        let shared = lock(&self.shared);
        let Ok(g) = shared.voxels.get(handle) else {
            return out;
        };
        let from = lo.map(|x| x.max(0) as u32);
        let past: [u32; 3] = std::array::from_fn(|i| hi[i].clamp(0, g.size[i] as i32) as u32);
        let wide = g.side()[0];
        for z in from[2]..past[2] {
            for y in from[1]..past[1] {
                let row = n[0] * ((y as i32 - lo[1]) as usize + n[1] * (z as i32 - lo[2]) as usize);
                let mut x = from[0];
                while x < past[0] {
                    let (chunk, cell) = g.find([x, y, z]);
                    let run = (wide - x % wide).min(past[0] - x) as usize;
                    let to = row + (x as i32 - lo[0]) as usize;
                    let held = &g.chunks[chunk].cells[cell..cell + run];
                    for (o, v) in out[to..to + run].iter_mut().zip(held) {
                        *o = *v != 0;
                    }
                    x += run as u32;
                }
            }
        }
        out
    }

    /// The cell a world point lies in of the voxels `c` on an entity at
    /// `world`, and what it holds, `None` off the grid.
    pub fn voxel_at(
        &self,
        c: &Collider,
        world: Mat4,
        point: Vec3,
    ) -> Result<([i32; 3], Option<u8>)> {
        if c.shape != SHAPE_VOXELS {
            return Err(Error::new(
                ErrorKind::Invalid,
                "its og.Collider has another shape than voxels",
            ));
        }
        let shared = lock(&self.shared);
        let g = shared.voxels.get(c.mesh)?;
        let (scale, turn, at) = world.to_scale_rotation_translation();
        let local = (turn * c.quaternion).conjugate() * (point - at - turn * (c.offset * scale));
        let mut cell = (local / (scale.abs() * g.cell)).floor().as_ivec3();
        #[cfg(feature = "dim2")]
        if shared.sim2.is_some() {
            cell.z = 0;
        }
        let cell = cell.to_array();
        Ok((cell, g.on(cell).map(|_| g.get(cell))))
    }

    /// How many grids there are.
    pub fn voxel_grids(&self) -> usize {
        lock(&self.shared).voxels.grids.len()
    }

    /// Frees a grid. A collider that still names it fails the next step.
    pub fn destroy_voxels(&self, handle: u64) -> Result<()> {
        let mut shared = lock(&self.shared);
        shared.voxels.get(handle)?;
        shared.voxels.grids.remove(&handle);
        shared.stale_meshes.insert(handle);
        Ok(())
    }
}
