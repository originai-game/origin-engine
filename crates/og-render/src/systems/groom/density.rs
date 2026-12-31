//! The hair between a point and a light: a coat's drawn strands are counted
//! into a grid on its own axes whenever they move and summed along ±x, ±y
//! and ±z (strands_density.wgsl). The coats' own pipelines read it
//! (coat.wgsl) for how much light comes through the hair and how it scatters
//! on its way. Beside them, for every block of eight cells, is how open each
//! eighth of all ways is between the skin and the contacts. Every instance of
//! a coat reads the one grid of its mesh.
//!
//! What reaches a coat differs by instance, and is found for its cells rather
//! than at each pixel (coat_light.wgsl): how many strands the sun and each lamp
//! cross on their way there, whenever they or it move, and the irradiance
//! field's light in a few of them, each frame once it is relit. A lamp that
//! moves has only its own light found again.
//!
//! The grids lie in the irradiance field's buffer after its probes, as the
//! storage buffers a lit pipeline may bind are spent: a table ([`table`]),
//! then the cells of each coat the scene draws ([`records`]), then the light
//! of each instance. The more it
//! draws, and the less the device binds at once, the coarser all their grids
//! ([`Sides`]). Where even the coarsest do not fit, the coats that look
//! largest keep theirs ([`keep_largest`]) and the rest are lit as if no hair
//! were round them. A grid is no finer than the screen shows ([`shown`]), so
//! hair far off costs little to move: it leaves the rest of its room unused.
//! The cells are laid along each axis as the coat reaches along it ([`Fitted`]):
//! a pelt a hand thick would leave nearly all of a cube empty. A grid's cell
//! grows in steps with the coat, so hair that moves does not shimmer.

use super::strands::{StrandCoat, StrandMesh, StrandPipelines};
use crate::field::Field;
use crate::{Deferred, traffic};
use glam::{IVec3, Mat4, Vec3, Vec4};
use og_core::capsule::Capsule;
use std::cell::Cell;

pub(super) const WGSL: &str = wgsl!("strands_density.wgsl");

/// The grids' own compute.
pub(super) fn source() -> String {
    [crate::COAT_CODE_WGSL, WGSL].concat()
}

/// What reaches each instance.
pub(super) fn light_source() -> String {
    [
        wgsl!("common.wgsl"),
        wgsl!("gi_common.wgsl"),
        wgsl!("gi_sample.wgsl"),
        crate::COAT_CODE_WGSL,
        crate::COAT_GRID_WGSL,
        wgsl!("coat_light.wgsl"),
    ]
    .concat()
}

/// The vec4 an instance has in the table (coat.wgsl `coat_row`).
const ROWS: usize = 9;
/// Where its contacts start.
const FIRST_CONTACT: usize = 1;

/// The hairs a light crosses in a metre across a drawn strand, which stands
/// for a lock of them as wide: each 80 µm across (hair.wgsl), half filling
/// it, over its mean width on the way to its tip, 0.8 of its root's.
const HAIRS_PER_METRE: f32 = 0.8 * 0.5 / 80e-6;

/// A coat the scene draws this frame.
pub(crate) struct CoatAt<'a> {
    /// Its mesh's slot.
    pub slot: usize,
    pub mesh: &'a StrandMesh,
    pub capsules: &'a [Capsule],
    /// Its strands' centre and half extent, in its own space.
    pub bounds: (Vec3, Vec3),
    /// Where the scene draws it, once or more.
    pub transforms: Vec<Mat4>,
}

impl CoatAt<'_> {
    /// How many pixels of a view `height` tall it covers across, where it
    /// looks largest.
    fn covers(&self, camera: &crate::Camera, height: f32) -> f32 {
        let across = |m: &Mat4| {
            let (centre, half) = boxed(self.bounds, *m);
            let per_unit = crate::lod::pixels_per_unit(camera, centre, half.length(), height);
            2.0 * half.max_element() * per_unit
        };
        self.transforms.iter().map(across).fold(0.0, f32::max)
    }
}

/// The sides in cells of the cubes kept for `coats` coats drawn `instances`
/// times under `lamps` lamps: a coat's grid, and an instance's of the sun, of
/// each lamp and of the irradiance field's light. All but the last are multiples
/// of 8, and hold as many cells however those are laid ([`Fitted`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sides {
    coat: usize,
    sun: usize,
    lamp: usize,
    light: usize,
}

impl Sides {
    /// The coarsest there are.
    const LEAST: Sides = Sides {
        coat: 8,
        sun: 8,
        lamp: 8,
        light: 4,
    };

    /// The finest that fit `room` vec4; the coarsest if none do.
    fn fitting([coats, instances, lamps]: [usize; 3], room: usize) -> Sides {
        let of = |many: usize| match many {
            0..=8 => 64,
            9..=64 => 32,
            65..=512 => 16,
            _ => 8,
        };
        let coat = of(coats);
        let mut sides = Sides {
            coat,
            sun: coat.min(of(instances)),
            lamp: coat.min(of(instances * lamps).min(32)),
            light: if instances <= 64 { 8 } else { 4 },
        };
        while sides.coat > 8 && sides.vec4s(coats, instances, lamps) > room {
            sides.coat /= 2;
            sides.sun = sides.sun.min(sides.coat);
            sides.lamp = sides.lamp.min(sides.coat);
        }
        if sides.vec4s(coats, instances, lamps) > room {
            sides = Sides::LEAST;
        }
        sides
    }

    fn vec4s(self, coats: usize, instances: usize, lamps: usize) -> usize {
        let lit = self.sunlight() + self.gathered() + lamps * self.lamplight();
        coats * records(self.coat) + instances * lit
    }

    /// The vec4 an instance has of the sun: one for two cells.
    fn sunlight(self) -> usize {
        self.sun.pow(3) / 2
    }

    /// And of a lamp.
    fn lamplight(self) -> usize {
        self.lamp.pow(3) / 2
    }

    /// And of the field's light: a gather a cell.
    fn gathered(self) -> usize {
        4 * self.light.pow(3)
    }
}

/// The least pixels a cell of a coat's grid covers across, unless it is of the
/// coarsest.
const CELL_PIXELS: f32 = 3.0;

