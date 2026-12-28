//! What wheels, feet and bodies have pressed into the ground
//! ([`crate::GroundMark`]), as the terrain's shaders read it
//! (`terrain_marks.wgsl`): one buffer with a grid of blocks about the camera,
//! the cells of those that have marks, each naming the marks that touch it,
//! and the marks themselves. It holds
//! the marks' shapes, never a picture of them, so it costs the same however
//! close the eye is, and its size is fixed.

use glam::{IVec2, Vec2, Vec3, Vec3Swizzles};
use std::cmp::Reverse;
use std::collections::{BTreeMap, VecDeque};

/// A stretch of a mark in soft ground (`og_env::marks`), in the scene's
/// space, its number there, and what is left of its depth, 1 to 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundMark {
    pub id: u64,
    pub mark: og_env::marks::Mark,
    pub kept: f32,
}

/// How far from the camera marks are drawn (m, along x and z).
pub const MARKS_REACH: f32 = 0.5 * (SIDE * BLOCK) as f32 * CELL;

/// The middle of the ground whose marks are drawn for an eye at `eye` (xz):
/// it moves a block at a time, so that from one frame to the next the same
/// marks lie in the same cells.
pub fn marks_middle(eye: Vec2) -> Vec2 {
    let step = BLOCK as f32 * CELL;
    (eye / step).round() * step
}

/// Blocks a side of the grid, cells a side of a block (`MARKS_BLOCK`), and a
/// cell (m): about as wide as a wheel's track, for a pixel asks every mark of
/// its cell whether it reaches there.
const SIDE: usize = 40;
const BLOCK: usize = 16;
const CELL: f32 = 0.5;
const BLOCKS: usize = SIDE * SIDE;
const CELLS: usize = BLOCK * BLOCK;
/// `MARKS_ROUND` and `MARKS_ROUND_MOST` in terrain_marks.wgsl.
const ROUND: f32 = 1.2;
const ROUND_MOST: f32 = 0.15;
/// The most marks drawn, the places for them (one that has gone keeps its own
/// until no block names it), the words of all blocks' cells and names, and
/// the most marks a cell names (its newest).
const MOST: usize = 4096;
const PLACES: usize = MOST + 1024;
const LISTS: usize = BLOCKS * CELLS + 262144;
const DEEP: usize = 32;
/// The words a block's room is a multiple of: what it grows by in place.
const STEP: usize = 64;
/// The cells looked at in a frame to lay blocks again, each block counted
/// as [`EACH`] more, and one block past it: the blocks farthest from the eye
/// wait for the next frame.
const WORK: usize = 8192;
const EACH: usize = 128;
/// The most marks a frame draws more than were drawn there before.
const MORE: usize = 512;
/// `MARKS_HEAD` in terrain_marks.wgsl, a mark's words (its four rows), and
/// where the first mark's begin and the first block's.
const HEAD: usize = 8;
const WORDS: usize = 16;
const ROWS: usize = HEAD + BLOCKS;
const NAMES: usize = ROWS + PLACES * WORDS;
const SIZE: u64 = 4 * (NAMES + LISTS) as u64;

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
    laid: Laid,
}

/// What the buffer holds and is made of. From one frame to the next few marks
/// change: the blocks no change touches stay as they are laid.
struct Laid {
    /// The buffer's words; empty: no marks.
    words: Vec<u32>,
    /// Counts up as the words change, and which did the last time (from,
    /// to), in order.
    version: u64,
    fresh: Vec<[usize; 2]>,
    /// The grid's middle, and the scene's zero in the world.
    middle: Vec2,
    origin: Vec2,
    /// The marks drawn, oldest first, each with its place.
    drawn: VecDeque<(GroundMark, u32)>,
    /// The ground each place's mark lies in, its words' hash, and how many
    /// blocks name it.
    lies: Vec<[Vec2; 2]>,
    hashes: Vec<u64>,
    named: Vec<u32>,
    /// The places no mark has, and those of marks that have gone.
    free: Vec<u32>,
    gone: Vec<u32>,
    /// The blocks about the middle, each where its place in the scene, whole
    /// grids dropped, puts it.
    blocks: Vec<Block>,
    /// Where the rooms blocks have left begin, by their size in [`STEP`]s.
    rooms: BTreeMap<usize, Vec<usize>>,
    touches: Vec<[u32; 2]>,
}

