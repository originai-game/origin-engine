//! The irradiance field: the one store of the
//! diffuse light around every lit surface without a lightmap, and the one
//! sampling of it (gi_sample.wgsl `gi_gather`). Its entries are grids of
//! probes, each its irradiance over π as first-order harmonics:
//!
//! - **regions**, fixed over a box (og.IrradianceRegion): baked
//!   (`og bake lightmaps` wrote its probes, [`crate::ProbeVolume`],
//!   resampled here onto the region's grid) or live (the probe GI traces
//!   them while the game runs, [`IrradianceRegion`]); a live region's
//!   bake is drawn where it is not traced (no compute, or the quality's GI
//!   off);
//! - the probe GI's **cascades** round the camera (gi_probes.rs).
//!
//! A gather takes one entry a point: a region holding it (the smallest
//! first), else the finest cascade holding it, each fading over its outer
//! cells into what lies under it (the next entry; past the last, the
//! sky's light). A region's grid lies on the world's cells of its
//! spacing and reaches one cell past its box, so its probes light the
//! walls on its faces whole and fade out a cell beyond them.
//!
//! Everything lives in one storage buffer (frame binding 8, every lit
//! pipeline's): its header ([`HEADER`] rows: the field's
//! [`HEADER_ROWS`] (gi_common.wgsl), the sky's harmonics (sky_sh.rs), the
//! reflection probes' table (reflection_atlas.rs) and the split-sum BRDF
//! table (brdf_table.rs)), then the baked
//! regions' probes, then the live ones' ([`RECORD`] vec4 a probe: its
//! state and three harmonics), then what else lit pipelines read of the
//! space around them: the hair of each coat (systems/groom/density.rs), as
//! the storage buffers a lit pipeline may bind are spent. A baked probe's state is the key of the
//! cell its slot holds, as a traced one's, so the sampling is the same;
//! its entry has no visibility tiles, so the gather leaves its test out.
//! The live probes' visibility is in the moments atlas
//! (field_moments.rs, frame binding 4), a tile a live probe in the order
//! of their records.

use crate::field_moments::MomentAtlas;
use crate::lightmap::ProbeVolume;
use glam::{IVec3, Vec3};
use std::sync::Arc;

/// The most regions an entry list holds (`IRRADIANCE_REGIONS`).
pub(crate) const REGIONS: usize = crate::IRRADIANCE_REGIONS;
/// The most entries: regions and the probe GI's cascades (`GI_ENTRIES`).
const ENTRIES: usize = REGIONS + crate::gi_probes::CASCADES;
const _: () = assert!(ENTRIES == 12, "GI_ENTRIES in gi_common.wgsl");
/// An entry's header rows (`GI_ENTRY_ROWS`).
const ENTRY_ROWS: usize = 3;
/// The field's header rows (gi_common.wgsl): two rows of counts and
/// biases, then [`ENTRY_ROWS`] an entry.
pub(crate) const HEADER_ROWS: usize = 2 + ENTRY_ROWS * ENTRIES;
/// The buffer's header: the field's rows, the sky's harmonics, the
/// reflection probes' table and the BRDF table.
pub(crate) const HEADER: usize = crate::brdf_table::AT + crate::brdf_table::ROWS;
/// A probe's vec4 (`GI_RECORD`): its state and its harmonics.
pub(crate) const RECORD: usize = 4;
/// The buffer's size in vec4 at first: the header and 4096 probes.
const FIRST_CAPACITY: usize = HEADER + RECORD * 4096;
/// The bias of the probes' visibility test, in spacings: along the normal
/// and towards the eye (RTXGI's DDGIGetSurfaceBias, its defaults scaled
/// as its documentation recommends).
const NORMAL_BIAS: f32 = 0.1;
const VIEW_BIAS: f32 = 0.3;
/// A region's most probes along an axis, and in all: a box that would
/// take more is given a coarser spacing.
const REGION_SIDE: i32 = 32;
const REGION_PROBES: i32 = 4096;

