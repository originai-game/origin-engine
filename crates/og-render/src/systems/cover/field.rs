//! The cover field: what covers the ground and the sky over it around the
//! camera, as one picture the ground, the blades and the far canopy all
//! read (cover_field.wgsl `cover_at`), so a meadow, a forest and the
//! ground under them read as one surface from near to the horizon.
//!
//! **Clipmap.** [`FieldSize::levels`] levels of [`FieldSize::side`]²
//! texels around the camera, each [`FieldSize::ratio`] times coarser than
//! the one inside it. Each level is a torus fixed to the world: world
//! texel `w` lives in slot `w mod side`, so as the camera moves only the
//! texels that come into a level's window are written, and a reader
//! reads it at the world position's place on the torus. Changes to the year
//! or terrain refresh [`BAND_ROWS`] rows per frame until the torus is current;
//! changes to the covers refresh it all at once.
//!
//! **Texels** (cover_field_update.wgsl): each cover's chance there by the
//! kernel's rules (the same `cover_growth` the copies and blades grow by,
//! read from the terrain's tiles at the pyramid level matching the
//! texel, its clearings and waters), thinned by its density map, times
//! how much of the ground or the sky its growth hides
//! ([`super::field_inputs`]); from those the premultiplied mean colours
//! of the ground's cover and of the canopy (each through the year), the
//! canopy's height and its crowns' shape, how damp the ground is and how
//! dry its cover, and from how far each stands in for its copies.
//!
//! **Storage.** One `rgba32uint` texel a level, its values as bytes (the
//! colours' square roots), read-only storage to the readers and filtered
//! in cover_field.wgsl: the
//! readers' sampled-texture slots (16 a stage on the compatibility floor)
//! are spent.
//!
//! **Readers** bind it in their own group through the fields' contract
//! ([`crate::fields::cover_field`]: [`CoverField::reader`]); without
//! compute, or with nothing growing, the field holds no level and
//! `cover_at` answers 0.
//!
//! **The far canopy** (`cover_canopy_far`): past the distance a tree
//! cover's copies end ([`FieldCover::handoff`], the copies' own reach),
//! the ground's surface takes the canopy's colour and light, and where
//! the vertex stage reads storage, its height: one continuous canopy to
//! the horizon in place of the copies, faded in over the band they fade
//! out over.
//!
//! [`FieldCover::handoff`]: super::field_inputs::FieldCover::handoff

use super::field_inputs::{
    CoverGpu, FieldCover, MAX_COVERS, MAX_DENSITY_MAPS, NO_AREA, Reach, covers_of,
};
use super::field_mesh::MeshLooks;
use super::ground::ground_of;
use crate::fields::cover_field::{CoverRead, FADE, FORMAT, TALLEST};
use crate::ground::{GroundDraw, GroundGpu};
use glam::{Mat4, Vec3};
use std::hash::{Hash, Hasher};

/// The most levels a field holds.
pub(crate) const MAX_LEVELS: usize = 4;
/// Rows of each level rewritten every frame.
const BAND_ROWS: u32 = 32;
/// Where the far canopy starts with no tree to hand over from (m).
const NEVER: f32 = 1e30;
/// The update's uniform slot (the dynamic offset's alignment).
const SLOT: u64 = 256;

/// A field's extent: its levels, their texels per side, the finest
/// level's texel (m) and each level's over the one inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FieldSize {
    pub levels: u32,
    pub side: u32,
    pub finest: f32,
    pub ratio: f32,
}

impl FieldSize {
    /// The field `quality` draws ([`VegetationBudget`]'s levels and side),
    /// from 1 m texels, each level 4 times coarser (at 256²: windows of
    /// 256 m, 1 km, 4 km and 16 km), so a wood's outline holds a few
    /// texels a kilometre out.
    ///
    /// [`VegetationBudget`]: super::budget::VegetationBudget
    pub(crate) fn of(quality: &crate::RenderQuality) -> FieldSize {
        let b = super::budget::VegetationBudget::of(quality.vegetation);
        FieldSize {
            levels: b.field_levels.min(MAX_LEVELS as u32),
            side: b.field_size.max(1),
            finest: 1.0,
            ratio: 4.0,
        }
    }