impl Default for Laid {
    fn default() -> Laid {
        Laid {
            words: Vec::new(),
            version: 0,
            fresh: Vec::new(),
            middle: Vec2::NAN,
            origin: Vec2::NAN,
            drawn: VecDeque::new(),
            lies: Vec::new(),
            hashes: Vec::new(),
            named: Vec::new(),
            free: Vec::new(),
            gone: Vec::new(),
            blocks: vec![Block::default(); BLOCKS],
            rooms: BTreeMap::new(),
            touches: Vec::new(),
        }
    }
}

#[derive(Clone)]
struct Block {
    at: IVec2,
    /// Where in the words it begins and what room it has there; 0: no mark
    /// touches it. Its cells, each its first name after them << 8 | how
    /// many, then the names.
    start: usize,
    room: usize,
    /// The places it names, each once.
    names: Vec<u32>,
    due: Due,
    /// How often it was laid a frame or more after its marks changed.
    late: u32,
    waits: bool,
}

/// Whether a block is laid again: `Gone`, only to forget marks.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Due {
    No,
    Gone,
    Changed,
}

impl Default for Block {
    fn default() -> Block {
        Block {
            at: IVec2::MIN,
            start: 0,
            room: 0,
            names: Vec::new(),
            due: Due::No,
            late: 0,
            waits: false,
        }
    }
}

/// Where a mark reaches (xz).
fn ground(row: &[u32]) -> [Vec2; 2] {
    let [x, z, ahead_x, ahead_z, long, _, beside] =
        [0, 1, 2, 3, 4, 5, 6].map(|i| f32::from_bits(row[i]));
    let a = Vec2::new(x, z);
    let b = a + Vec2::new(ahead_x, ahead_z) * long;
    [a.min(b) - beside, a.max(b) + beside]
}

/// The blocks a mark that lies in this ground reaches into, a pixel's width
/// more.
fn reached([lo, hi]: [Vec2; 2]) -> [IVec2; 2] {
    [lo - 0.02, hi + 0.02].map(|p| (p / (BLOCK as f32 * CELL)).floor().as_ivec2())
}

fn index(at: IVec2) -> usize {
    let at = at.rem_euclid(IVec2::splat(SIDE as i32));
    at.y as usize * SIDE + at.x as usize
}

/// A mark's words.
fn row(mark: &GroundMark) -> [u32; WORDS] {
    let GroundMark { mark: m, kept, .. } = *mark;
    let way = m.to.xz() - m.from.xz();
    let ahead = way.normalize_or(Vec2::Y);
    // As far out as its rim lies past its walls: `flare`, then `throws`, as
    // much wider as its tread slid aside, and what lumps move it (the shader).
    let deep = m.sink[0].max(m.sink[1]);
    let aside = |s: Vec2| s.dot(ahead.perp()).abs();
    let heap = (1.0 + 1.4 * aside(m.slide[0]).max(aside(m.slide[1])).min(1.0)).sqrt();
    // How far its walls run out for their height: a smoothstep's steepest.
    let runs = (1.3 / m.slope.clamp(15.0, 80.0).to_radians().tan()).min(4.0);
    let own = runs * deep;
    let trough = match m.tread.pattern & 3 {
        3 => 0.0,
        _ => (ROUND * m.half).min(ROUND_MOST),
    };
    let far = own.max(trough);
    let give = m.half * (0.45 + 0.5 * (1.0 - own / trough.max(1e-4)).clamp(0.0, 1.0));
    let flare = (far - give).max(0.15 * far);
    let beside = m.half + flare + (5.0 * m.rim).clamp(0.03, 0.5) * heap + 0.05;
    let bits = (m.tread.pattern & 3)
        | (u32::from(m.ends[0]) << 2)
        | (u32::from(m.ends[1]) << 3)
        | (((m.print.clamp(0.0, 1.0) * 255.0) as u32) << 8)
        | (((m.clods.clamp(0.0, 0.25) * 1020.0) as u32) << 16)
        | (((runs * 63.75).round() as u32) << 24);
    let slides = m.slide.map(|s| {
        let one = |v: f32| u32::from((v.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8);
        one(s.dot(ahead)) | one(s.dot(ahead.perp())) << 8
    });
    // The tread's pitch and depth, each a share of 4 m.
    let [pitch, cut] = [m.tread.pitch.max(0.01), m.tread.depth * kept]
        .map(|v| ((v / 4.0).clamp(0.0, 1.0) * 65535.0).round() as u32);
    [
        m.from.x.to_bits(),
        m.from.z.to_bits(),
        ahead.x.to_bits(),
        ahead.y.to_bits(),
        way.length().to_bits(),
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
    ]
}

/// Of a few words: thousands of marks may change in a frame.
fn hash(words: &[u32]) -> u64 {
    words.iter().fold(0x9e37_79b9_7f4a_7c15, |h, &w| {
        let h = (h ^ u64::from(w)).wrapping_mul(0xff51_afd7_ed55_8ccd);
        h ^ (h >> 32)
    })
}

/// A place whose mark has gone: it lies where nothing is drawn.
const NOWHERE: [u32; WORDS] = {
    let mut row = [0; WORDS];
    row[0] = 1e9f32.to_bits();
    row[1] = 1e9f32.to_bits();
    row
};

/// The marks' words; none: no marks.
#[derive(Clone, Copy, Default)]
pub(crate) struct MarkWords<'a> {
    pub words: &'a [u32],
    /// Counts up as they change.
    pub version: u64,
    /// Which are others than at the version before (from, to).
    pub fresh: &'a [[usize; 2]],
}