/// The side of the cube whose cells a coat that covers `pixels` across is
/// given, `most` at most, where that lays `along` cells down its longest axis;
/// it `held` one before, which it keeps until it looks a fifth smaller.
fn shown(most: usize, pixels: f32, held: Option<usize>, along: impl Fn(usize) -> f32) -> usize {
    let mut side = most;
    while side > Sides::LEAST.coat {
        let keep = if held == Some(side) { 0.8 } else { 1.0 };
        if pixels >= keep * CELL_PIXELS * along(side) {
            break;
        }
        side /= 2;
    }
    side
}

/// Of how many strands, each of which stands for `skin` (m²), one is counted
/// into a grid of `side` with cells of `cell`, for all of them: each cell holds so
/// many more of a coarse one, and eight roots to a cell's face are enough. They
/// lie on the skin in no order.
fn counted(hairs: usize, skin: f32, side: usize, cell: f32) -> usize {
    let spare = (cell * cell / (8.0 * skin.max(1e-12))) as usize;
    ((64 / side).pow(2).max(spare.min(4)))
        .min(hairs / 2000)
        .max(1)
}

/// The vec4 a grid takes: one a cell for the strands crossed from it, those it
/// holds itself and how far under the skin it is, then one a block for how
/// open the ways from it are.
fn records(side: usize) -> usize {
    side.pow(3) + side.pow(3) / 8
}

/// The most shares the blocks of a grid are sheltered in, and the most frames
/// that takes.
const SHARES: u32 = 24;
const SHELTER_FRAMES: u32 = 16;

/// What a grid's cells tell of its `blocks`: how many hold skin, then whether
/// each holds a strand (strands_density.wgsl `told`).
fn told_bytes(blocks: usize) -> usize {
    (4 + 4 * blocks).next_multiple_of(16)
}

/// The most cells a grid has along an axis (coat_code.wgsl `COAT_LONGEST`).
const LONGEST: usize = 192;

/// A coat's grid: its corner, its cell (m) and its sides in cells, multiples
/// of 4 (coat_code.wgsl `coat_sides`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fitted {
    corner: Vec3,
    cell: f32,
    sides: [usize; 3],
}

/// `sides` in one number a float holds exactly.
fn packed([x, y, z]: [usize; 3]) -> f32 {
    ((x + 64 * y + 4096 * z) / 4) as f32
}

/// The sides that hold a box of half extent `half` in cells of `cell`: one to
/// spare on each side, one for the corner's rounding, and a little room for
/// hair to swing in.
fn holding(half: Vec3, cell: f32) -> [usize; 3] {
    let side = |half: f32| ((2.0 * half / cell + 3.0) / 0.94 - 1e-3).ceil() as usize;
    half.to_array().map(|h| side(h).next_multiple_of(4).max(8))
}

/// The finest cell a coat needs: a twelfth of its strands' length, as short
/// hair lies that much thinner on the skin and a lamp's light is followed cell
/// by cell. Two strands grow in each at least, or the skin would let light
/// through between them.
fn finest_cell(coat: &StrandCoat) -> f32 {
    (coat.length / 12.0).max((2.0 * coat.skin).sqrt())
}

/// The cell of a cube of `side` round a box of half extent `half`.
fn cube_cell(half: Vec3, side: usize) -> f32 {
    2.0 * half.max_element().max(1e-4) / (0.94 * side as f32 - 3.0)
}

/// The finest cell, of eight steps an octave and `finest` at least, whose grid
/// round a box of half extent `half` has no more than a cube of `side` has.
fn cell_for(half: Vec3, side: usize, finest: f32) -> f32 {
    let fits = |step: i32| {
        let sides = holding(half, (step as f32 / 8.0).exp2());
        sides.iter().all(|n| *n <= LONGEST) && sides.iter().product::<usize>() <= side.pow(3)
    };
    // Never coarser than the cube, which always fits.
    let coarsest = (8.0 * cube_cell(half, side).log2()).ceil() as i32;
    let mut step = coarsest;
    while step > coarsest - 32 && fits(step - 1) && ((step - 1) as f32 / 8.0).exp2() >= finest {
        step -= 1;
    }
    (step as f32 / 8.0).exp2()
}

impl Fitted {
    /// The grid of no more cells than a cube of `side` round the box `bounds`
    /// (centre, half extent): `held`, while it holds the box and its cell
    /// is no coarser than a cube's. Hair that has left its grid is given room to
    /// swing on, and keeps that it had.
    fn new((centre, half): (Vec3, Vec3), side: usize, finest: f32, held: Option<Self>) -> Self {
        let (mut centre, mut half) = (centre, half);
        if let Some(held) = held {
            let most = Vec3::from_array(held.sides.map(|n| n as f32)) - 0.5;
            let lo = (centre - half - held.corner) / held.cell;
            let hi = (centre + half - held.corner) / held.cell;
            half += 0.1 * half.max_element();
            let coarsest = 1.2 * cube_cell(half, side);
            if lo.min_element() >= 0.5 && hi.cmple(most).all() && held.cell < coarsest {
                return held;
            }
            let lo = (centre - half).min(held.corner + held.cell);
            let hi = (centre + half).max(held.corner + (most - 0.5) * held.cell);
            if cell_for(0.5 * (hi - lo), side, finest) < coarsest {
                (centre, half) = (0.5 * (lo + hi), 0.5 * (hi - lo));
            }
        }
        let cell = cell_for(half, side, finest);
        let sides = holding(half, cell);
        let across = Vec3::from_array(sides.map(|n| n as f32));
        let corner = (centre / cell - 0.5 * across).round() * cell;
        Self {
            corner,
            cell,
            sides,
        }
    }

    fn cells(&self) -> usize {
        self.sides.iter().product()
    }

    /// Its blocks along each axis (coat_code.wgsl `coat_bunch`).
    fn blocks(&self) -> [usize; 3] {
        let longest = self.sides.into_iter().max().unwrap_or(0);
        self.sides.map(|n| n / if longest > 96 { 4 } else { 2 })
    }

    /// The sides of a grid over the same box of no more cells than a cube of
    /// `side`.
    fn coarser(&self, side: usize) -> [usize; 3] {
        let mut sides = self.sides;
        let mut share = 1.0;
        while sides.iter().product::<usize>() > side.pow(3) {
            share *= 0.95;
            sides = (self.sides).map(|n| ((n as f32 * share) as usize / 4 * 4).max(4));
        }
        sides
    }
}