/// A box of the field's probes the probe GI traces while the game runs
/// (og.IrradianceRegion with update live): inside it its light wins over
/// the cascades' and the sky's, fading out over one probe spacing past its
/// faces. Where it is not traced (no compute, or the quality's GI off)
/// the baked probes of the same box stand in ([`crate::ProbeVolume`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IrradianceRegion {
    pub min: Vec3,
    pub max: Vec3,
    /// The most distance between neighbouring probes, in metres (a box
    /// that would take more than 32 a side or 4096 in all is given a
    /// coarser one).
    pub spacing: f32,
    /// Scales the light its probes take off the surfaces around them (1
    /// physical); the sky's and emission are not scaled.
    pub intensity: f32,
}

impl IrradianceRegion {
    pub(crate) fn grid(&self) -> Grid {
        Grid::region(self.min, self.max, self.spacing)
    }
}

/// A grid of probes on the world's cells of its spacing: its first cell,
/// the spacing and the probes along each axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Grid {
    pub start: IVec3,
    pub spacing: f32,
    pub counts: IVec3,
}

impl Grid {
    pub fn probes(&self) -> usize {
        self.counts.element_product() as usize
    }

    /// A region's grid over `min`..`max`: cells of at most `spacing`, one
    /// past the box on every side (its fade), coarser while it would take
    /// more than [`REGION_SIDE`] a side or [`REGION_PROBES`].
    pub fn region(min: Vec3, max: Vec3, spacing: f32) -> Grid {
        let mut spacing = spacing.max(0.1);
        loop {
            let start = (min / spacing).floor().as_ivec3() - IVec3::ONE;
            let end = (max.max(min) / spacing).ceil().as_ivec3() + IVec3::ONE;
            let counts = end - start + IVec3::ONE;
            if counts.max_element() <= REGION_SIDE && counts.element_product() <= REGION_PROBES {
                return Grid {
                    start,
                    spacing,
                    counts,
                };
            }
            spacing *= 1.25;
        }
    }

    /// Its box's volume, which orders the regions (the smallest first).
    fn volume(&self) -> f32 {
        self.counts.as_vec3().element_product() * self.spacing.powi(3)
    }
}

/// One entry of the field this frame: its grid, its first probe's vec4,
/// its first probe's visibility tile (none: baked), whether it is a
/// region (the gather fades a region over one cell, a cascade over two)
/// and the scale on the light its probes take off surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Entry {
    pub grid: Grid,
    pub first: usize,
    pub tile: Option<usize>,
    pub region: bool,
    pub bounce: f32,
}

/// The slot of world cell `w` in a grid of `counts` probes and the key of
/// the cell it holds (gi_common.wgsl `gi_slot`, `gi_key`).
pub(crate) fn slot_and_key(w: IVec3, counts: IVec3) -> (IVec3, f32) {
    let slot = ((w % counts) + counts) % counts;
    let g = ((w - slot) / counts).to_array().map(|k| k & 255);
    (slot, (g[0] + g[1] * 256 + g[2] * 65536 + 1) as f32)
}

fn flat(s: IVec3, counts: IVec3) -> usize {
    ((s.z * counts.y + s.y) * counts.x + s.x) as usize
}

/// The field's header rows for `entries`: the regions (the smallest box
/// first), then the cascades in their order; and where the volumes a
/// compute pass keeps after the probes start (0: none).
fn header(entries: &[Entry], volumes: usize) -> Vec<[f32; 4]> {
    let mut rows = vec![[0.0; 4]; HEADER_ROWS];
    rows[1][1] = volumes as f32;
    let mut order: Vec<&Entry> = entries.iter().filter(|e| e.region).collect();
    order.sort_by(|a, b| a.grid.volume().total_cmp(&b.grid.volume()));
    let regions = order.len();
    order.extend(entries.iter().filter(|e| !e.region));
    order.truncate(ENTRIES);
    if order.is_empty() {
        return rows;
    }
    rows[0] = [order.len() as f32, 0.0, NORMAL_BIAS, VIEW_BIAS];
    rows[1][0] = regions as f32;
    for (k, e) in order.iter().enumerate() {
        let at = 2 + ENTRY_ROWS * k;
        rows[at] = e.grid.start.as_vec3().extend(e.grid.spacing).to_array();
        rows[at + 1] = e.grid.counts.as_vec3().extend(e.first as f32).to_array();
        rows[at + 2] = [e.tile.map_or(-1.0, |t| t as f32), 0.0, 0.0, 0.0];
    }
    rows
}