impl MarkWords<'_> {
    /// Writes them at byte `at` of `buffer`, which holds those of version
    /// `held` there.
    pub fn write(&self, queue: &wgpu::Queue, buffer: &wgpu::Buffer, at: u64, held: Option<u64>) {
        let whole = [[0, self.words.len()]];
        let parts = match held {
            Some(held) if held == self.version => return,
            Some(held) if held + 1 == self.version => self.fresh,
            _ => &whole,
        };
        for &[from, to] in parts {
            let bytes = bytemuck::cast_slice(&self.words[from..to]);
            crate::traffic::write_buffer(queue, buffer, at + 4 * from as u64, bytes);
        }
    }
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
            laid: Laid::default(),
        }
    }

    /// As [`Laid::hash`].
    pub fn hash(&self, ground: [Vec3; 2], eye: Vec3, ring: [f32; 2]) -> u64 {
        self.laid.hash(ground, eye, ring)
    }

    /// Whether a mark is drawn in the ground of the box `lo` to `hi`.
    pub fn touch(&self, lo: Vec3, hi: Vec3) -> bool {
        touch(&self.laid.words, lo.xz(), hi.xz())
    }

    /// What it holds, for the lit passes' copy.
    pub fn words(&self) -> MarkWords<'_> {
        MarkWords {
            words: &self.laid.words,
            version: self.laid.version,
            fresh: &self.laid.fresh,
        }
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
            if !self.laid.words.is_empty() {
                crate::traffic::write_buffer(queue, &self.buffer, 0, &[0; 4 * HEAD]);
                self.laid = Laid {
                    version: self.laid.version + 1,
                    ..Laid::default()
                };
            }
            return false;
        }
        let middle = marks_middle(camera.xz());
        let held = self.laid.version;
        if !self.laid.lay(marks, middle, scene.frame.origin.xz()) {
            return false;
        }
        let made = !self.whole;
        if made {
            self.buffer = buffer(device, SIZE);
            self.whole = true;
        }
        let held = (!made).then_some(held);
        self.words().write(queue, &self.buffer, 0, held);
        made
    }
}

/// Whether a mark in `words` ([`Laid::lay`]) touches the ground between `lo` and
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