fn buckets(instances: usize) -> usize {
    (4 * instances).next_power_of_two()
}

/// The vec4 kept for the table: in steps, as a field that grows is made anew.
fn table_vec4s(instances: usize, contacts: usize) -> usize {
    (1 + (ROWS + 8) * instances + buckets(instances) + 2 * contacts)
        .next_power_of_two()
        .max(256)
}

/// The most vec4 the table and the grids take: the table numbers them in
/// floats.
const MOST: usize = 1 << 24;

/// The least vec4 `coats` coats drawn `instances` times with `contacts`
/// contacts take under `lamps` lamps.
fn least([coats, instances, contacts]: [usize; 3], lamps: usize) -> usize {
    table_vec4s(instances, contacts) + Sides::LEAST.vec4s(coats, instances, lamps)
}

/// Leaves out of `coats` the instances whose grids `room` vec4 do not hold at
/// their coarsest under `lamps` lamps, those that look smallest from `eye` first.
pub(crate) fn keep_largest(coats: &mut Vec<CoatAt>, lamps: usize, eye: Vec3, room: usize) {
    let sizes: Vec<_> = (coats.iter())
        .map(|c| {
            let size = |m: &Mat4| {
                let (centre, half) = boxed(c.bounds, *m);
                half.length() / centre.distance(eye).max(1e-3)
            };
            (c.transforms.iter().map(size).collect(), c.capsules.len())
        })
        .collect();
    for (coat, kept) in coats.iter_mut().zip(largest(&sizes, lamps, room)) {
        let mut kept = kept.into_iter();
        coat.transforms.retain(|_| kept.next() == Some(true));
    }
    coats.retain(|c| !c.transforms.is_empty());
}

/// Which instances of `coats` (how large each looks, and the coat's contacts)
/// `room` vec4 hold: all of them, or the largest.
fn largest(coats: &[(Vec<f32>, usize)], lamps: usize, room: usize) -> Vec<Vec<bool>> {
    let room = room.min(MOST);
    let instances = coats.iter().map(|c| c.0.len()).sum();
    let contacts = coats.iter().map(|c| c.1).sum();
    let all = least([coats.len(), instances, contacts], lamps) <= room;
    let mut kept: Vec<_> = coats.iter().map(|c| vec![all; c.0.len()]).collect();
    if all {
        return kept;
    }
    let mut order: Vec<_> = (coats.iter().enumerate())
        .flat_map(|(k, c)| c.0.iter().enumerate().map(move |(i, size)| (*size, k, i)))
        .collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut taken = [0; 3];
    let mut held = vec![false; coats.len()];
    for (_, k, i) in order {
        taken[1] += 1;
        if !std::mem::replace(&mut held[k], true) {
            taken[0] += 1;
            taken[2] += coats[k].1;
        }
        if least(taken, lamps) > room {
            break;
        }
        kept[k][i] = true;
    }
    kept
}

/// Which bucket holds the coats round the world's block `c` (coat.wgsl).
fn bucket(c: IVec3, buckets: usize) -> usize {
    let h =
        c.x.wrapping_mul(73_856_093) ^ c.y.wrapping_mul(19_349_663) ^ c.z.wrapping_mul(83_492_791);
    let h = h as u32;
    (h ^ (h >> 15)) as usize & (buckets - 1)
}

/// An instance's grid and contacts, for [`table`].
struct Placed {
    transform: Mat4,
    bounds: (Vec3, Vec3),
    /// The grid's corner and cell, its first record and its sides.
    grid: [f32; 6],
    /// The hairs a light crosses in one of its strands.
    hairs: f32,
    /// Its contacts' first row among all and how many it has.
    contacts: (usize, usize),
    /// Its sunlight's first record and sides, and its gathered light's and side.
    lit: [f32; 4],
    /// Its first lamp's first record, their sides and how many vec4 on each
    /// next one's is.
    lamps: [f32; 4],
}

/// What coat.wgsl finds a coat by: how many buckets there are, where they
/// start, how many blocks of the world a metre holds and where the first
/// instance's rows are; the contacts, two
/// rows each in their coat's space; [`ROWS`] rows an instance; the buckets
/// (how many instances reach a block, and where they are listed); the lists,
/// four a row. Rows are counted from the table's own.
fn table(placed: &[Placed], contacts: &[[f32; 4]]) -> Vec<[f32; 4]> {
    let boxes: Vec<_> = placed
        .iter()
        .map(|p| boxed(p.bounds, p.transform))
        .collect();
    let widest = (boxes.iter()).fold(1e-3, |w: f32, b| w.max(2.0 * b.1.max_element()));
    let blocks = 1.0 / widest;
    let buckets = buckets(placed.len());
    let mut held = vec![Vec::new(); buckets];
    for (k, (centre, half)) in boxes.iter().enumerate() {
        let lo = ((centre - half) * blocks).floor().as_ivec3();
        let hi = ((centre + half) * blocks).floor().as_ivec3();
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let list = &mut held[bucket(IVec3::new(x, y, z), buckets)];
                    if list.last() != Some(&k) {
                        list.push(k);
                    }
                }
            }
        }
    }
    let first_row = FIRST_CONTACT + contacts.len();
    let first_bucket = first_row + ROWS * placed.len();
    let mut lists: Vec<[f32; 4]> = Vec::new();
    let mut heads = Vec::with_capacity(buckets);
    for list in &held {
        let start = first_bucket + buckets + lists.len();
        heads.push([list.len() as f32, start as f32, 0.0, 0.0]);
        for four in list.chunks(4) {
            let mut row = [0.0; 4];
            for (r, k) in row.iter_mut().zip(four) {
                *r = (first_row + ROWS * k) as f32;
            }
            lists.push(row);
        }
    }
    let mut rows = vec![[
        buckets as f32,
        first_bucket as f32,
        blocks,
        first_row as f32,
    ]];
    rows.extend(contacts);
    for p in placed {
        let inverse = p.transform.inverse();
        rows.extend([0, 1, 2].map(|i| inverse.row(i).to_array()));
        let [x, y, z, cell, first, sides] = p.grid;
        rows.push([x, y, z, cell]);
        let scale = p.transform.determinant().abs().cbrt();
        rows.push([first, sides, scale, p.hairs]);
        let (centre, half) = p.bounds;
        let (at, count) = p.contacts;
        rows.push(
            (centre - half)
                .extend((FIRST_CONTACT + at) as f32)
                .to_array(),
        );
        rows.push((centre + half).extend(count as f32).to_array());
        rows.push(p.lit);
        rows.push(p.lamps);
    }
    rows.append(&mut heads);
    rows.append(&mut lists);
    rows
}