/// A baked volume's region grid: its probes' own spacing, the most along
/// any axis.
fn baked_grid(v: &ProbeVolume) -> Option<Grid> {
    let c = v.counts.map(|n| n.clamp(2, 64));
    if (c[0] * c[1] * c[2]) as usize > v.probes.len() {
        return None;
    }
    let size = (v.max - v.min).max(Vec3::splat(1e-3));
    let spacing = (size / (Vec3::from(c.map(|n| n as f32)) - Vec3::ONE)).max_element();
    Some(Grid::region(v.min, v.max, spacing))
}

/// `v`'s probes resampled onto `grid` (trilinear, the box's faces held
/// past it) in the slots they take, each with its state: no offset and
/// the key of the cell its slot holds.
fn resample(v: &ProbeVolume, grid: &Grid) -> Vec<[f32; 4]> {
    let c = v.counts.map(|n| n.clamp(2, 64));
    let at = |x: u32, y: u32, z: u32| &v.probes[((z * c[1] + y) * c[0] + x) as usize];
    let size = (v.max - v.min).max(Vec3::splat(1e-3));
    let mut out = vec![[0.0f32; 4]; RECORD * grid.probes()];
    for z in 0..grid.counts.z {
        for y in 0..grid.counts.y {
            for x in 0..grid.counts.x {
                let w = grid.start + IVec3::new(x, y, z);
                let p = w.as_vec3() * grid.spacing;
                let t = ((p - v.min) / size).clamp(Vec3::ZERO, Vec3::ONE).to_array();
                let g = [0, 1, 2].map(|k| t[k] * (c[k] - 1) as f32);
                let g0 = [0, 1, 2].map(|k| (g[k].floor() as u32).min(c[k] - 2));
                let f = [0, 1, 2].map(|k| g[k] - g0[k] as f32);
                let (slot, key) = slot_and_key(w, grid.counts);
                let record = RECORD * flat(slot, grid.counts);
                out[record] = [0.0, 0.0, 0.0, key];
                for corner in 0..8u32 {
                    let o = [corner & 1, (corner >> 1) & 1, corner >> 2];
                    let weight: f32 = (0..3)
                        .map(|k| if o[k] == 1 { f[k] } else { 1.0 - f[k] })
                        .product();
                    let q = at(g0[0] + o[0], g0[1] + o[1], g0[2] + o[2]);
                    for (ch, qc) in q.iter().enumerate() {
                        for (a, b) in out[record + 1 + ch].iter_mut().zip(qc) {
                            *a += b * weight;
                        }
                    }
                }
            }
        }
    }
    out
}

#[derive(Clone)]
pub(crate) struct BakedRegion {
    entry: Entry,
    volume: ProbeVolume,
    dirty: bool,
}

impl BakedRegion {
    fn matches(&self, entry: Entry, v: &ProbeVolume) -> bool {
        self.entry == entry
            && self.volume.min == v.min
            && self.volume.max == v.max
            && self.volume.counts == v.counts
            && Arc::ptr_eq(&self.volume.probes, &v.probes)
    }
}

