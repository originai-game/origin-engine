//! The hair between a point and a light: a coat's drawn strands are counted
//! into a grid on its own axes whenever they move and summed along ±x, ±y
//! and ±z (strands_density.wgsl). The coats' own pipelines read it
//! (coat.wgsl) for how much light comes through the hair and how it scatters
//! on its way. Every instance of a coat reads the one grid of its mesh.
//!
//! The grids lie in the irradiance field's buffer after its probes, as the
//! storage buffers a lit pipeline may bind are spent: a table ([`table`]),
//! then each coat's cells ([`records`]). The more coats a scene has, the
//! coarser all their grids ([`side`]): none goes without. A grid's cell grows
//! in steps with the coat, so hair that moves does not shimmer.

use super::strands::{StrandMesh, StrandPipelines};
use crate::field::Field;
use crate::{Deferred, traffic};
use glam::{IVec3, Mat4, Vec3};
use og_core::capsule::Capsule;
use std::cell::Cell;

pub(super) const WGSL: &str = wgsl!("strands_density.wgsl");

/// The vec4 an instance has in the table (coat.wgsl `coat_row`).
const ROWS: usize = 7;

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

/// A grid's side in cells with `coats` of them: a multiple of 8.
fn side(coats: usize) -> usize {
    match coats {
        0..=8 => 64,
        9..=64 => 32,
        65..=512 => 16,
        _ => 8,
    }
}

/// The vec4 a grid takes: two a cell for the sums, then two numbers a cell for
/// the strands it holds itself and how far under the skin it is.
fn records(side: usize) -> usize {
    2 * side.pow(3) + side.pow(3) / 2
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
    /// The grid's corner and cell, its first record and its side.
    grid: [f32; 6],
    /// The hairs a light crosses in one of its strands.
    hairs: f32,
    /// Its contacts' first row among all and how many it has.
    contacts: (usize, usize),
}

/// What coat.wgsl finds a coat by: how many buckets there are, where they
/// start and how many blocks of the world a metre holds; [`ROWS`] rows an
/// instance; the buckets (how many instances reach a block, and where they
/// are listed); the lists, four a row; the contacts, two rows each in their
/// coat's space. Rows are counted from the table's own.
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
    let first_bucket = 1 + ROWS * placed.len();
    let mut lists: Vec<[f32; 4]> = Vec::new();
    let mut heads = Vec::with_capacity(buckets);
    for list in &held {
        let start = first_bucket + buckets + lists.len();
        heads.push([list.len() as f32, start as f32, 0.0, 0.0]);
        for four in list.chunks(4) {
            let mut row = [0.0; 4];
            for (r, k) in row.iter_mut().zip(four) {
                *r = (1 + ROWS * k) as f32;
            }
            lists.push(row);
        }
    }
    let first_contact = first_bucket + buckets + lists.len();
    let mut rows = vec![[buckets as f32, first_bucket as f32, blocks, 0.0]];
    for p in placed {
        let inverse = p.transform.inverse();
        rows.extend([0, 1, 2].map(|i| inverse.row(i).to_array()));
        let [x, y, z, cell, first, side] = p.grid;
        rows.push([x, y, z, cell]);
        let scale = p.transform.determinant().abs().cbrt();
        rows.push([first, side, scale, p.hairs]);
        let (centre, half) = p.bounds;
        let (at, count) = p.contacts;
        rows.push(
            (centre - half)
                .extend((first_contact + at) as f32)
                .to_array(),
        );
        rows.push((centre + half).extend(count as f32).to_array());
    }
    rows.append(&mut heads);
    rows.append(&mut lists);
    rows.extend(contacts);
    rows
}

pub(super) struct Density {
    layout: wgpu::BindGroupLayout,
    /// The strands counted, then the three axes summed.
    passes: [Deferred<wgpu::ComputePipeline>; 4],
    /// The cells of the grid being filled, and its side.
    crossings: Option<(usize, wgpu::Buffer)>,
    /// Where the grids lie: the field's `remade`, the table's vec4 and the
    /// table.
    laid: (u64, usize, Vec<[f32; 4]>),
    coats: Vec<Laid>,
}

/// A coat's grid, laid out in the field's buffer.
struct Laid {
    slot: usize,
    rows: Vec<[f32; 4]>,
    /// The strands' vertices `group` binds.
    output: wgpu::Buffer,
    group: wgpu::BindGroup,
    groups: u32,
    /// The pose the grid holds (0: none).
    filled: Cell<u64>,
}