impl Laid {
    /// Lays `marks` about `middle` (x, z), `origin` being the scene's zero in
    /// the world. False when they are laid so already.
    fn lay(&mut self, marks: &[GroundMark], middle: Vec2, origin: Vec2) -> bool {
        if self.origin != origin {
            *self = Laid {
                version: self.version,
                origin,
                ..Laid::default()
            };
        }
        self.fresh.clear();
        if self.words.is_empty() {
            self.words.resize(NAMES, 0);
            self.fresh.push([0, NAMES]);
        }
        if self.middle != middle {
            self.middle = middle;
            self.centre();
        }
        let (lo, hi) = (middle - MARKS_REACH, middle + MARKS_REACH);
        let stay = |(m, _): &&(GroundMark, u32)| {
            let at = m.mark.to.xz();
            at.cmpge(lo).all() && at.cmple(hi).all()
        };
        let most = MOST.min(self.drawn.iter().filter(stay).count() + MORE);
        self.follow(&nearest(marks, middle, most));
        self.settle();
        if self.fresh.is_empty() {
            return false;
        }
        // Few writes: what lies near together goes as one.
        self.fresh.sort_unstable();
        self.fresh.dedup_by(|b, a| {
            let near = b[0] <= a[1] + 256;
            if near {
                a[1] = a[1].max(b[1]);
            }
            near
        });
        self.version += 1;
        true
    }

    /// The first block of the grid.
    fn first(&self) -> IVec2 {
        let block = BLOCK as f32 * CELL;
        ((self.middle - MARKS_REACH) / block).round().as_ivec2()
    }

    /// Takes the blocks about the middle: those there already stay.
    fn centre(&mut self) {
        let first = self.first();
        // What its noise is laid by: the world's place, short of the 1024 m
        // the noise repeats over.
        let lattice = self.origin.rem_euclid(Vec2::splat(1024.0));
        let block = BLOCK as f32 * CELL;
        let corner = first.as_vec2() * block;
        let head = [corner.x, corner.y, block, SIDE as f32, lattice.x, lattice.y];
        self.words[..6].copy_from_slice(&head.map(f32::to_bits));
        for i in 0..BLOCKS {
            let at = first + IVec2::new((i % SIDE) as i32, (i / SIDE) as i32);
            let k = index(at);
            if self.blocks[k].at != at {
                self.leave(k);
                for name in std::mem::take(&mut self.blocks[k].names) {
                    self.named[name as usize] -= 1;
                }
                self.blocks[k] = Block {
                    at,
                    due: Due::Changed,
                    ..Block::default()
                };
            }
            self.words[HEAD + i] = self.blocks[k].start as u32;
        }
        self.fresh.push([0, ROWS]);
    }

    /// Gives up block `i`'s room.
    fn leave(&mut self, i: usize) {
        let block = &mut self.blocks[i];
        if block.room > 0 {
            let rooms = self.rooms.entry(block.room / STEP).or_default();
            rooms.push(block.start);
        }
        (block.start, block.room) = (0, 0);
    }

    /// A room of `size` words, a multiple of [`STEP`].
    fn room(&mut self, size: usize) -> Option<usize> {
        if let Some(start) = self.rooms.get_mut(&(size / STEP)).and_then(Vec::pop) {
            return Some(start);
        }
        if self.words.len() + size > NAMES + LISTS {
            let held: usize = self.blocks.iter().map(|b| b.room).sum();
            if held + size > LISTS {
                return None;
            }
            self.pack();
        }
        let start = self.words.len();
        self.words.resize(start + size, 0);
        Some(start)
    }

    /// Moves the blocks together, so that what lay between them is room.
    fn pack(&mut self) {
        let first = self.first();
        let mut words = self.words[..NAMES].to_vec();
        for i in 0..BLOCKS {
            let at = first + IVec2::new((i % SIDE) as i32, (i / SIDE) as i32);
            let block = &mut self.blocks[index(at)];
            if block.room > 0 {
                let start = words.len();
                words.extend(&self.words[block.start..][..block.room]);
                block.start = start;
                words[HEAD + i] = start as u32;
            }
        }
        self.words = words;
        self.rooms.clear();
        self.fresh.clear();
        self.fresh.push([0, self.words.len()]);
    }