pub(super) struct Density {
    layout: wgpu::BindGroupLayout,
    /// The strands counted, the skin they tell of, the three axes summed, the
    /// skin found and what it hides.
    passes: [Deferred<wgpu::ComputePipeline>; 7],
    /// The cells of the grid being filled, and the side it has room for.
    scratch: Option<(usize, wgpu::Buffer)>,
    /// The number of each share, for `shelter` to be told which.
    shares: wgpu::Buffer,
    /// Where the grids lie: the field's `remade`, the table's vec4 and the
    /// table.
    laid: (u64, usize, Vec<[f32; 4]>),
    coats: Vec<Laid>,
    light: Light,
}

/// What finds the light of every instance (coat_light.wgsl).
struct Light {
    layout: wgpu::BindGroupLayout,
    follow_sun: Deferred<wgpu::ComputePipeline>,
    follow_lamps: Deferred<wgpu::ComputePipeline>,
    gather: Deferred<wgpu::ComputePipeline>,
    sampler: wgpu::Sampler,
    /// Towards the sun, and what `sun` holds.
    toward: Vec3,
    sun: wgpu::Buffer,
    /// Where each lamp was followed from and how far it reaches.
    lamps: Vec<Vec4>,
    /// Their numbers in the order `places` holds them: first those `due`, which
    /// moved since they were followed.
    order: Vec<usize>,
    due: Cell<usize>,
    places: Option<wgpu::Buffer>,
    /// Where both are written, and its vec4.
    lit: Option<(usize, wgpu::Buffer)>,
    /// This frame's, if the scene draws a coat.
    frame: Option<LitFrame>,
    /// Whether the sun turned since it was followed, and whether the strands or
    /// their place moved since it and the lamps were.
    turned: Cell<bool>,
    moved: Cell<bool>,
}

struct LitFrame {
    group: wgpu::BindGroup,
    field: wgpu::Buffer,
    instances: usize,
    lamps: usize,
    sides: Sides,
    /// Where the instances' records start in `field`.
    at: usize,
    /// Whether the field has any light to gather.
    gathers: bool,
}

/// A coat's grid, laid out in the field's buffer.
struct Laid {
    slot: usize,
    /// The side of the cube whose cells it has, and how they are laid.
    side: usize,
    grid: Fitted,
    rows: Vec<[f32; 4]>,
    /// Its skin.
    skins: wgpu::Buffer,
    /// Whether the scene has just come to draw it. What hides its strands is
    /// found a share of blocks a frame, as it is of one that moves; the whole
    /// of it only of one that is laid out anew.
    new: bool,
    /// The shares of blocks left to find it for, and the next.
    due: Cell<u32>,
    next: Cell<u32>,
    /// The strands' vertices `group` binds.
    output: wgpu::Buffer,
    group: wgpu::BindGroup,
    groups: u32,
    /// The pose the grid holds (0: none).
    filled: Cell<u64>,
}

impl Density {
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let shares: Vec<u32> = (0..SHARES).collect();
        let shares = wgpu::util::BufferInitDescriptor {
            label: Some("strands shares"),
            contents: bytemuck::cast_slice(&shares),
            usage: wgpu::BufferUsages::COPY_SRC,
        };
        let entries =
            [true, true, false, false, false].map(|read_only| wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            });
        let entries: Vec<_> = (0..)
            .zip(entries)
            .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty,
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("strands density"),
            entries: &entries,
        });
        let passes = [
            "deposit",
            "tell",
            "sweep_x",
            "sweep_y",
            "sweep_z",
            "find_skin",
            "shelter",
        ]
        .map(|entry| pipeline(device, &layout, source, entry));
        Self {
            layout,
            passes,
            scratch: None,
            shares: crate::buffer_init(device, queue, &shares),
            laid: (0, 0, Vec::new()),
            coats: Vec::new(),
            light: Light::new(device),
        }
    }
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    source: fn() -> String,
    entry: &'static str,
) -> Deferred<wgpu::ComputePipeline> {
    let (device, layout) = (device.clone(), layout.clone());
    Deferred::anywhere(move || {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("strands density"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = crate::gpu::shader_module(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("strands density"),
                source: wgpu::ShaderSource::Wgsl(source().into()),
            },
        );
        traffic::create_compute_pipeline(
            &device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("strands density"),
                layout: Some(&layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::of(&device).as_ref(),
            },
        )
    })
}

/// Slots whose cached paths cannot serve this frame. A shorter reach only
/// discards paths, but a longer one can bring another coat into range.
fn lamp_slots(was: &[Vec4], pending: &[usize], lamps: &[Vec4]) -> (Vec<usize>, Vec<usize>) {
    let mut due = vec![false; lamps.len()];
    for &i in pending {
        if i < due.len() {
            due[i] = true;
        }
    }
    (0..lamps.len()).partition(|&i| {
        let to = lamps[i];
        due[i]
            || was
                .get(i)
                .is_none_or(|p| p.truncate().distance(to.truncate()) >= 1e-3 || to.w > p.w)
    })
}