    fn texel(&self, level: u32) -> f32 {
        self.finest * self.ratio.powi(level as i32)
    }

    /// No field: one texel, no level.
    const NONE: FieldSize = FieldSize {
        levels: 0,
        side: 1,
        finest: 1.0,
        ratio: 4.0,
    };
}

/// `CoverFieldView` in cover_field.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct ViewGpu {
    info: [f32; 4],
    level: [[f32; 4]; MAX_LEVELS],
    wrap: [[f32; 4]; MAX_LEVELS],
}

/// `CoverFieldUpdate` in cover_field_update.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct UpdateGpu {
    to_terrain: [[f32; 4]; 4],
    window: [i32; 4],
    shape: [f32; 4],
    rows: [u32; 4],
    corner: [f32; 4],
    ground: [f32; 4],
    start: [i32; 4],
    year: [[f32; 4]; 2],
}

/// The update's pipeline and what it binds (made with compute).
struct Update {
    out_layout: wgpu::BindGroupLayout,
    out_group: wgpu::BindGroup,
    job_layout: wgpu::BindGroupLayout,
    pipeline: Option<crate::deferred::Deferred<[wgpu::ComputePipeline; 2]>>,
    growth: super::growth::Growth,
    sites: wgpu::Buffer,
    uniforms: wgpu::Buffer,
    slots: u64,
    /// What a job binds in place of a density map it does not read, and
    /// how the maps are read.
    blank: wgpu::TextureView,
    sampler: wgpu::Sampler,
    /// Per drawn terrain, its job, covers and their group.
    jobs: Vec<Job>,
}

/// A drawn terrain's part of the update.
struct Planned {
    model: Mat4,
    size: glam::Vec2,
    cell: glam::Vec2,
    corner: [i32; 2],
    covers: u32,
}

struct Job {
    job: wgpu::Buffer,
    covers: wgpu::Buffer,
    uploaded: Option<u64>,
    /// Its group and the density maps it binds.
    group: Option<(Maps, wgpu::BindGroup, wgpu::BindGroup)>,
}

/// A job's density maps, a texture and its revision each.
type Maps = [Option<(crate::TextureHandle, u64)>; MAX_DENSITY_MAPS];

/// A frame's update: the terrain draw and job index, line count and
/// uniform offset per dispatch.
#[derive(Default)]
pub(crate) struct CoverFieldFrame {
    dispatches: Vec<(usize, u32, u32)>,
    groups: u32,
}

impl CoverFieldFrame {
    #[inline]
    pub(crate) fn has_work(&self) -> bool {
        !self.dispatches.is_empty()
    }
}

pub(crate) struct CoverField {
    size: FieldSize,
    texels: wgpu::TextureView,
    view: wgpu::Buffer,
    revision: u64,
    windows: [Option<[i32; 2]>; MAX_LEVELS],
    band: u32,
    remaining: u32,
    ground_and_year: u64,
    inputs: u64,
    update: Option<Update>,
    looks: MeshLooks,
    limits: Vec<super::limits::CoverLimit>,
}

/// The field's texels: a layer a level.
fn texture(device: &wgpu::Device, size: FieldSize) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("cover field"),
        size: wgpu::Extent3d {
            width: size.side,
            height: size.side,
            depth_or_array_layers: size.levels.max(1),
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::STORAGE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
    });
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// The update's module (cover_field_update.wgsl and what it reads).
pub(crate) fn update_source() -> String {
    [
        &format!("const COVER_TALLEST: f32 = {TALLEST:?};\n"),
        crate::LIBRARY_WGSL,
        crate::foliage::WIND_WGSL,
        crate::foliage::WIND_LEAN_WGSL,
        crate::foliage::WGSL,
        crate::ground::TERRAIN_WGSL,
        &og_cover::gpu::wgsl::copy_source(2, 0, super::ground::WGSL),
        wgsl!("cover_field_update.wgsl"),
    ]
    .concat()
}