/// The field on the GPU: its buffer and moments atlas, the baked regions
/// drawn and the header last written.
pub(crate) struct Field {
    /// Frame binding 8.
    pub buffer: wgpu::Buffer,
    /// Its size in vec4 (it never shrinks).
    capacity: usize,
    /// Frame binding 4.
    pub moments: MomentAtlas,
    /// The baked regions this frame draws, each with its volume.
    pub baked: Vec<BakedRegion>,
    written: Vec<[f32; 4]>,
    /// Monotonic revision bumped whenever probe data or header changes.
    revision: u64,
    /// Counts the times the buffer lost what others keep after its probes.
    remade: u64,
}

/// What [`Field::ensure`] made again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fit {
    /// The buffer, with the probes it held.
    pub moved: bool,
    /// The atlas, empty: the live probes start again.
    pub emptied: bool,
}

/// The frame layout's entry for the buffer, read by `visibility`.
pub(crate) fn layout_entry(visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 8,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

impl Field {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, compute: bool) -> Field {
        Field {
            buffer: Self::made(device, queue, FIRST_CAPACITY),
            capacity: FIRST_CAPACITY,
            moments: MomentAtlas::new(device, compute),
            baked: Vec::new(),
            written: Vec::new(),
            revision: 1,
            remade: 0,
        }
    }

    /// Monotonic revision bumped whenever probe data, buffer allocation, or header changes.
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// Changes when the buffer is made again or restored: what lies after
    /// the probes must be written anew.
    pub(crate) fn remade(&self) -> u64 {
        self.remade
    }

    /// Marks the GPU irradiance field modified (e.g. after live probe relight).
    pub(crate) fn bump(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Whether the written header currently exposes at least one probe entry
    /// (`probe_data.v[0].x > 0`).
    pub(crate) fn has_probes(&self) -> bool {
        self.written.first().is_some_and(|r| r[0] > 0.0)
    }

    /// A buffer of `capacity` vec4, the BRDF table in its header.
    fn made(device: &wgpu::Device, queue: &wgpu::Queue, capacity: usize) -> wgpu::Buffer {
        let buffer = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("irradiance field"),
                size: (capacity * 16) as u64,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            },
        );
        crate::traffic::write_buffer(
            queue,
            &buffer,
            (crate::brdf_table::AT * 16) as u64,
            bytemuck::cast_slice(crate::brdf_table::rows()),
        );
        buffer
    }

    /// The baked regions this frame draws: `volumes` but those whose box a
    /// traced live region (`relit`) holds, at most [`REGIONS`] with the
    /// live ones, laid out from [`HEADER`]. Answers the vec4 the live
    /// probes start at.
    pub fn plan_baked(&mut self, volumes: &[ProbeVolume], relit: &[IrradianceRegion]) -> usize {
        let mut count = 0;
        let mut at = HEADER;
        let room = REGIONS.saturating_sub(relit.len());
        let unlit = volumes.iter().filter(|v| {
            !relit
                .iter()
                .any(|r| r.min.abs_diff_eq(v.min, 1e-3) && r.max.abs_diff_eq(v.max, 1e-3))
        });
        for v in unlit {
            if count == room {
                break;
            }
            let Some(grid) = baked_grid(v) else { continue };
            let entry = Entry {
                grid,
                first: at,
                tile: None,
                region: true,
                bounce: 1.0,
            };
            let new = || BakedRegion {
                entry,
                volume: v.clone(),
                dirty: true,
            };
            if let Some(held) = self.baked.get_mut(count) {
                if !held.matches(entry, v) {
                    *held = new();
                }
            } else {
                self.baked.push(new());
            }
            count += 1;
            at += RECORD * grid.probes();
        }
        self.baked.truncate(count);
        at
    }

    /// Makes the buffer hold its first `probes` vec4 (the header and every
    /// probe) and `volumes` after them, and the atlas `tiles` live probes. A
    /// larger buffer takes the probes of the one before with it: hair that
    /// comes into view must not put out the light of the whole scene.
    pub fn ensure(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        (probes, volumes): (usize, usize),
        tiles: usize,
    ) -> Fit {
        let emptied = self.moments.fit(device, tiles);
        let vec4s = probes + volumes;
        let moved = vec4s > self.capacity;
        if moved {
            // Room to grow by a quarter, of what a pipeline may bind.
            let limits = device.limits();
            let most = limits
                .max_storage_buffer_binding_size
                .min(limits.max_buffer_size)
                / 16;
            let kept = (probes.min(self.capacity) * 16) as u64;
            self.capacity = (vec4s + vec4s / 4).min(most as usize).max(vec4s);
            let buffer = Self::made(device, queue, self.capacity);
            // Before anything else is written to it.
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("irradiance field (grown)"),
            });
            encoder.copy_buffer_to_buffer(&self.buffer, 0, &buffer, 0, kept);
            queue.submit(Some(encoder.finish()));
            self.buffer = buffer;
            self.remade += 1;
        }
        if moved || emptied {
            self.bump();
        }
        Fit { moved, emptied }
    }

    /// Writes the baked regions' probes planned by [`Field::plan_baked`]
    /// when they changed or the buffer was made again.
    pub fn write_baked(&mut self, queue: &wgpu::Queue) -> bool {
        let mut changed = false;
        for region in self.baked.iter_mut().filter(|r| r.dirty) {
            changed = true;
            let e = region.entry;
            let probes = resample(&region.volume, &e.grid);
            region.dirty = false;
            crate::traffic::write_buffer(
                queue,
                &self.buffer,
                (e.first * 16) as u64,
                bytemuck::cast_slice(&probes),
            );
        }
        if changed {
            self.bump();
        }
        changed
    }

    /// Match the CPU cache to the field buffer restored with the live probes.
    pub fn restore(&mut self, baked: &[BakedRegion]) {
        self.baked = baked.to_vec();
        self.remade += 1;
        self.written.clear();
        self.bump();
    }

    /// Writes the field's header for the baked regions, `live` (the probe
    /// GI's live regions and cascades) and the `volumes` after them, when
    /// it changed.
    pub fn write_header(&mut self, queue: &wgpu::Queue, live: &[Entry], volumes: usize) {
        let entries: Vec<Entry> = self
            .baked
            .iter()
            .map(|r| r.entry)
            .chain(live.iter().copied())
            .collect();
        let rows = header(&entries, volumes);
        if rows == self.written {
            return;
        }
        crate::traffic::write_buffer(queue, &self.buffer, 0, bytemuck::cast_slice(&rows));
        self.written = rows;
        self.bump();
    }

    /// The GPU memory it holds, in bytes.
    pub fn bytes(&self) -> u64 {
        self.buffer.size() + self.moments.bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_marks_probe_presence() {
        let empty = header(&[], 0);
        assert_eq!(empty[0][0], 0.0);

        let entry = Entry {
            grid: Grid::region(Vec3::ZERO, Vec3::splat(4.0), 2.0),
            first: HEADER,
            tile: None,
            region: true,
            bounce: 1.0,
        };
        let populated = header(&[entry], 0);
        assert_eq!(populated[0][0], 1.0);

        // The coats' volumes are found with probes and without.
        assert_eq!(header(&[], 640)[1][1], 640.0);
        assert_eq!(header(&[entry], 640)[1][..2], [1.0, 640.0]);
    }

    /// A coat's grids share the buffer with the probes and need a larger one
    /// the first time a scene draws any: the probes come through it lit.
    #[test]
    #[ignore = "requires GPU"]
    fn hair_that_comes_into_view_leaves_the_probes_their_light() {
        use crate::{Groom, GroomStyle, Material, RenderDesc, RenderScene, RenderTarget, Renderer};
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: 64,
            height: 64,
            ..Default::default()
        })
        .unwrap();
        let mut scene = RenderScene::new();
        scene.frame.quality.gi_cascades = 4;
        let ground = scene.add_mesh(crate::shapes::cuboid(Vec3::new(20.0, 0.2, 20.0)));
        let plain = scene.add_material(Material::default());
        scene.add_instance(ground, plain, glam::Mat4::IDENTITY);
        let baked = ProbeVolume {
            min: Vec3::new(-2.0, 0.5, -2.0),
            max: Vec3::new(2.0, 2.5, 2.0),
            counts: [2; 3],
            probes: Arc::new(vec![[[0.1, 0.2, 0.3, 0.4]; 3]; 8]),
        };
        let first_live = HEADER + RECORD * baked_grid(&baked).unwrap().probes();
        scene.lighting.baked.volumes.push(baked);
        let mut draw = |scene: &mut RenderScene| {
            scene.frame.tick += 1;
            renderer.render(scene, &RenderTarget::Offscreen).unwrap();
            let live = renderer.gi_probes.as_ref().unwrap().entries();
            let probes: usize = live.iter().map(|e| e.grid.probes()).sum();
            let bytes = ((first_live + RECORD * probes) * 16) as u64;
            let read = crate::traffic::create_buffer(
                &renderer.device,
                &wgpu::BufferDescriptor {
                    label: None,
                    size: bytes,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                },
            );
            let field = &renderer.lights.field;
            let mut encoder = renderer.device.create_command_encoder(&Default::default());
            encoder.copy_buffer_to_buffer(&field.buffer, 0, &read, 0, bytes);
            renderer.queue.submit([encoder.finish()]);
            let remade = field.remade();
            let slice = read.slice(..);
            crate::traffic::map_async(&slice, wgpu::MapMode::Read, |r| r.unwrap());
            renderer.wait_idle().unwrap();
            let rows: Vec<[f32; 4]> =
                bytemuck::cast_slice(&slice.get_mapped_range().unwrap()).to_vec();
            (rows, remade)
        };
        for _ in 0..63 {
            draw(&mut scene);
        }
        let (before, held) = draw(&mut scene);

        let scalp = crate::Scalp {
            positions: vec![Vec3::Y, Vec3::Y + Vec3::X * 0.1, Vec3::Y + Vec3::Z * 0.1],
            indices: vec![0, 2, 1],
            colors: vec![],
        };
        let style = GroomStyle {
            seed: 1,
            guides: 3,
            strands: 40,
            segments: 4,
            length: 0.15,
            width: 0.001,
            clump: 0.0,
            curl: 0.0,
            turns: 0.0,
            comb: Vec3::ZERO,
            flow: vec![],
            lengths: vec![],
            tip_colors: vec![],
            tip_start: 0.0,
            density: vec![],
            roots: vec![],
            edges: vec![],
            stiffness: 0.25,
            drag: 5.0,
            separation: 0.0,
            hang: None,
            tied: false,
        };
        let groom = Groom::new(&scalp, &style).unwrap();
        let coat = scene.add_mesh(crate::shapes::cuboid(Vec3::ONE));
        assert!(scene.set_strands(coat, &groom));
        scene.add_instance(coat, plain, glam::Mat4::IDENTITY);
        let (after, remade) = draw(&mut scene);

        assert_ne!(held, remade, "the hair took a larger buffer");
        assert_ne!(after[1][1], 0.0, "and is in it");
        let baked = |rows: &[[f32; 4]]| rows[HEADER..first_live].to_vec();
        assert!(baked(&before) == baked(&after), "the baked probes changed");
        let light = |rows: &[[f32; 4]]| -> Vec<f32> {
            (rows[first_live..].chunks(RECORD))
                .map(|r| r[1..].iter().flatten().map(|v| v.abs()).sum())
                .collect()
        };
        let (before, after) = (light(&before), light(&after));
        let lit = before.iter().filter(|l| **l > 0.0).count();
        assert!(lit > before.len() / 2, "{lit} of {}", before.len());
        let out = (before.iter().zip(&after)).filter(|(b, a)| **b > 0.0 && **a == 0.0);
        assert_eq!(out.count(), 0, "probes put out, of {lit} lit");
        let [was, is] = [before, after].map(|l| l.iter().sum::<f32>());
        assert!((is / was - 1.0).abs() < 0.1, "{was} before, {is} after");
    }
}