    /// The blocks in the mark at `place` are laid again.
    fn touched(&mut self, place: u32, due: Due) {
        let [lo, hi] = reached(self.lies[place as usize]);
        let first = self.first();
        let (lo, hi) = (lo.max(first), hi.min(first + SIDE as i32 - 1));
        for z in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let block = &mut self.blocks[index(IVec2::new(x, z))];
                if block.due < due {
                    block.due = due;
                }
            }
        }
    }

    fn set(&mut self, place: u32, row: &[u32; WORDS]) {
        let at = ROWS + place as usize * WORDS;
        self.words[at..at + WORDS].copy_from_slice(row);
        match self.fresh.last_mut() {
            Some(last) if last[1] == at => last[1] = at + WORDS,
            _ => self.fresh.push([at, at + WORDS]),
        }
        self.lies[place as usize] = ground(row);
        self.hashes[place as usize] = hash(row);
    }

    /// Takes `marks`, oldest first, for those drawn until now.
    fn follow(&mut self, marks: &[&GroundMark]) {
        let oldest = marks.first().map_or(u64::MAX, |m| m.id);
        while let Some((_, place)) = self.drawn.pop_front_if(|b| b.0.id < oldest) {
            self.go(place);
        }
        // Mostly the same ones, and new ones after them.
        let both = self.drawn.iter().zip(marks);
        let same = both.take_while(|(b, m)| b.0.id == m.id).count();
        for (i, &mark) in marks[..same].iter().enumerate() {
            let (was, place) = &mut self.drawn[i];
            if *was != *mark {
                let (before, place) = (std::mem::replace(was, *mark), *place);
                self.change(place, mark, Some(&before));
            }
        }
        let mut before = self.drawn.split_off(same).into_iter().peekable();
        for &mark in &marks[same..] {
            while let Some((_, place)) = before.next_if(|b| b.0.id < mark.id) {
                self.go(place);
            }
            let was = before.next_if(|b| b.0.id == mark.id);
            // Those that went may have every place still: as soon as not.
            let Some(place) = was.map(|w| w.1).or_else(|| self.place()) else {
                continue;
            };
            let was = was.map(|w| w.0);
            if was != Some(*mark) {
                self.change(place, mark, was.as_ref());
            }
            self.drawn.push_back((*mark, place));
        }
        for (_, place) in before {
            self.go(place);
        }
    }

    /// `mark` lies at `place`, in `was`'s stead.
    fn change(&mut self, place: u32, mark: &GroundMark, was: Option<&GroundMark>) {
        let elsewhere = was.is_none_or(|w| w.mark != mark.mark);
        if elsewhere && was.is_some() {
            self.touched(place, Due::Changed);
        }
        self.set(place, &row(mark));
        if elsewhere {
            self.touched(place, Due::Changed);
        }
    }

    fn place(&mut self) -> Option<u32> {
        self.free.pop().or_else(|| {
            let place = self.named.len();
            (place < PLACES).then(|| {
                self.lies.push(ground(&NOWHERE));
                self.hashes.push(0);
                self.named.push(0);
                place as u32
            })
        })
    }

    /// The mark at `place` is drawn no more.
    fn go(&mut self, place: u32) {
        self.touched(place, Due::Gone);
        self.set(place, &NOWHERE);
        self.gone.push(place);
    }

    /// Lays the blocks that are due again, the nearest first, as many as a
    /// frame has [`WORK`] for.
    fn settle(&mut self) {
        let mut due: Vec<usize> = (0..BLOCKS)
            .filter(|&i| self.blocks[i].due != Due::No)
            .collect();
        if !due.is_empty() {
            // The marks of each, oldest first.
            let mut asked = vec![u32::MAX; BLOCKS];
            for (n, &i) in due.iter().enumerate() {
                asked[i] = n as u32;
            }
            let mut names = vec![Vec::new(); due.len()];
            let first = self.first();
            for &(_, place) in &self.drawn {
                let [lo, hi] = reached(self.lies[place as usize]);
                let (lo, hi) = (lo.max(first), hi.min(first + SIDE as i32 - 1));
                for z in lo.y..=hi.y {
                    for x in lo.x..=hi.x {
                        if let Some(names) = names.get_mut(asked[index(IVec2::new(x, z))] as usize)
                        {
                            names.push(place);
                        }
                    }
                }
            }
            let block = BLOCK as f32 * CELL;
            let away = |i: &usize| {
                let b = &self.blocks[*i];
                let middle = (b.at.as_vec2() + 0.5) * block;
                let d = middle.distance_squared(self.middle);
                (b.due == Due::Gone, d.to_bits(), *i)
            };
            due.sort_unstable_by_key(away);
            let mut work = 0;
            for &i in &due {
                if work >= WORK {
                    self.blocks[i].waits = true;
                    continue;
                }
                let names = std::mem::take(&mut names[asked[i] as usize]);
                if !names.is_empty() || !self.blocks[i].names.is_empty() {
                    work += EACH + self.lay_block(i, &names);
                }
                self.blocks[i].due = Due::No;
            }
        }
        let (named, free) = (&self.named, &mut self.free);
        self.gone.retain(|&place| {
            let still = named[place as usize] > 0;
            if !still {
                free.push(place);
            }
            still
        });
    }

    /// Lays block `i` with the marks at `names`, oldest first; when the words
    /// have no room for it, it stands empty. The cells it looked at.
    fn lay_block(&mut self, i: usize, names: &[u32]) -> usize {
        let block = &mut self.blocks[i];
        block.late += u32::from(std::mem::take(&mut block.waits));
        for name in block.names.drain(..) {
            self.named[name as usize] -= 1;
        }
        let corner = block.at.as_vec2() * BLOCK as f32 * CELL;
        let most = Vec2::splat(BLOCK as f32 - 1.0);
        let mut counts = [0u32; CELLS];
        let mut work = 0;
        self.touches.clear();
        for &place in names {
            let row = &self.words[ROWS + place as usize * WORDS..][..WORDS];
            let [lo, hi] = self.lies[place as usize].map(|p| p - corner);
            let lo = ((lo - 0.02) / CELL).floor().max(Vec2::ZERO).as_uvec2();
            let hi = ((hi + 0.02) / CELL).floor().min(most).as_uvec2();
            let at = |i: usize| f32::from_bits(row[i]);
            let a = Vec2::new(at(0), at(1)) - corner;
            let (ahead, long) = (Vec2::new(at(2), at(3)), at(4));
            let within = (at(6) + 0.02 + CELL * std::f32::consts::FRAC_1_SQRT_2).powi(2);
            let before = self.touches.len();
            for z in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    work += 1;
                    let off = (Vec2::new(x as f32, z as f32) + 0.5) * CELL - a;
                    let near = ahead * off.dot(ahead).clamp(0.0, long);
                    if near.distance_squared(off) < within {
                        let cell = z * BLOCK as u32 + x;
                        counts[cell as usize] += 1;
                        self.touches.push([cell, place]);
                    }
                }
            }
            if self.touches.len() > before {
                block.names.push(place);
            }
        }
        // Where each cell's names begin after the cells, and how many it has.
        let mut total = 0;
        let mut cells = [0u32; CELLS];
        for (cell, count) in cells.iter_mut().zip(&mut counts) {
            *count = (*count).min(DEEP as u32);
            *cell = total << 8 | *count;
            total += *count;
        }
        let size = match total {
            0 => 0,
            _ => (CELLS + total as usize).next_multiple_of(STEP),
        };
        let at = block.at - self.first();
        if self.blocks[i].room != size {
            self.leave(i);
            if size > 0 {
                match self.room(size) {
                    Some(start) => {
                        (self.blocks[i].start, self.blocks[i].room) = (start, size);
                    }
                    None => self.blocks[i].names.clear(),
                }
            }
            let at = HEAD + at.y as usize * SIDE + at.x as usize;
            self.words[at] = self.blocks[i].start as u32;
            self.fresh.push([at, at + 1]);
        }
        let start = self.blocks[i].start;
        if start == 0 {
            return work;
        }
        let words = &mut self.words[start..][..size];
        words[..CELLS].copy_from_slice(&cells);
        // From the newest on, each cell's names from their end back: what it
        // has no room for is its oldest.
        for &[cell, place] in self.touches.iter().rev() {
            let left = &mut counts[cell as usize];
            if *left > 0 {
                *left -= 1;
                let at = (cells[cell as usize] >> 8) + *left;
                words[CELLS + at as usize] = (ROWS / 4 + place as usize * WORDS / 4) as u32;
            }
        }
        self.fresh.push([start, start + size]);
        for &name in &self.blocks[i].names {
            self.named[name as usize] += 1;
        }
        work
    }

    /// Of the marks drawn in the ground of the box `lo` to `hi`, from
    /// `inner` to `outer` metres off `eye`; 0: none.
    fn hash(&self, [lo, hi]: [Vec3; 2], eye: Vec3, [inner, outer]: [f32; 2]) -> u64 {
        let there = |[from, to]: [Vec2; 2]| {
            let off = from - eye.xz();
            let end = to - eye.xz();
            let nearest = off.max(-end).max(Vec2::ZERO).length_squared();
            let farthest = off.abs().max(end.abs()).length_squared();
            let inside = from.cmple(hi.xz()).all() && to.cmpge(lo.xz()).all();
            inside && nearest <= outer * outer && farthest >= inner * inner
        };
        let mut any = false;
        let mut sum = 0u64;
        for (&lies, hash) in self.lies.iter().zip(&self.hashes) {
            if there(lies) {
                any = true;
                sum = sum.wrapping_add(*hash);
            }
        }
        // A block laid late draws its marks after their words have changed.
        let block = BLOCK as f32 * CELL;
        for b in self.blocks.iter().filter(|b| b.late > 0) {
            let from = b.at.as_vec2() * block;
            if there([from, from + block]) {
                sum = sum.wrapping_add(hash(&[b.at.x as u32, b.at.y as u32, b.late]));
            }
        }
        if !any {
            return 0;
        }
        let world = hash(&[self.origin.x.to_bits(), self.origin.y.to_bits()]);
        sum.wrapping_add(world).max(1)
    }
}

