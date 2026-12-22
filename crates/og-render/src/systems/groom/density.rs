//! The hair between a point and a light: each frame a coat's drawn strands
//! are counted into a grid on the world's axes and summed along ±x, ±y and
//! ±z (strands_density.wgsl). The coats' own pipelines read it (coat.wgsl)
//! for how much light comes through the hair and how it scatters on its way.
//!
//! The grids lie in the irradiance field's buffer after its probes, as the
//! storage buffers a lit pipeline may bind are spent: a table (how many
//! coats and contacts and where these start; four rows a coat: its corner
//! and cell, its first record and side, the box round it; two rows a contact;
//! all in the world), then each coat's cells, two vec4 each. A grid is of the scene's first
//! instance of a coat; its cell grows in steps with the coat, so hair that
//! moves does not shimmer.

use super::strands::{StrandMesh, StrandPipelines};
use crate::field::Field;
use crate::{Deferred, traffic};
use glam::{Mat4, Vec3};
use og_core::capsule::Capsule;
use std::cell::Cell;

pub(super) const WGSL: &str = wgsl!("strands_density.wgsl");

/// The grid's side in cells (`N`).
const SIDE: usize = 64;
const RECORDS: usize = 2 * SIDE * SIDE * SIDE;
/// The most coats with a grid; more are drawn as if nothing shaded them.
const COATS: usize = 8;
/// The most contacts of all of them that keep light off the hair.
const CONTACTS: usize = 32;
const TABLE: usize = 1 + 4 * COATS + 2 * CONTACTS;

/// A coat the scene draws this frame.
pub(crate) struct CoatAt<'a> {
    /// Its mesh's slot.
    pub slot: usize,
    pub mesh: &'a StrandMesh,
    pub capsules: &'a [Capsule],
    /// Its strands' centre and half extent, in its own space.
    pub bounds: (Vec3, Vec3),
    pub transform: Mat4,
}

pub(super) struct Density {
    layout: wgpu::BindGroupLayout,
    /// The strands counted, then the three axes summed.
    passes: [Deferred<wgpu::ComputePipeline>; 4],
    crossings: Option<wgpu::Buffer>,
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

/// The corner and the cell of the grid that holds the box `bounds` (centre,
/// half extent) drawn at `m`: the cell one of eight steps an octave, the
/// corner on a whole cell of the world.
fn grid(bounds: (Vec3, Vec3), m: Mat4) -> (Vec3, f32) {
    let (centre, half) = boxed(bounds, m);
    let half = half.max_element().max(1e-4);
    // A cell to spare on each side, and one for the corner's rounding.
    let step = (8.0 * (2.0 * half / (SIDE as f32 - 3.0)).log2()).ceil();
    let cell = (step / 8.0).exp2();
    let corner = ((centre - half) / cell).floor() - Vec3::ONE;
    (corner * cell, cell)
}

impl StrandPipelines {
    /// The vec4 the field's buffer keeps for `coats` coats.
    pub(crate) fn volume_vec4s(&self, coats: usize) -> usize {
        match coats.min(COATS) {
            0 => 0,
            n => TABLE + n * RECORDS,
        }
    }

    /// Writes the table of `coats` at the vec4 `at` of `field` and what
    /// [`Self::encode_volumes`] fills their grids from.
    pub(crate) fn prepare_volumes(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        field: &Field,
        at: usize,
        coats: &[CoatAt],
    ) {
        let d = &mut self.density;
        let coats = &coats[..coats.len().min(COATS)];
        let mut table = vec![[0.0; 4]];
        let mut contacts = Vec::new();
        let mut kept = std::mem::take(&mut d.coats);
        if d.laid.0 != field.remade() {
            kept.clear();
        }
        for (k, coat) in coats.iter().enumerate() {
            let (corner, cell) = grid(coat.bounds, coat.transform);
            let first = (at + TABLE + k * RECORDS) as f32;
            table.push(corner.extend(cell).to_array());
            table.push([first, SIDE as f32, 0.0, 0.0]);
            let (centre, half) = boxed(coat.bounds, coat.transform);
            table.extend([centre - half, centre + half].map(|p| p.extend(0.0).to_array()));
            let hairs = coat.mesh.coat.hairs.len() as u32;
            let mut rows = coat.transform.to_cols_array_2d().to_vec();
            rows.push(corner.extend(cell).to_array());
            rows.push([first, hairs as f32, coat.mesh.coat.segments as f32, 0.0]);
            let scale = coat.transform.x_axis.truncate().length();
            for c in coat.capsules {
                for (p, r) in [(c.a, c.radius_a), (c.b, c.radius_b)] {
                    let p = coat.transform.transform_point3(p);
                    contacts.push(p.extend(r * scale).to_array());
                }
            }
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
            let crossings = d.crossings.get_or_insert_with(|| {
                traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some("strands crossings"),
                        size: (SIDE * SIDE * SIDE * 12) as u64,
                        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                )
            });
            let entries: Vec<_> = (0..)
                .zip([&buffer, output, &*crossings, &field.buffer])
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
        contacts.truncate(2 * CONTACTS);
        table[0] = [coats.len(), contacts.len() / 2, table.len(), 0].map(|n| n as f32);
        table.append(&mut contacts);
        let laid = (field.remade(), at, table);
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
            let crossings = d.crossings.as_ref().expect("made with the coat's group");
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
                pass.dispatch_workgroups(SIDE as u32 / 8, SIDE as u32 / 8, 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_holds_the_whole_coat_wherever_it_is_drawn() {
        let bounds = (Vec3::new(0.02, -0.1, 0.0), Vec3::new(0.12, 0.31, 0.08));
        for k in 0..64 {
            let turn = k as f32 * 0.37;
            let m = Mat4::from_translation(Vec3::new(turn * 3.1, -turn, 7.7 * turn))
                * Mat4::from_rotation_z(turn)
                * Mat4::from_rotation_x(0.6 * turn)
                * Mat4::from_scale(Vec3::splat(0.2 + 0.1 * turn));
            let (corner, cell) = grid(bounds, m);
            for i in 0..8 {
                let side = Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32);
                let at = m.transform_point3(bounds.0 + bounds.1 * (side * 2.0 - 1.0));
                // Half a cell in from the faces: a strand there is counted whole.
                let g = (at - corner) / cell;
                assert!(
                    g.min_element() >= 0.5 && g.max_element() <= SIDE as f32 - 0.5,
                    "{g}"
                );
            }
        }
    }
}