impl Light {
    fn new(device: &wgpu::Device) -> Self {
        let buffer = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let storage = |read_only| wgpu::BufferBindingType::Storage { read_only };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("coat light"),
            entries: &[
                buffer(0, storage(true)),
                crate::field_moments::layout_entry(1, wgpu::ShaderStages::COMPUTE),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                buffer(3, wgpu::BufferBindingType::Uniform),
                buffer(4, storage(false)),
                buffer(5, storage(true)),
            ],
        });
        Self {
            follow_sun: pipeline(device, &layout, light_source, "follow_sun"),
            follow_lamps: pipeline(device, &layout, light_source, "follow_lamps"),
            gather: pipeline(device, &layout, light_source, "gather"),
            layout,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("coat light"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            toward: Vec3::ZERO,
            sun: traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("coat light sun"),
                    size: 16,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            ),
            lamps: Vec::new(),
            order: Vec::new(),
            due: Cell::new(0),
            places: None,
            lit: None,
            frame: None,
            turned: Cell::new(true),
            moved: Cell::new(true),
        }
    }

    /// Turns the sun `toward`, unless it is within a tenth of a degree of it,
    /// and moves the lamps to `lamps` (where each is and how far it reaches),
    /// but for those within a millimetre of there.
    fn face(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, toward: Vec3, lamps: &[Vec4]) {
        let due = &self.order[..self.due.get()];
        let (first, rest) = lamp_slots(&self.lamps, due, lamps);
        self.lamps.resize(lamps.len(), Vec4::ZERO);
        if !first.is_empty() || self.order.len() != lamps.len() || self.places.is_none() {
            self.due.set(first.len());
            first.iter().for_each(|&i| self.lamps[i] = lamps[i]);
            self.order = [first, rest].concat();
            self.place(device, queue);
        }
        if self.toward.distance(toward) > 2e-3 {
            self.toward = toward;
            let row = toward.extend(0.0).to_array();
            traffic::write_buffer(queue, &self.sun, 0, bytemuck::cast_slice(&row));
            self.turned.set(true);
        }
    }

    /// Writes `places`.
    fn place(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let rows: Vec<[f32; 4]> = self.order.iter().map(|i| self.lamps[*i].into()).collect();
        let size = (rows.len().next_power_of_two() * 16) as u64;
        if self.places.as_ref().is_none_or(|p| p.size() < size) {
            let descriptor = wgpu::BufferDescriptor {
                label: Some("coat light lamps"),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            };
            self.places = Some(traffic::create_buffer(device, &descriptor));
        }
        if let Some(places) = self.places.as_ref().filter(|_| !rows.is_empty()) {
            traffic::write_buffer(queue, places, 0, bytemuck::cast_slice(&rows));
        }
    }

    /// Readies this frame's: `instances` of them, whose records start at the
    /// vec4 `at` of `field`.
    fn prepare(
        &mut self,
        device: &wgpu::Device,
        field: &Field,
        at: usize,
        instances: usize,
        sides: Sides,
    ) {
        let lamps = self.lamps.len();
        let each = [
            sides.sunlight(),
            sides.gathered(),
            lamps * sides.lamplight(),
        ];
        let vec4s = instances * each.into_iter().fold(0, usize::max);
        if self.lit.as_ref().is_none_or(|l| l.0 < vec4s) {
            let descriptor = wgpu::BufferDescriptor {
                label: Some("coat light"),
                size: vec4s as u64 * 16,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            };
            self.lit = Some((vec4s, traffic::create_buffer(device, &descriptor)));
        }
        let lit = &self.lit.as_ref().expect("made above").1;
        let entries = [
            field.buffer.as_entire_binding(),
            wgpu::BindingResource::TextureView(&field.moments.view),
            wgpu::BindingResource::Sampler(&self.sampler),
            self.sun.as_entire_binding(),
            lit.as_entire_binding(),
            (self.places.as_ref().expect("placed by `face`")).as_entire_binding(),
        ];
        let entries: Vec<_> = (0..)
            .zip(entries)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        self.frame = Some(LitFrame {
            group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("coat light"),
                layout: &self.layout,
                entries: &entries,
            }),
            field: field.buffer.clone(),
            instances,
            lamps,
            sides,
            at,
            gathers: field.has_probes(),
        });
    }

    /// Follows the sun and the lamps through the hair, where they or it moved.
    fn encode_followed(&self, encoder: &mut crate::Encoder) {
        let Some(f) = &self.frame else {
            return;
        };
        let sunlight = f.instances * f.sides.sunlight();
        let gathered = f.instances * f.sides.gathered();
        let lamplight = f.instances * f.sides.lamplight();
        let many = f.instances as u32;
        let moved = self.moved.take();
        let due = self.due.take();
        let due = if moved { f.lamps } else { due };
        let by_lamps = f.at + sunlight + gathered;
        if self.turned.take() || moved {
            // Two cells an invocation, 64 invocations a group.
            let groups = [f.sides.sunlight() as u32 / 64, many, 1];
            self.run(encoder, &self.follow_sun, groups, &[f.at], sunlight);
        }
        let groups = [f.sides.lamplight() as u32 / 64, many, due as u32];
        let lamps: Vec<_> = (self.order[..due].iter())
            .map(|i| by_lamps + i * lamplight)
            .collect();
        self.run(encoder, &self.follow_lamps, groups, &lamps, lamplight);
    }

    /// Runs `pipeline`, which writes `vec4s` for each of `to`, where they go in
    /// the field.
    fn run(
        &self,
        encoder: &mut crate::Encoder,
        pipeline: &Deferred<wgpu::ComputePipeline>,
        [x, y, z]: [u32; 3],
        to: &[usize],
        vec4s: usize,
    ) {
        let (Some(f), Some((_, lit)), false) = (&self.frame, &self.lit, to.is_empty()) else {
            return;
        };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("coat light"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, &f.group, &[]);
        pass.set_pipeline(pipeline.wait());
        pass.dispatch_workgroups(x, y, z);
        drop(pass);
        let bytes = vec4s as u64 * 16;
        for (from, to) in (0..).zip(to) {
            encoder.copy_buffer_to_buffer(lit, from * bytes, &f.field, *to as u64 * 16, bytes);
        }
    }
}

/// The box (centre, half extent) round `bounds` drawn at `m`.
pub(crate) fn boxed(bounds: (Vec3, Vec3), m: Mat4) -> (Vec3, Vec3) {
    let half = m.x_axis.truncate().abs() * bounds.1.x
        + m.y_axis.truncate().abs() * bounds.1.y
        + m.z_axis.truncate().abs() * bounds.1.z;
    (m.transform_point3(bounds.0), half)
}

impl StrandPipelines {
    /// The GPU memory the grids are filled in, in bytes: they themselves are
    /// the field's.
    pub(crate) fn bytes(&self) -> u64 {
        let d = &self.density;
        let skins = d.coats.iter().map(|c| c.skins.size()).sum::<u64>();
        skins
            + d.scratch.as_ref().map_or(0, |(_, b)| b.size())
            + d.light.lit.as_ref().map_or(0, |(_, b)| b.size())
    }