/// The `most` marks nearest to `middle`, oldest first.
fn nearest(marks: &[GroundMark], middle: Vec2, most: usize) -> Vec<&GroundMark> {
    let mut drawn: Vec<&GroundMark> = marks.iter().filter(|m| m.kept > 0.0).collect();
    if drawn.len() > most {
        let away =
            |m: &GroundMark| ((m.mark.from.xz() + m.mark.to.xz()) * 0.5).distance_squared(middle);
        // Of two as far away the newer.
        let mut far: Vec<(f32, Reverse<u64>)> =
            (drawn.iter().map(|m| (away(m), Reverse(m.id)))).collect();
        let order = |a: &(f32, Reverse<u64>), b: &(f32, Reverse<u64>)| {
            a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
        };
        let all = far.clone();
        let (_, first_out, _) = far.select_nth_unstable_by(most, order);
        let mut all = all.iter();
        drawn.retain(|_| all.next().is_some_and(|one| order(one, first_out).is_lt()));
    }
    drawn
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lays `marks` until all are.
    fn settled(laid: &mut Laid, marks: &[GroundMark], eye: Vec2) {
        let middle = marks_middle(eye);
        let frames = (0..99).take_while(|_| laid.lay(marks, middle, Vec2::ZERO));
        assert!(frames.count() < 99);
    }

    fn lay(marks: &[GroundMark], eye: Vec2) -> Vec<u32> {
        let mut laid = Laid::default();
        settled(&mut laid, marks, eye);
        laid.words
    }

    /// Ground whose blocks are taken for unmarked is drawn without its marks.
    #[test]
    fn a_marks_own_ground_is_touched_and_no_other() {
        let marks = [mark(Vec3::new(-20.0, 0.0, 3.0), Vec3::new(12.0, 0.0, 35.0))];
        let words = lay(&marks, Vec2::new(5.3, -7.1));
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

    fn mark(from: Vec3, to: Vec3) -> GroundMark {
        let mark = og_env::marks::Mark {
            from,
            to,
            half: 0.13,
            sink: [0.1, 0.2],
            rim: 0.05,
            tread: Default::default(),
            run: 0.0,
            slide: [Vec2::ZERO; 2],
            print: 0.5,
            clods: 0.05,
            slope: 65.0,
            ends: [true; 2],
            laid: 0.0,
            recovery: 0.0,
            snowed: 0.0,
        };
        GroundMark {
            id: 0,
            mark,
            kept: 1.0,
        }
    }

    /// Every cell's marks, as the shader reads them.
    fn named(words: &[u32]) -> Vec<(usize, &[u32])> {
        let blocks = (0..BLOCKS).filter(|b| words[HEAD + b] != 0);
        let cells = blocks.flat_map(|b| (0..CELLS).map(move |c| (b, c)));
        let names = cells.flat_map(|(b, c)| {
            let block = words[HEAD + b] as usize;
            let cell = words[block + c] as usize;
            (0..cell & 255).map(move |k| (b * CELLS + c, block + CELLS + (cell >> 8) + k))
        });
        let row = |at: usize| &words[words[at] as usize * 4..][..WORDS];
        names.map(|(cell, at)| (cell, row(at))).collect()
    }

    #[test]
    fn what_a_frame_changes_is_laid_as_if_anew() {
        // Laps round a small yard: more marks to a cell than it names.
        let on = |i: usize| {
            let (s, c) = og_core::math::sin_cos(i as f32 * 0.4);
            Vec3::new(c * 7.0 + 60.0 * (i % 7 / 6) as f32, 0.0, s * 9.0)
        };
        let numbered = |id: usize| GroundMark {
            id: id as u64,
            ..mark(on(id), on(id + 1))
        };
        let mut marks: Vec<_> = (0..4500).map(numbered).collect();
        let mut laid = Laid::default();
        let mut eye = Vec2::ZERO;
        for frame in 0..40 {
            // Not each frame lays all that is due.
            laid.lay(&marks, marks_middle(eye), Vec2::ZERO);
            if frame % 8 == 7 {
                settled(&mut laid, &marks, eye);
                assert!(named(&laid.words) == named(&lay(&marks, eye)), "{frame}");
            }
            // One grows, one fades, one begins, the oldest go, the eye moves.
            let late = marks.len() - 2;
            marks[late].mark.to.x += 0.7;
            marks[late - 40].kept *= 0.5;
            marks.push(numbered(4500 + frame));
            marks.drain(..frame * 3);
            eye.x += if frame == 20 { -170.0 } else { 3.0 };
        }
    }

    #[test]
    fn a_frame_lays_no_more_than_its_share() {
        let at = |i: usize| Vec3::new((i % 64) as f32 * 3.0 - 96.0, 0.0, (i / 64) as f32 - 32.0);
        let marks: Vec<_> = (0..MOST)
            .map(|i| GroundMark {
                id: i as u64,
                ..mark(at(i), at(i) + Vec3::X * 4.0)
            })
            .collect();
        let mut laid = Laid::default();
        assert!(laid.lay(&marks, Vec2::ZERO, Vec2::ZERO));
        // The nearest first.
        let here = |laid: &Laid, x: f32| touch(&laid.words, Vec2::splat(x), Vec2::splat(x + 1.0));
        assert!(here(&laid, 0.0) && !here(&laid, 30.0));
        let hash = |laid: &Laid| {
            let all = [Vec3::splat(-99.0), Vec3::splat(99.0)];
            laid.hash(all, Vec3::ZERO, [0.0, 99.0])
        };
        let before = hash(&laid);
        settled(&mut laid, &marks, Vec2::ZERO);
        assert!(here(&laid, 30.0));
        assert_ne!(
            hash(&laid),
            before,
            "what was made of ground laid since stays old"
        );
    }

    #[test]
    fn ground_is_made_again_for_its_own_marks_alone() {
        let hash = |marks: &[GroundMark]| {
            let mut laid = Laid::default();
            settled(&mut laid, marks, Vec2::ZERO);
            let all = [Vec3::splat(-99.0), Vec3::splat(99.0)];
            laid.hash(all, Vec3::ZERO, [8.0, 40.0])
        };
        let at = |x: f32| GroundMark {
            id: x as u64,
            ..mark(Vec3::new(x, 0.0, 0.0), Vec3::new(x + 1.0, 0.0, 0.0))
        };
        let own = hash(&[at(20.0)]);
        assert_ne!(own, 0);
        assert_eq!(hash(&[at(2.0), at(20.0), at(60.0)]), own);
        assert_ne!(hash(&[at(7.5), at(20.0)]), own);
        assert_eq!(hash(&[at(2.0)]), 0);
    }
}