impl CoverField {
    /// An empty field; with `compute` its update can run.
    pub(crate) fn new(
        device: &wgpu::Device,
        compute: bool,
        growth: super::growth::Growth,
    ) -> CoverField {
        let size = FieldSize::NONE;
        let texels = self::texture(device, size);
        let view = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("cover field view"),
                size: std::mem::size_of::<ViewGpu>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let mut field = CoverField {
            size,
            texels,
            view,
            revision: 0,
            windows: [None; MAX_LEVELS],
            band: 0,
            remaining: 0,
            ground_and_year: 0,
            inputs: 0,
            update: None,
            looks: MeshLooks::default(),
            limits: Vec::new(),
        };
        if compute {
            field.update = Some(Update::new(device, &field, growth));
        }
        field
    }

    /// Bumped whenever the textures are made again: a reader's group
    /// made from [`Self::reader`] is stale past it.
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// It as a reader binds it.
    pub(crate) fn reader(&self) -> CoverRead<'_> {
        CoverRead {
            view: &self.view,
            texels: &self.texels,
        }
    }

    /// Sizes the field for `scene` (before its readers bind it: a new size
    /// makes new texels and bumps [`Self::revision`]).
    pub(crate) fn resize(&mut self, device: &wgpu::Device, scene: &crate::RenderScene) {
        let grows = !scene.world.grass.is_empty() || !scene.world.scatters.is_empty();
        let want = if self.update.is_some() && grows && !scene.world.terrains.is_empty() {
            FieldSize::of(&scene.frame.quality)
        } else {
            FieldSize::NONE
        };
        if want.side == self.size.side && want.levels == self.size.levels {
            return;
        }
        self.texels = self::texture(device, want);
        self.size = want;
        self.revision += 1;
        self.windows = [None; MAX_LEVELS];
        if let Some(u) = &mut self.update {
            u.sites = Update::sites(device, want.side);
            for j in &mut u.jobs {
                j.group = None;
            }
            u.out_group =
                Update::out_group_with(device, &u.out_layout, &u.uniforms, &self.texels, &u.sites);
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn start(&mut self, device: &wgpu::Device, layout: &wgpu::BindGroupLayout) {
        if self.size.levels > 0
            && let Some(update) = &mut self.update
        {
            update.start(device, layout);
        }
    }

    /// The canopy each placing scatter of `scene` holds
    /// (`cover/canopy.rs`): what the covers placed after it and the
    /// terrain's blades grow under. Notes what the frame's bounds leave
    /// out ([`Self::limits`]).
    pub(crate) fn canopies(&mut self, scene: &crate::RenderScene) -> Vec<u32> {
        let shares = super::canopy::shares(scene, &mut self.looks);
        self.limits = super::limits::of(scene, &shares);
        shares
    }

    /// The covers of the last frame's scene left out of something by the
    /// renderer's bounds (`cover/limits.rs`).
    pub(crate) fn limits(&self) -> &[super::limits::CoverLimit] {
        &self.limits
    }

    /// Plans this frame's update over the drawn terrains `draws`, the
    /// camera at `eye` (the frame's coordinates) with `focal` pixels per
    /// unit of tangent. `textures(t)`: texture `t`'s view and revision
    /// once uploaded (the covers' density maps).
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(crate) fn prepare<'t>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
        eye: Vec3,
        focal: f32,
        ground: &dyn GroundGpu,
        draws: &[impl GroundDraw],
        textures: &dyn Fn(crate::TextureHandle) -> Option<(&'t wgpu::TextureView, u64)>,
    ) -> CoverFieldFrame {
        let want = self.size;
        let mut view = ViewGpu::default();
        let mut frame = CoverFieldFrame::default();
        let origin = scene.frame.origin;
        let reach = super::budget::VegetationBudget::of(scene.frame.quality.vegetation)
            .meadow_reach(scene, focal);
        view.info = [want.levels as f32, want.side as f32, reach, NEVER];
        let Some(update) = &mut self.update else {
            crate::traffic::write_buffer(queue, &self.view, 0, bytemuck::bytes_of(&view));
            return frame;
        };
        if want.levels == 0 || draws.is_empty() {
            view.info[0] = 0.0;
            crate::traffic::write_buffer(queue, &self.view, 0, bytemuck::bytes_of(&view));
            return frame;
        }
        // Don't advance the clipmap windows until the update can actually
        // run. Waiting at encode would replay an unfinished web ticket inline.
        if ground.group_layout().is_none_or(|layout| {
            let pipeline = update.start(device, layout);
            cfg!(target_arch = "wasm32")
                && (pipeline.ready().is_none() || update.growth.ready().is_none())
        }) {
            view.info[0] = 0.0;
            crate::traffic::write_buffer(queue, &self.view, 0, bytemuck::bytes_of(&view));
            return frame;
        }
        self.looks.keep(scene);
        // Each drawn terrain's covers as the kernel's job and the field's table.
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let mut jobs: Vec<Option<Planned>> = Vec::new();
        update.jobs.truncate(draws.len());
        for (i, d) in draws.iter().enumerate() {
            let t = &scene.world.terrains[d.terrain()];
            let Some(layout) = ground.layout_of(t.terrain.index()) else {
                jobs.push(None);
                continue;
            };
            let covers: Vec<FieldCover> = covers_of(scene, d.terrain(), focal, &mut self.looks);
            for c in covers.iter().filter(|c| c.reach == Reach::Canopy) {
                view.info[3] = view.info[3].min(c.handoff * (1.0 - FADE));
            }
            let mut cg = ground_of(&layout, &t.layers, t.moisture);
            // What keeps every cover out (cover/clear.rs): the terrain's
            // clearings and water, as the copies and the blades read them.
            let clear = super::clear::of(scene, t.transform, &layout);
            cg.ground.clearings = clear.clearings.clone();
            cg.ground.water = clear.water.clone();
            // The job's rules: the copies' in their order, then the
            // blades', which grow by the canopy every copy cover holds.
            let mut placed: Vec<usize> = (0..covers.len()).collect();
            placed.sort_by_key(|&n| covers[n].reach == Reach::Blades);
            let rules: Vec<_> = placed.iter().map(|&n| covers[n].rule.clone()).collect();
            let Ok(job) = og_cover::gpu::job(&cg.ground, &rules, &cg.rasters, NO_AREA, NO_AREA)
            else {
                jobs.push(None);
                continue;
            };
            // The covers' density maps the job binds (the first ones
            // uploaded), and each cover's own.
            let mut maps: Maps = [None; MAX_DENSITY_MAPS];
            let mut views: [Option<&wgpu::TextureView>; MAX_DENSITY_MAPS] =
                [None; MAX_DENSITY_MAPS];
            let mut table = [CoverGpu::default(); MAX_COVERS];
            for (n, c) in covers.iter().enumerate() {
                let map = c.density_map.and_then(|h| {
                    let (view, revision) = textures(h)?;
                    let at = maps
                        .iter()
                        .position(|m| m.is_some_and(|(o, _)| o == h))
                        .or_else(|| maps.iter().position(Option::is_none))?;
                    maps[at] = Some((h, revision));
                    views[at] = Some(view);
                    Some(at)
                });
                let k = placed
                    .iter()
                    .position(|&m| m == n)
                    .and_then(|at| job.order.iter().position(|o| *o == at))
                    .unwrap_or(n);
                table[n] = c.gpu(k, map);
            }
            let mut data = std::collections::hash_map::DefaultHasher::new();
            bytemuck::bytes_of(&job.gpu).hash(&mut data);
            clear.key.hash(&mut data);
            bytemuck::cast_slice::<_, u8>(&table).hash(&mut data);
            let fingerprint = data.finish();
            fingerprint.hash(&mut hasher);
            // Brush strokes must change the ground tint with the blades.
            // The rolling refresh for arriving tiles can lag by a full sweep.
            scene.terrain_revision(t.terrain.index()).hash(&mut hasher);
            t.transform
                .to_cols_array()
                .map(f32::to_bits)
                .hash(&mut hasher);
            maps.hash(&mut hasher);
            if update.jobs.len() <= i {
                update.jobs.push(Job::new(device));
            }
            let j = &mut update.jobs[i];
            // The job's header and the words it carries: a longer one
            // takes a larger buffer, and a group over it.
            if j.job.size() < job.byte_len() as u64 {
                j.job = Job::job_buffer(device, (job.byte_len() as u64).next_power_of_two());
                j.group = None;
            }
            if j.group.as_ref().is_none_or(|(m, ..)| *m != maps) {
                let group = j.group_with(
                    device,
                    &update.job_layout,
                    &views,
                    &update.blank,
                    &update.sampler,
                );
                let sites = update
                    .growth
                    .group(device, &j.job, j.job.size(), &update.sites);
                j.group = Some((maps, group, sites));
            }
            if j.uploaded != Some(fingerprint) {
                crate::traffic::write_buffer(queue, &j.job, 0, &job.bytes());
                crate::traffic::write_buffer(queue, &j.covers, 0, bytemuck::cast_slice(&table));
                j.uploaded = Some(fingerprint);
            }
            let quads = glam::Vec2::new((layout.columns - 1) as f32, (layout.rows - 1) as f32);
            jobs.push(Some(Planned {
                model: t.transform,
                size: layout.size,
                cell: layout.size / quads,
                corner: super::ground::CoverFrame::of(&layout).corner(),
                covers: covers.len() as u32,
            }));
        }
        let inputs = hasher.finish();
        let full = inputs != self.inputs;
        self.inputs = inputs;
        let year = crate::foliage::LeafCalendar::gpu(scene.atmosphere.leaves);
        let mut changes = std::collections::hash_map::DefaultHasher::new();
        bytemuck::bytes_of(&year).hash(&mut changes);
        for d in draws {
            d.content().hash(&mut changes);
        }
        let key = changes.finish();
        if key != self.ground_and_year {
            self.remaining = want.side;
            self.ground_and_year = key;
        }
        let band_rows = self.remaining.min(BAND_ROWS);
        let side = want.side as i32;
        let world = eye + origin;
        let mut rows = Vec::new();
        for l in 0..want.levels {
            let t = want.texel(l);
            let lo = [
                (f64::from(world.x) / f64::from(t)).floor() as i32 - side / 2,
                (f64::from(world.z) / f64::from(t)).floor() as i32 - side / 2,
            ];
            let old = self.windows[l as usize]
                .filter(|_| !full)
                .unwrap_or([i32::MIN / 2; 2]);
            self.windows[l as usize] = Some(lo);
            let span = f64::from(want.side) * f64::from(t);
            let inv = 1.0 / span;
            let half = span as f32 * 0.5;
            let corner = [
                (f64::from(lo[0]) * f64::from(t) - f64::from(origin.x)) as f32,
                (f64::from(lo[1]) * f64::from(t) - f64::from(origin.z)) as f32,
            ];
            view.level[l as usize] = [corner[0] + half, corner[1] + half, half, inv as f32];
            view.wrap[l as usize] = [
                (f64::from(origin.x) * inv).rem_euclid(1.0) as f32,
                (f64::from(origin.z) * inv).rem_euclid(1.0) as f32,
                0.0,
                0.0,
            ];
            if old == lo && band_rows == 0 {
                continue;
            }
            // One line per entering row, column or refresh row. When they
            // would cost a full level, visit the torus in storage order.
            let lines = (band_rows
                + lo[0].abs_diff(old[0]).min(want.side)
                + lo[1].abs_diff(old[1]).min(want.side))
            .min(want.side);
            let mut first = true;
            for (k, j) in jobs.iter().enumerate() {
                let Some(p) = j else { continue };
                // The pyramid level whose samples are as far apart as the texels.
                let along = crate::ground::horizontal_scale(p.model).max(1e-6);
                let lod = (t / (p.cell.x * along).max(1e-3)).log2().floor().max(0.0);
                rows.push(UpdateGpu {
                    to_terrain: p.model.inverse().to_cols_array_2d(),
                    window: [lo[0], lo[1], old[0], old[1]],
                    shape: [t, want.side as f32, l as f32, f32::from(u8::from(full))],
                    rows: [self.band % want.side, band_rows, u32::from(first), p.covers],
                    corner: [corner[0], corner[1], p.size.x, p.size.y],
                    ground: [lod, 0.0, p.cell.x, p.cell.y],
                    start: [p.corner[0], p.corner[1], 0, 0],
                    year,
                });
                first = false;
                frame.dispatches.push((k, lines, 0));
            }
        }
        self.remaining -= band_rows;
        self.band = (self.band + band_rows) % want.side;
        crate::traffic::write_buffer(queue, &self.view, 0, bytemuck::bytes_of(&view));
        update.reserve(device, &self.texels, rows.len() as u64);
        for (n, r) in rows.iter().enumerate() {
            crate::traffic::write_buffer(
                queue,
                &update.uniforms,
                n as u64 * SLOT,
                bytemuck::bytes_of(r),
            );
            frame.dispatches[n].2 = (n as u64 * SLOT) as u32;
        }
        frame.groups = want.side / 64;
        frame
    }

    /// Records the frame's update (before every pass that reads it).
    pub(crate) fn encode(
        &self,
        encoder: &mut crate::Encoder,
        frame: &CoverFieldFrame,
        draws: &[impl GroundDraw],
    ) {
        let Some(u) = &self.update else { return };
        if frame.dispatches.is_empty() {
            return;
        }
        let Some([sites, pipeline]) = u.pipeline.as_ref().map(|p| p.wait()) else {
            return;
        };
        let growth = u.growth.pipeline().wait();
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cover field"),
            timestamp_writes: None,
        });
        for &(draw, lines, offset) in &frame.dispatches {
            let Some((_, group, growth_group)) = &u.jobs[draw].group else {
                continue;
            };
            pass.set_bind_group(0, &u.out_group, &[offset]);
            pass.set_bind_group(1, draws[draw].group(), &[0]);
            pass.set_bind_group(2, group, &[]);
            pass.set_pipeline(sites);
            pass.dispatch_workgroups(frame.groups, lines, 1);
            pass.set_bind_group(0, growth_group, &[0]);
            pass.set_pipeline(growth);
            pass.dispatch_workgroups(frame.groups, lines, 1);
            pass.set_bind_group(0, &u.out_group, &[offset]);
            pass.set_pipeline(pipeline);
            pass.dispatch_workgroups(frame.groups, lines, 1);
        }
    }
}

