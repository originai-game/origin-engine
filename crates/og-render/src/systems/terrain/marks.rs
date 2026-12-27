//! What wheels, feet and bodies have pressed into the ground
//! ([`crate::GroundMark`]), as the terrain's shaders read it
//! (`terrain_marks.wgsl`): one buffer with a grid of blocks about the camera,
//! the cells of those that have marks, each naming the marks that touch it,
//! and the marks themselves. It holds
//! the marks' shapes, never a picture of them, so it costs the same however
//! close the eye is, and its size is fixed.

use glam::{Vec2, Vec3, Vec3Swizzles};

/// A stretch of a mark in soft ground (`og_env::marks`), in the scene's
/// space, and what is left of its depth, 1 to 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundMark {
    pub mark: og_env::marks::Mark,
    pub kept: f32,
}

/// How far from the camera marks are drawn (m, along x and z).
pub const MARKS_REACH: f32 = 0.5 * (SIDE * BLOCK) as f32 * CELL;

/// Blocks a side of the grid, cells a side of a block (`MARKS_BLOCK`), and a
/// cell (m): about as wide as a wheel's track, for a pixel asks every mark of
/// its cell whether it reaches there.
const SIDE: usize = 40;
const BLOCK: usize = 16;
const CELL: f32 = 0.5;
/// The most marks drawn, the entries their cells hold together, and the most
/// a cell names (its newest).
const MOST: usize = 4096;
const ENTRIES: usize = 131072;
const DEEP: usize = 32;
/// `MARKS_HEAD` in terrain_marks.wgsl, and a mark's words (its four rows).
const HEAD: usize = 8;
const WORDS: usize = 16;
const BLOCKS: usize = SIDE * SIDE;
const SIZE: u64 = 4 * (HEAD + BLOCKS * (1 + BLOCK * BLOCK) + ENTRIES + MOST * WORDS) as u64;

/// The reader for the corner cache's module, which binds the buffer there.
pub(super) fn corners_wgsl(group: u32, binding: u32) -> String {
    format!(
        "@group({group}) @binding({binding}) var<storage, read> marks_data: array<vec4<u32>>;\n\
         fn marks_first() -> u32 {{ return 0u; }}\n\
         fn mark_row(row: u32) -> vec4<u32> {{ return marks_data[row]; }}\n{}",
        wgsl!("terrain_marks.wgsl")
    )
}

/// The reader for the lit modules: the words again, in the decals' buffer of
/// their effect group (`DecalBuffers::write`), as the storage buffers a lit
/// pipeline may bind are spent.
pub(super) fn lit_wgsl() -> String {
    format!(
        "fn marks_first() -> u32 {{ return decal_data[0].z; }}\n\
         fn mark_row(row: u32) -> vec4<u32> {{ return decal_data[row]; }}\n{}",
        wgsl!("terrain_marks.wgsl")
    )
}

/// The buffer: its head alone until there are marks to draw.
pub(crate) struct MarksBuffer {
    pub buffer: wgpu::Buffer,
    whole: bool,
    /// What it holds, for the lit passes' copy; empty: no marks.
    pub words: Vec<u32>,
    /// Of what it holds; 0: no marks.
    pub hash: u64,
}

fn buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some("terrain marks"),
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    )
}

impl MarksBuffer {
    pub fn new(device: &wgpu::Device) -> MarksBuffer {
        MarksBuffer {
            buffer: buffer(device, 4 * HEAD as u64),
            whole: false,
            words: Vec::new(),
            hash: 0,
        }
    }

    /// Whether a mark is drawn in the ground of the box `lo` to `hi`.
    pub fn touch(&self, lo: Vec3, hi: Vec3) -> bool {
        touch(&self.words, lo.xz(), hi.xz())
    }

    /// Lays the scene's marks about `camera`. True when the buffer is another
    /// one than before: what binds it is made again.
    pub fn write(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
        camera: Vec3,
    ) -> bool {
        let marks = &scene.world.ground_marks;
        if marks.is_empty() {
            if self.hash != 0 {
                crate::traffic::write_buffer(queue, &self.buffer, 0, &[0; 4 * HEAD]);
                self.words.clear();
                self.hash = 0;
            }
            return false;
        }
        self.words = lay(marks, camera.xz(), scene.frame.origin.xz());
        let bytes = bytemuck::cast_slice(&self.words);
        let hash = super::renderer::hash_bytes(&[bytes]).max(1);
        if hash == self.hash {
            return false;
        }
        self.hash = hash;
        let made = !self.whole;
        if made {
            self.buffer = buffer(device, SIZE);
            self.whole = true;
        }
        crate::traffic::write_buffer(queue, &self.buffer, 0, bytes);
        made
    }
}