    /// The vec4 the field's buffer keeps for `coats` coats drawn `instances`
    /// times in all with `contacts` contacts under `lamps` lamps, of the `room`
    /// it has: all of it where they do not fit ([`keep_largest`]).
    pub(crate) fn volume_vec4s(
        &self,
        [coats, instances, contacts]: [usize; 3],
        lamps: usize,
        room: usize,
    ) -> usize {
        let room = room.min(MOST);
        if coats == 0 || least([1, 1, 0], lamps) > room {
            return 0;
        }
        let table = table_vec4s(instances, contacts);
        let sides = Sides::fitting([coats, instances, lamps], room.saturating_sub(table));
        (table + sides.vec4s(coats, instances, lamps)).min(room)
    }

    /// Writes the table of `coats` at the start of `room`, the vec4 of `field`
    /// kept for them, and what [`Self::encode_volumes`] fills their grids
    /// from and lights them by, under the sun `toward` and `lamps` (where each is
    /// and how far it reaches), of which there may be `most_lamps`, for `camera`'s
    /// view `height` pixels tall.
    pub(crate) fn prepare_volumes(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        (field, room): (&Field, std::ops::Range<usize>),
        (toward, lamps, most_lamps): (Vec3, &[Vec4], usize),
        (camera, height): (&crate::Camera, f32),
        coats: &[CoatAt],
    ) {
        let d = &mut self.density;
        if coats.is_empty() {
            // Their part of the buffer may be the probes' by now.
            d.coats.clear();
            d.light.frame = None;
            d.laid = Default::default();
            return;
        }
        let (at, room) = (room.start, room.len());
        let instances = coats.iter().map(|c| c.transforms.len()).sum();
        let capsules = coats.iter().map(|c| c.capsules.len()).sum();
        let table_size = table_vec4s(instances, capsules);
        let grids = at + table_size;
        let count = [coats.len(), instances, most_lamps];
        let sides = Sides::fitting(count, room.saturating_sub(table_size));
        let lit = grids + coats.len() * records(sides.coat);
        let by_lamps = lit + instances * (sides.sunlight() + sides.gathered());
        let mut placed = Vec::with_capacity(instances);
        let mut contacts = Vec::with_capacity(2 * capsules);
        let mut kept = std::mem::take(&mut d.coats);
        let held: Vec<_> = kept.iter().map(|l| (l.slot, l.side, l.grid)).collect();
        let made = |label, size: usize| {
            let descriptor = wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            };
            traffic::create_buffer(device, &descriptor)
        };
        let fits = d.scratch.as_ref().is_some_and(|s| s.0 == sides.coat);
        if !fits {
            let cells = sides.coat.pow(3);
            let size = cells * 36 + told_bytes(cells / 8);
            d.scratch = Some((sides.coat, made("strands crossings", size)));
        }
        if !fits || d.laid.0 != field.remade() {
            kept.clear();
        }
        for (k, coat) in coats.iter().enumerate() {
            let was = held.iter().find(|h| h.0 == coat.slot);
            let finest = finest_cell(&coat.mesh.coat);
            let widest = 2.0 * coat.bounds.1.max_element();
            let pixels = coat.covers(camera, height);
            let side = shown(sides.coat, pixels, was.map(|h| h.1), |side| {
                widest / cell_for(coat.bounds.1, side, finest)
            });
            let held = was.filter(|h| h.1 == side).map(|h| h.2);
            let grid = Fitted::new(coat.bounds, side, finest, held);
            let (corner, cell) = (grid.corner, grid.cell);
            let sunlit = grid.coarser(sides.sun.min(side));
            let lamplit = grid.coarser(sides.lamp.min(side));
            let first = (grids + k * records(sides.coat)) as f32;
            let own = (contacts.len(), coat.capsules.len());
            for c in coat.capsules {
                contacts.push(c.a.extend(c.radius_a).to_array());
                contacts.push(c.b.extend(c.radius_b).to_array());
            }
            for &transform in &coat.transforms {
                let i = placed.len();
                placed.push(Placed {
                    transform,
                    bounds: coat.bounds,
                    grid: [
                        corner.x,
                        corner.y,
                        corner.z,
                        cell,
                        first,
                        packed(grid.sides),
                    ],
                    hairs: (coat.mesh.coat.width * HAIRS_PER_METRE).max(1.0),
                    contacts: own,
                    lit: [
                        (lit + i * sides.sunlight()) as f32,
                        packed(sunlit),
                        (lit + instances * sides.sunlight() + i * sides.gathered()) as f32,
                        if side < 32 { 4.0 } else { sides.light as f32 },
                    ],
                    lamps: [
                        (by_lamps + i * sides.lamplight()) as f32,
                        packed(lamplit),
                        (instances * sides.lamplight()) as f32,
                        0.0,
                    ],
                });
            }
            let hairs = coat.mesh.coat.hairs.len();
            let of = counted(hairs, coat.mesh.coat.skin, side, cell);
            let segments = coat.mesh.coat.segments as f32;
            let rows = vec![
                corner.extend(cell).to_array(),
                [first, hairs as f32, segments, packed(grid.sides)],
                [
                    coat.mesh.coat.skin,
                    (at + FIRST_CONTACT + own.0) as f32,
                    own.1 as f32,
                    of as f32,
                ],
            ];
            let output = &coat.mesh.output;
            if let Some(i) = (kept.iter())
                .position(|l| l.slot == coat.slot && l.rows == rows && l.output == *output)
            {
                d.coats.push(kept.swap_remove(i));
                continue;
            }
            let buffer = crate::buffer_init(
                device,
                queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("strands density coat"),
                    contents: bytemuck::cast_slice(&rows),
                    usage: wgpu::BufferUsages::STORAGE,
                },
            );
            let crossings = &d.scratch.as_ref().expect("made above").1;
            let blocks = grid.blocks().iter().product();
            let skins = made("strands skin", 16 + 32 * blocks + told_bytes(blocks));
            let entries: Vec<_> = (0..)
                .zip([&buffer, output, crossings, &field.buffer, &skins])
                .map(|(binding, b)| wgpu::BindGroupEntry {
                    binding,
                    resource: b.as_entire_binding(),
                })
                .collect();
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("strands density"),
                layout: &d.layout,
                entries: &entries,
            });
            d.coats.push(Laid {
                slot: coat.slot,
                side,
                grid,
                rows,
                output: output.clone(),
                group,
                groups: hairs.div_ceil(64 * of) as u32,
                filled: Cell::new(0),
                skins,
                new: was.is_none(),
                due: Cell::new(0),
                next: Cell::new(0),
            });
        }
        let laid = (field.remade(), at, table(&placed, &contacts));
        if d.laid != laid {
            traffic::write_buffer(
                queue,
                &field.buffer,
                (at * 16) as u64,
                bytemuck::cast_slice(&laid.2),
            );
            d.laid = laid;
            d.light.moved.set(true);
        }
        d.light.face(device, queue, toward, lamps);
        d.light.prepare(device, field, lit, instances, sides);
    }

    /// Fills the grids whose strands (`strands`, by slot) moved or that were
    /// laid out anew, after the strands are expanded, and follows the sun and
    /// the lamps through them.
    pub(crate) fn encode_volumes(
        &self,
        encoder: &mut crate::Encoder,
        strands: &[Option<StrandMesh>],
    ) {
        let d = &self.density;
        for laid in &d.coats {
            let (_, crossings) = d.scratch.as_ref().expect("made with the coat's group");
            let [x, y, z] = laid.grid.sides.map(|n| (n as u32).div_ceil(8));
            let [bx, by, bz] = laid.grid.blocks().map(|n| (n as u32).div_ceil(4));
            let run = |encoder: &mut crate::Encoder, passes: &[(usize, [u32; 3])]| {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("strands density"),
                    timestamp_writes: None,
                });
                pass.set_bind_group(0, &laid.group, &[]);
                for &(at, groups) in passes {
                    pass.set_pipeline(d.passes[at].wait());
                    pass.dispatch_workgroups(groups[0], groups[1], groups[2]);
                }
            };
            let pose = strands[laid.slot].as_ref().map_or(0, |s| s.drawn.get());
            let was = laid.filled.replace(pose);
            // Every other cube of a share's diagonals (strands_density.wgsl
            // `shelter`).
            let all = 2 * bz;
            let mut shares = all.div_ceil(SHELTER_FRAMES);
            if was != pose {
                d.light.moved.set(true);
                let cells = laid.grid.cells();
                let blocks = laid.grid.blocks().iter().product();
                let told = told_bytes(blocks);
                encoder.clear_buffer(crossings, 0, Some((cells * 36 + told) as u64));
                let strands = [laid.groups.min(65535), laid.groups.div_ceil(65535), 1];
                run(
                    encoder,
                    &[
                        (0, strands),
                        (1, strands),
                        (2, [y, z, 1]),
                        (3, [x, z, 1]),
                        (4, [x, y, 1]),
                        (5, [bx, by, bz]),
                    ],
                );
                let at = [cells * 36, 16 + 32 * blocks].map(|b| b as u64);
                encoder.copy_buffer_to_buffer(crossings, at[0], &laid.skins, at[1], told as u64);
                laid.due.set(all);
                if was == 0 && laid.new {
                    let at = (laid.rows[1][0] as u64 + cells as u64) * 16;
                    let field = &d.light.frame.as_ref().expect("of the coats laid").field;
                    encoder.clear_buffer(field, at, Some(16 * blocks as u64));
                } else if was == 0 {
                    shares = all;
                }
            }
            for _ in 0..shares.min(laid.due.get()) {
                let share = laid.next.get();
                encoder.copy_buffer_to_buffer(&d.shares, u64::from(share) * 4, &laid.skins, 0, 4);
                run(encoder, &[(6, [bx.div_ceil(2), by, 1])]);
                laid.next.set((share + 1) % all);
                laid.due.set(laid.due.get() - 1);
            }
        }
        d.light.encode_followed(encoder);
    }

    /// Whether the scene draws a coat the field's probes light.
    pub(crate) fn gathers(&self) -> bool {
        (self.density.light.frame.as_ref()).is_some_and(|f| f.gathers)
    }

    /// Gathers the field's light in the coats, once its probes are relit.
    pub(crate) fn encode_gather(&self, encoder: &mut crate::Encoder) {
        let l = &self.density.light;
        let Some(f) = &l.frame else {
            return;
        };
        let light = f.sides.light as u32 / 4;
        l.run(
            encoder,
            &l.gather,
            [light, light, light * f.instances as u32],
            &[f.at + f.instances * f.sides.sunlight()],
            f.instances * f.sides.gathered(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lamp_paths_survive_only_while_they_cover_the_same_coats() {
        let a = Vec4::W;
        let b = a + Vec4::X;
        let c = a + Vec4::Y;
        let old = [a, b, c];
        let new = [a * 0.5, b + Vec4::W, c, b];
        assert_eq!(lamp_slots(&old, &[], &new), (vec![1, 3], vec![0, 2]));
        // A second upload before drawing drops the fourth slot, keeps the
        // pending second one and moves the third.
        assert_eq!(
            lamp_slots(&new, &[1, 3], &[a * 0.5, new[1], b]),
            (vec![1, 2], vec![0])
        );
    }

    /// A coat that moves away and back changes its grid once each way, not each
    /// frame it stays near the distance where it does.
    #[test]
    fn a_grid_is_as_fine_as_the_screen_shows() {
        let mut held = None;
        let mut sides = Vec::new();
        for k in 0..400 {
            let away = 1.0 + 0.05 * (200 - i32::abs(k - 200)) as f32;
            let trembles = if k % 2 == 0 { 1.03 } else { 0.97 };
            let side = shown(64, 700.0 / away * trembles, held, |side| side as f32);
            if held != Some(side) {
                sides.push(side);
            }
            held = Some(side);
        }
        assert_eq!(sides, [64, 32, 16, 32, 64]);
        assert_eq!(shown(16, 1e9, Some(64), |side| side as f32), 16);
        assert_eq!(shown(64, 0.0, None, |side| side as f32), Sides::LEAST.coat);
    }

    /// Whatever its shape, a coat lies whole in its grid, which takes no more
    /// room than is kept for it, nor does its sun's.
    #[test]
    fn a_grid_holds_the_whole_coat() {
        for (k, shape) in (0..96).flat_map(|k| {
            let shapes = [[0.12, 0.31, 0.08], [0.4, 0.2, 0.004], [0.01, 0.9, 0.02]];
            shapes.map(|s| (k as f32, Vec3::from_array(s)))
        }) {
            let centre = Vec3::new(0.02 * k, -0.1, 0.31 * k);
            let half = shape * (0.1 + 0.37 * k);
            for coats in [1, 9, 65, 513] {
                let side = Sides::fitting([coats, coats, 0], usize::MAX).coat;
                let still = Fitted::new((centre, half), side, 0.0, None);
                let swung = (centre + 0.4 * half.y, half + 0.1 * half.y);
                let moved = Fitted::new(swung, side, 0.0, Some(still));
                for (grid, (centre, half)) in [(still, (centre, half)), (moved, swung)] {
                    // Half a cell in from the faces: a strand there is counted whole.
                    let most = Vec3::from_array(grid.sides.map(|n| n as f32)) - 0.5;
                    let lo = (centre - half - grid.corner) / grid.cell;
                    let hi = (centre + half - grid.corner) / grid.cell;
                    assert!(lo.min_element() >= 0.5, "{lo}");
                    assert!(hi.cmple(most).all(), "{hi} of {grid:?}");
                    assert!(grid.cells() <= side.pow(3), "{grid:?}");
                    let sun: usize = grid.coarser(8).iter().product();
                    assert!(sun <= 512, "{grid:?}");
                }
            }
        }
    }

    /// The cells kept for a coat are spent on it: a pelt's are far finer than
    /// a cube's round it, and hair that swings to and fro keeps the grid it
    /// has after the first swing.
    #[test]
    fn cells_follow_a_coats_shape() {
        let pelt = Vec3::new(0.42, 0.22, 0.037);
        let cube = cube_cell(pelt, 64);
        assert!(cell_for(pelt, 64, 0.0) < 0.45 * cube);
        assert!(cell_for(pelt, 64, 0.01) >= 0.01);
        let mut held = None;
        let mut laid = 0;
        for k in 0..600 {
            let swing = (k as f32 * 0.1).sin();
            let half = Vec3::new(0.05 + 0.1 * swing.abs(), 0.3 - 0.05 * swing.abs(), 0.05);
            let grid = Fitted::new((Vec3::X * (0.1 * swing), half), 64, 0.0, held);
            laid += usize::from(k > 63 && held != Some(grid));
            held = Some(grid);
        }
        assert_eq!(laid, 0);
    }

    /// However little a device binds at once and however many coats there are,
    /// what is laid out fits: all of them, or those that look largest.
    #[test]
    fn grids_fit_the_room_they_have() {
        for (coats, each, lamps, all_from) in [
            (1, 1, 7, 0),
            (8, 1, 0, 0),
            (10, 4, 16, 0),
            (64, 1, 3, 0),
            (1, 600, 0, 0),
            (512, 1, 0, 0),
            (512, 1, 8, 1 << 21),
            (1, 2400, 0, 1 << 21),
            (1600, 1, 0, 1 << 21),
            (3, 7000, 0, 1 << 24),
            (40_000, 1, 2, usize::MAX),
        ] {
            for room in [1 << 25, 1 << 23, 1 << 21, 3 << 18] {
                let size = |k: usize, i: usize| ((k * each + i) * 7919 % 100_003) as f32;
                let flock: Vec<_> = (0..coats)
                    .map(|k| ((0..each).map(|i| size(k, i)).collect(), 2))
                    .collect();
                let kept = largest(&flock, lamps, room);
                let drawn = kept.iter().filter(|c| c.contains(&true)).count();
                let instances = kept.iter().flatten().filter(|k| **k).count();
                let table = table_vec4s(instances, 2 * drawn);
                let sides = Sides::fitting([drawn, instances, lamps], room.min(MOST) - table);
                let taken = table + sides.vec4s(drawn, instances, lamps);
                let what = format!("{instances} of {coats} x {each} in {room}: {taken}");
                assert!(taken <= room.min(MOST), "{what}");
                assert_eq!(instances == coats * each, room >= all_from, "{what}");
                let full = taken > room.min(MOST) / 10 * 8;
                assert!(full || instances == coats * each, "{what}");
                let sizes = |of: bool| {
                    let held = kept.iter().enumerate().flat_map(|(k, c)| {
                        c.iter().enumerate().map(move |(i, h)| (*h, size(k, i)))
                    });
                    held.filter(move |h| h.0 == of).map(|h| h.1)
                };
                let least_kept = sizes(true).fold(f32::INFINITY, f32::min);
                assert!(sizes(false).all(|s| s <= least_kept), "{what}");
            }
        }
        assert_eq!(Sides::fitting([8, 8, 8], 1 << 23).coat, 64);
    }

    /// Every instance is listed for the block of any point in its box, however
    /// many there are and whatever their sizes, in the room kept for them.
    #[test]
    fn a_point_in_any_coat_of_a_flock_finds_it() {
        let bounds = (Vec3::new(0.0, 0.1, 0.0), Vec3::new(0.4, 0.3, 0.7));
        let placed: Vec<_> = (0..150)
            .map(|k| {
                let t = k as f32;
                let at = Vec3::new(t * 0.45 - 30.0, (t * 0.7).sin(), (k % 7) as f32 * 0.8);
                Placed {
                    transform: Mat4::from_translation(at)
                        * Mat4::from_rotation_y(t)
                        * Mat4::from_scale(Vec3::splat(if k % 5 == 0 { 0.1 } else { 1.0 })),
                    bounds,
                    grid: [0.0; 6],
                    hairs: 1.0,
                    contacts: (k, 1),
                    lit: [0.0; 4],
                    lamps: [0.0; 4],
                }
            })
            .collect();
        let rows = table(&placed, &[[0.0; 4]; 300]);
        assert!(rows.len() <= table_vec4s(150, 150));
        let [buckets, first, blocks, _] = rows[0];
        for (k, p) in placed.iter().enumerate() {
            for i in 0..27 {
                let side = Vec3::new((i % 3) as f32, (i / 3 % 3) as f32, (i / 9) as f32) - 1.0;
                let at = p
                    .transform
                    .transform_point3(bounds.0 + bounds.1 * side * 0.999);
                let b = bucket((at * blocks).floor().as_ivec3(), buckets as usize);
                let [count, start, ..] = rows[first as usize + b];
                let listed = (0..count as usize).map(|n| rows[start as usize + n / 4][n % 4]);
                assert!(
                    listed
                        .into_iter()
                        .any(|r| r as usize == FIRST_CONTACT + 300 + ROWS * k),
                    "{k}"
                );
            }
        }
    }
}