impl Update {
    fn sites(device: &wgpu::Device, side: u32) -> wgpu::Buffer {
        crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("cover field sites"),
                size: u64::from(side * side) * 5 * 16,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            },
        )
    }

    fn new(device: &wgpu::Device, field: &CoverField, growth: super::growth::Growth) -> Update {
        let cs = wgpu::ShaderStages::COMPUTE;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty,
            count: None,
        };
        let store = |format| wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format,
            view_dimension: wgpu::TextureViewDimension::D2Array,
        };
        let out_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cover field"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<UpdateGpu>() as u64
                        ),
                    },
                ),
                entry(1, store(FORMAT)),
                entry(
                    2,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        let job_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cover field job"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    2 + MAX_DENSITY_MAPS as u32,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ]
            .into_iter()
            .chain((0..MAX_DENSITY_MAPS as u32).map(|m| {
                entry(
                    2 + m,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                )
            }))
            .collect::<Vec<_>>(),
        });
        let blank = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("cover field density (none)"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cover field density"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let uniforms = Self::uniforms(device, 16);
        let sites = Self::sites(device, field.size.side);
        let out_group = Self::out_group_with(device, &out_layout, &uniforms, &field.texels, &sites);
        Update {
            growth,
            sites,
            out_layout,
            out_group,
            job_layout,
            pipeline: None,
            uniforms,
            slots: 16,
            blank,
            sampler,
            jobs: Vec::new(),
        }
    }

    fn uniforms(device: &wgpu::Device, slots: u64) -> wgpu::Buffer {
        crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("cover field update"),
                size: slots * SLOT,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        )
    }

    fn out_group_with(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniforms: &wgpu::Buffer,
        texels: &wgpu::TextureView,
        sites: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cover field"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: uniforms,
                        offset: 0,
                        size: wgpu::BufferSize::new(std::mem::size_of::<UpdateGpu>() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(texels),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: sites.as_entire_binding(),
                },
            ],
        })
    }

    /// Room for `rows` dispatches' uniforms (the out group made again
    /// with a larger buffer).
    fn reserve(&mut self, device: &wgpu::Device, texels: &wgpu::TextureView, rows: u64) {
        if rows <= self.slots {
            return;
        }
        self.slots = rows.next_power_of_two();
        self.uniforms = Self::uniforms(device, self.slots);
        self.out_group = Self::out_group_with(
            device,
            &self.out_layout,
            &self.uniforms,
            texels,
            &self.sites,
        );
    }

    fn start(
        &mut self,
        device: &wgpu::Device,
        terrain: &wgpu::BindGroupLayout,
    ) -> &crate::deferred::Deferred<[wgpu::ComputePipeline; 2]> {
        self.pipeline.get_or_insert_with(|| {
            self.growth.start(device, terrain);
            Self::pipeline(device, &self.out_layout, terrain, &self.job_layout)
        })
    }

    fn pipeline(
        device: &wgpu::Device,
        out: &wgpu::BindGroupLayout,
        terrain: &wgpu::BindGroupLayout,
        job: &wgpu::BindGroupLayout,
    ) -> crate::deferred::Deferred<[wgpu::ComputePipeline; 2]> {
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("cover field"),
                source: wgpu::ShaderSource::Wgsl(update_source().into()),
            },
        );
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cover field"),
            bind_group_layouts: &[Some(out), Some(terrain), Some(job)],
            immediate_size: 0,
        });
        let device = device.clone();
        let pipeline = crate::deferred::Deferred::anywhere(move || {
            let make = |entry| {
                crate::traffic::create_compute_pipeline(
                    &device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some("cover field"),
                        layout: Some(&layout),
                        module: &module,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            };
            [make("cover_field_sites"), make("cover_field_update")]
        });
        crate::deferred::Start::start(&pipeline);
        pipeline
    }
}

impl Job {
    fn new(device: &wgpu::Device) -> Job {
        let make = |label, size: u64, usage| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        };
        Job {
            job: Job::job_buffer(device, og_cover::gpu::JOB_MIN_BYTES),
            uploaded: None,
            covers: make(
                "cover field covers",
                (MAX_COVERS * std::mem::size_of::<CoverGpu>()) as u64,
                wgpu::BufferUsages::UNIFORM,
            ),
            group: None,
        }
    }

    /// A buffer of `size` bytes for the kernel's job (og-cover `Job::bytes`).
    fn job_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("cover field job"),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        )
    }

    /// Its group over `maps` (`blank` where a slot holds none).
    fn group_with(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        maps: &[Option<&wgpu::TextureView>; MAX_DENSITY_MAPS],
        blank: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 0,
                resource: self.job.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: self.covers.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2 + MAX_DENSITY_MAPS as u32,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ];
        for (m, view) in maps.iter().enumerate() {
            entries.push(wgpu::BindGroupEntry {
                binding: 2 + m as u32,
                resource: wgpu::BindingResource::TextureView(view.unwrap_or(blank)),
            });
        }
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cover field job"),
            layout,
            entries: &entries,
        })
    }
}