/// Whether a mark in `words` ([`lay`]) touches the ground between `lo` and
/// `hi` (x, z).
fn touch(words: &[u32], lo: Vec2, hi: Vec2) -> bool {
    if words.is_empty() {
        return false;
    }
    let corner = Vec2::new(f32::from_bits(words[0]), f32::from_bits(words[1]));
    let most = (SIDE * BLOCK) as f32 - 1.0;
    let [lo, hi] = [lo, hi].map(|p| ((p - corner) / CELL).floor());
    if lo.max_element() > most || hi.min_element() < 0.0 {
        return false;
    }
    let lo = lo.max(Vec2::ZERO).to_array().map(|v| v as usize);
    let hi = hi.min(Vec2::splat(most)).to_array().map(|v| v as usize);
    // The cells of block `b` along an axis that lie between.
    let cells = |b: usize, k: usize| {
        lo[k].max(b * BLOCK) - b * BLOCK..=hi[k].min(b * BLOCK + BLOCK - 1) - b * BLOCK
    };
    (lo[1] / BLOCK..=hi[1] / BLOCK).any(|bz| {
        (lo[0] / BLOCK..=hi[0] / BLOCK).any(|bx| {
            let block = words[HEAD + bz * SIDE + bx] as usize;
            block != 0
                && cells(bz, 1)
                    .any(|z| cells(bx, 0).any(|x| words[block + z * BLOCK + x] & 255 != 0))
        })
    })
}