impl Density {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let entries = [true, true, false, false].map(|read_only| wgpu::BindingType::Buffer {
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
        let passes = ["deposit", "sweep_x", "sweep_y", "sweep_z"].map(|entry| {
            let (device, layout) = (device.clone(), layout.clone());
            Deferred::new(move || {
                traffic::create_compute_pipeline(
                    &device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some("strands density"),
                        layout: Some(&device.create_pipeline_layout(
                            &wgpu::PipelineLayoutDescriptor {
                                label: Some("strands density"),
                                bind_group_layouts: &[Some(&layout)],
                                immediate_size: 0,
                            },
                        )),
                        module: &crate::gpu::shader_module(
                            &device,
                            wgpu::ShaderModuleDescriptor {
                                label: Some("strands density"),
                                source: wgpu::ShaderSource::Wgsl(WGSL.into()),
                            },
                        ),
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        });
        Self {
            layout,
            passes,
            crossings: None,
            laid: (0, 0, Vec::new()),
            coats: Vec::new(),
        }
    }
}

/// The box (centre, half extent) round `bounds` drawn at `m`.
fn boxed(bounds: (Vec3, Vec3), m: Mat4) -> (Vec3, Vec3) {
    let half = m.x_axis.truncate().abs() * bounds.1.x
        + m.y_axis.truncate().abs() * bounds.1.y
        + m.z_axis.truncate().abs() * bounds.1.z;
    (m.transform_point3(bounds.0), half)
}

/// The corner and the cell of the grid of `side` cells that holds the box
/// `bounds` (centre, half extent): the cell one of eight steps an octave, the
/// corner on a whole cell.
fn grid((centre, half): (Vec3, Vec3), side: usize) -> (Vec3, f32) {
    let widest = half.max_element().max(1e-4);
    // A cell to spare on each side, and one for the corner's rounding.
    let step = (8.0 * (2.0 * widest / (side as f32 - 3.0)).log2()).ceil();
    let cell = (step / 8.0).exp2();
    let corner = ((centre - half) / cell).floor() - Vec3::ONE;
    (corner * cell, cell)
}

impl StrandPipelines {
    /// The vec4 the field's buffer keeps for `coats` coats drawn `instances`
    /// times in all with `contacts` contacts.
    pub(crate) fn volume_vec4s(&self, coats: usize, instances: usize, contacts: usize) -> usize {
        match coats {
            0 => 0,
            n => table_vec4s(instances, contacts) + n * records(side(n)),
        }
    }

    /// Writes the table of `coats`, of the `made` the renderer holds, at the
    /// vec4 `at` of `field` and what [`Self::encode_volumes`] fills their
    /// grids from.
    pub(crate) fn prepare_volumes(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        field: &Field,
        at: usize,
        made: usize,
        coats: &[CoatAt],
    ) {
        let d = &mut self.density;
        let side = side(made);
        let instances = coats.iter().map(|c| c.transforms.len()).sum();
        let capsules = coats.iter().map(|c| c.capsules.len()).sum();
        let grids = at + table_vec4s(instances, capsules);
        let mut placed = Vec::with_capacity(instances);
        let mut contacts = Vec::with_capacity(2 * capsules);
        let mut kept = std::mem::take(&mut d.coats);
        if d.laid.0 != field.remade() {
            kept.clear();
        }
        for (k, coat) in coats.iter().enumerate() {
            let (corner, cell) = grid(coat.bounds, side);
            let first = (grids + k * records(side)) as f32;
            let own = (contacts.len(), coat.capsules.len());
            for c in coat.capsules {
                contacts.push(c.a.extend(c.radius_a).to_array());
                contacts.push(c.b.extend(c.radius_b).to_array());
            }
            placed.extend(coat.transforms.iter().map(|&transform| Placed {
                transform,
                bounds: coat.bounds,
                grid: [corner.x, corner.y, corner.z, cell, first, side as f32],
                hairs: (coat.mesh.coat.width * HAIRS_PER_METRE).max(1.0),
                contacts: own,
            }));
            let hairs = coat.mesh.coat.hairs.len() as u32;
            let segments = coat.mesh.coat.segments as f32;
            let rows = vec![
                corner.extend(cell).to_array(),
                [first, hairs as f32, segments, side as f32],
                [coat.mesh.coat.skin, 0.0, 0.0, 0.0],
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
            if d.crossings.as_ref().is_none_or(|c| c.0 != side) {
                let descriptor = wgpu::BufferDescriptor {
                    label: Some("strands crossings"),
                    size: (side * side * side * 32) as u64,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                };
                d.crossings = Some((side, traffic::create_buffer(device, &descriptor)));
            }
            let crossings = &d.crossings.as_ref().expect("made above").1;
            let entries: Vec<_> = (0..)
                .zip([&buffer, output, crossings, &field.buffer])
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
                rows,
                output: output.clone(),
                group,
                groups: hairs.div_ceil(64),
                filled: Cell::new(0),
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
        }
    }

    /// Fills the grids whose strands (`strands`, by slot) moved or that were
    /// laid out anew, after the strands are expanded.
    pub(crate) fn encode_volumes(
        &self,
        encoder: &mut crate::Encoder,
        strands: &[Option<StrandMesh>],
    ) {
        let d = &self.density;
        for laid in &d.coats {
            let pose = strands[laid.slot].as_ref().map_or(0, |s| s.drawn.get());
            if laid.filled.replace(pose) == pose {
                continue;
            }
            let (side, crossings) = d.crossings.as_ref().expect("made with the coat's group");
            encoder.clear_buffer(crossings, 0, None);
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("strands density"),
                timestamp_writes: None,
            });
            pass.set_bind_group(0, &laid.group, &[]);
            pass.set_pipeline(d.passes[0].wait());
            pass.dispatch_workgroups(laid.groups.min(65535), laid.groups.div_ceil(65535), 1);
            for sweep in &d.passes[1..] {
                pass.set_pipeline(sweep.wait());
                pass.dispatch_workgroups(*side as u32 / 8, *side as u32 / 8, 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_holds_the_whole_coat() {
        for k in 0..64 {
            let k = k as f32;
            let centre = Vec3::new(0.02 * k, -0.1, 0.31 * k);
            let half = Vec3::new(0.12, 0.31, 0.08) * (0.1 + 0.37 * k);
            for coats in [1, 9, 65, 513] {
                let side = side(coats);
                let (corner, cell) = grid((centre, half), side);
                // Half a cell in from the faces: a strand there is counted whole.
                let lo = (centre - half - corner) / cell;
                let hi = (centre + half - corner) / cell;
                assert!(lo.min_element() >= 0.5, "{lo}");
                assert!(hi.max_element() <= side as f32 - 0.5, "{hi}");
            }
        }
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
                    listed.into_iter().any(|r| r as usize == 1 + ROWS * k),
                    "{k}"
                );
            }
        }
    }
}