/// The buffer's words for `marks` about `eye` (x, z), `origin` being the
/// scene's zero in the world.
fn lay(marks: &[GroundMark], eye: Vec2, origin: Vec2) -> Vec<u32> {
    // It moves with the eye two metres at a time: what caches the ground makes it
    // again then.
    const MOVES: f32 = 2.0;
    let corner = (eye / MOVES).floor() * MOVES - Vec2::splat(MARKS_REACH);
    let most = (SIDE * BLOCK) as f32 - 1.0;
    let away = |m: &GroundMark| {
        let (a, b) = (m.mark.from.xz(), m.mark.to.xz());
        ((a + b) * 0.5).distance_squared(eye)
    };
    // The nearest, still oldest first.
    let mut drawn: Vec<usize> = (0..marks.len()).filter(|&i| marks[i].kept > 0.0).collect();
    if drawn.len() > MOST {
        drawn.sort_by(|&a, &b| away(&marks[a]).total_cmp(&away(&marks[b])));
        drawn.truncate(MOST);
        drawn.sort_unstable();
    }
    // Each block's place among those with cells, from 1, and their cells.
    let mut blocks = vec![0; BLOCKS];
    let mut cells: Vec<Vec<u32>> = Vec::new();
    let mut rows = Vec::with_capacity(drawn.len() * WORDS);
    for (n, &i) in drawn.iter().enumerate() {
        let GroundMark { mark: m, kept } = marks[i];
        let (a, b) = (m.from.xz() - corner, m.to.xz() - corner);
        // As far out as its rim lies past its walls (`throws` and `flare` in
        // the shader).
        let beside =
            m.half + 0.6 * m.sink[0].max(m.sink[1]) + 1.6 * (5.0 * m.rim).clamp(0.03, 0.5) + 0.08;
        // A pixel's width more.
        let reach = Vec2::splat(beside + 0.02);
        let lo = ((a.min(b) - reach) / CELL).floor().max(Vec2::ZERO);
        let hi = ((a.max(b) + reach) / CELL).floor();
        let hi = hi.min(Vec2::splat(most));
        for z in lo.y as i32..=hi.y as i32 {
            for x in lo.x as i32..=hi.x as i32 {
                let middle = (Vec2::new(x as f32, z as f32) + 0.5) * CELL;
                let t = (middle - a).dot(b - a) / (b - a).length_squared().max(1e-9);
                let near = a + (b - a) * t.clamp(0.0, 1.0);
                if near.distance(middle) < reach.x + CELL * std::f32::consts::FRAC_1_SQRT_2 {
                    let (z, x) = (z as usize, x as usize);
                    let block = &mut blocks[z / BLOCK * SIDE + x / BLOCK];
                    if *block == 0 {
                        cells.resize(cells.len() + BLOCK * BLOCK, Vec::new());
                        *block = cells.len() / (BLOCK * BLOCK);
                    }
                    let at = (*block - 1) * BLOCK * BLOCK + z % BLOCK * BLOCK + x % BLOCK;
                    cells[at].push(n as u32);
                }
            }
        }
        let way = b - a;
        let long = way.length();
        let ahead = way.normalize_or(Vec2::Y);
        let bits = (m.tread.pattern & 3)
            | (u32::from(m.ends[0]) << 2)
            | (u32::from(m.ends[1]) << 3)
            | (((m.print.clamp(0.0, 1.0) * 255.0) as u32) << 8)
            | (((m.clods.clamp(0.0, 0.25) * 1020.0) as u32) << 16);
        let slides = m.slide.map(|s| {
            let one = |v: f32| u32::from((v.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8);
            one(s.dot(ahead)) | one(s.dot(ahead.perp())) << 8
        });
        // The tread's pitch and depth, each a share of 4 m.
        let [pitch, cut] = [m.tread.pitch.max(0.01), m.tread.depth * kept]
            .map(|v| ((v / 4.0).clamp(0.0, 1.0) * 65535.0).round() as u32);
        rows.extend([
            m.from.x.to_bits(),
            m.from.z.to_bits(),
            ahead.x.to_bits(),
            ahead.y.to_bits(),
            long.to_bits(),
            m.half.max(1e-3).to_bits(),
            beside.to_bits(),
            (m.rim * kept).to_bits(),
            (m.sink[0] * kept).to_bits(),
            (m.sink[1] * kept).to_bits(),
            m.from.y.to_bits(),
            m.to.y.to_bits(),
            m.run.to_bits(),
            pitch | cut << 16,
            bits,
            slides[0] | slides[1] << 16,
        ]);
    }
    // What its noise is laid by: the world's place, short of the 1024 m the
    // noise repeats over.
    let lattice = origin.rem_euclid(Vec2::splat(1024.0));
    let list_at = HEAD + BLOCKS + cells.len();
    let mut words = vec![
        corner.x.to_bits(),
        corner.y.to_bits(),
        (BLOCK as f32 * CELL).to_bits(),
        (SIDE as f32).to_bits(),
        lattice.x.to_bits(),
        lattice.y.to_bits(),
        list_at as u32,
        0,
    ];
    words.extend(blocks.iter().map(|&b| match b {
        0 => 0,
        b => (HEAD + BLOCKS + (b - 1) * BLOCK * BLOCK) as u32,
    }));
    let mut list: Vec<u32> = Vec::with_capacity(ENTRIES);
    for cell in &cells {
        let newest = &cell[cell.len().saturating_sub(DEEP)..];
        let count = newest.len().min(ENTRIES - list.len());
        words.push((list.len() as u32) << 8 | count as u32);
        list.extend(&newest[newest.len() - count..]);
    }
    list.resize(list.len().next_multiple_of(4), 0);
    let first = (list_at + list.len()) as u32 / 4;
    words.extend(list.iter().map(|n| first + n * WORDS as u32 / 4));
    words.extend(rows);
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ground whose blocks are taken for unmarked is drawn without its marks.
    #[test]
    fn a_marks_own_ground_is_touched_and_no_other() {
        let mark = og_env::marks::Mark {
            from: Vec3::new(-20.0, 0.0, 3.0),
            to: Vec3::new(12.0, 0.0, 35.0),
            half: 0.13,
            sink: [0.1, 0.2],
            rim: 0.05,
            tread: Default::default(),
            run: 0.0,
            slide: [Vec2::ZERO; 2],
            print: 0.5,
            clods: 0.05,
            ends: [true; 2],
            laid: 0.0,
            recovery: 0.0,
            snowed: 0.0,
        };
        let marks = [GroundMark { mark, kept: 1.0 }];
        let words = lay(&marks, Vec2::new(5.3, -7.1), Vec2::ZERO);
        let around = |x: f32, z: f32, half: f32| {
            let (at, half) = (Vec2::new(x, z), Vec2::splat(half));
            touch(&words, at - half, at + half)
        };
        for i in 0..=64 {
            let at = i as f32 * 0.5;
            // On it, and on its rim to the right of it.
            assert!(around(-20.0 + at, 3.0 + at, 0.01), "{at} m along x");
            assert!(around(-19.8 + at, 2.8 + at, 0.01), "{at} m along x");
            assert!(!around(-17.0 + at, 0.0 + at, 0.5), "{at} m along x");
        }
        // Blocks wider than the mark is long, up to and past the grid's edge.
        assert!(around(0.0, 0.0, 400.0));
        assert!(!around(-90.0, -60.0, 40.0));
        assert!(!around(900.0, 0.0, 50.0));
        assert!(!touch(&[], Vec2::ZERO, Vec2::ONE));
    }
}
