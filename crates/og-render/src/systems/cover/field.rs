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
//! or a terrain's tiles, or how far its copies reach (a camera that zooms),
//! refresh [`BAND_ROWS`] rows per frame until the torus is current; a
//! terrain that comes, goes or changes, or its covers, refresh what it lies
//! under at once. What a terrain lies under none of costs it nothing.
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
/// How far a cover's reach, as the texels code it, may stray from what they
/// hold before they are written again: 3% of the distance, within the copies'
/// own fade.
const REACH_HELD: f32 = 0.0036;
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
    look: [f32; 4],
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
    part: [i32; 4],
    stale: [i32; 4],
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
    /// The covers of one terrain `sites` has planes for.
    weighed: u32,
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
    /// The ground it lies over.
    over: Rect,
    size: glam::Vec2,
    cell: glam::Vec2,
    corner: [i32; 2],
    covers: u32,
}

struct Job {
    job: wgpu::Buffer,
    covers: wgpu::Buffer,
    uploaded: Option<u64>,
    /// The trees' shade it was uploaded with.
    shade: super::edits::Uploaded,
    /// The covers' reaches the texels hold, and the terrain's key as
    /// they were written.
    reaches: (u64, [f32; MAX_COVERS]),
    /// Its group and the density maps it binds.
    group: Option<(Maps, wgpu::BindGroup, wgpu::BindGroup)>,
}

/// A job's density maps, a texture and its revision each.
type Maps = [Option<(crate::TextureHandle, u64)>; MAX_DENSITY_MAPS];

/// A frame's update: per dispatch the terrain draw and job index, its
/// workgroups across and down, and its uniform's offset.
#[derive(Default)]
pub(crate) struct CoverFieldFrame {
    dispatches: Vec<(usize, [u32; 2], u32)>,
}

/// A rectangle of the world along its axes: metres, or a level's texels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect<T = f64> {
    lo: [T; 2],
    hi: [T; 2],
}

impl Rect {
    /// What a ground `size` metres across lies over, placed by `model` in a
    /// frame whose origin is at `origin` in the world.
    fn of(model: Mat4, size: glam::Vec2, origin: Vec3) -> Rect {
        let (h, at) = (size * 0.5, model.w_axis);
        let reach = [
            model.x_axis.x.abs() * h.x + model.z_axis.x.abs() * h.y,
            model.x_axis.z.abs() * h.x + model.z_axis.z.abs() * h.y,
        ];
        let middle = [
            f64::from(at.x) + f64::from(origin.x),
            f64::from(at.z) + f64::from(origin.z),
        ];
        let side = |s: f64| std::array::from_fn(|k| middle[k] + s * f64::from(reach[k]));
        Rect {
            lo: side(-1.0),
            hi: side(1.0),
        }
    }

    /// The texels of `texel` metres it touches, and one more around.
    fn texels(&self, texel: f32) -> Rect<i32> {
        let t = f64::from(texel);
        Rect {
            lo: self.lo.map(|v| (v / t).floor() as i32 - 1),
            hi: self.hi.map(|v| (v / t).ceil() as i32 + 1),
        }
    }
}

impl Rect<i32> {
    fn window(lo: [i32; 2], side: i32) -> Rect<i32> {
        Rect {
            lo,
            hi: lo.map(|v| v + side),
        }
    }

    /// What both hold (`None`: nothing).
    fn meet(&self, o: &Rect<i32>) -> Option<Rect<i32>> {
        let r = Rect {
            lo: std::array::from_fn(|k| self.lo[k].max(o.lo[k])),
            hi: std::array::from_fn(|k| self.hi[k].min(o.hi[k])),
        };
        (r.lo[0] < r.hi[0] && r.lo[1] < r.hi[1]).then_some(r)
    }

    fn area(&self) -> i64 {
        i64::from(self.hi[0] - self.lo[0]) * i64::from(self.hi[1] - self.lo[1])
    }
}

/// What a drawn terrain gave the field, and the ground it lay over.
type Given = (u64, Rect);

/// The grounds a frame writes again, `new` in place of `old`, in the order
/// they are drawn (the last over a texel gives it): of those that came,
/// went or changed. `None`: everything (those that stay changed order).
fn changed(old: &[Given], new: &[Given]) -> Option<Vec<Rect>> {
    let stay = |a: &[Given], b: &[Given]| -> (Vec<Given>, Vec<Rect>) {
        let (stay, go): (Vec<Given>, Vec<Given>) = a.iter().partition(|g| b.contains(g));
        (stay, go.into_iter().map(|g| g.1).collect())
    };
    let (kept, mut gone) = stay(old, new);
    let (still, come) = stay(new, old);
    gone.extend(come);
    (kept == still).then_some(gone)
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
    /// The update [`CoverField::prepare`] last planned is not encoded yet:
    /// `windows` name texels nothing wrote.
    unwritten: bool,
    band: u32,
    remaining: u32,
    /// What the rolling refresh was started by: the year, and each drawn
    /// terrain's tiles.
    year: u64,
    contents: Vec<(u64, u64)>,
    /// What the refresh under way writes (`None`: everything).
    stale: Option<Rect>,
    /// What the texels were written from.
    given: Vec<Given>,
    /// The shade of its trees each was given with (`cover/shade.rs`).
    shades: Vec<u64>,
    update: Option<Update>,
    looks: MeshLooks,
    standing: super::canopy::Standing,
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
            unwritten: false,
            band: 0,
            remaining: 0,
            year: 0,
            contents: Vec::new(),
            stale: None,
            given: Vec::new(),
            shades: Vec::new(),
            update: None,
            looks: MeshLooks::default(),
            standing: super::canopy::Standing::default(),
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
        let covers = match want.levels {
            0 => 0,
            _ => (0..scene.world.terrains.len())
                .map(|t| super::limits::grown_on(scene, t).len().min(MAX_COVERS) as u32)
                .max()
                .unwrap_or(0),
        };
        let same = want.side == self.size.side && want.levels == self.size.levels;
        if same && self.update.as_ref().is_none_or(|u| covers <= u.weighed) {
            return;
        }
        if !same {
            self.texels = self::texture(device, want);
            self.size = want;
            self.revision += 1;
            self.windows = [None; MAX_LEVELS];
        }
        if let Some(u) = &mut self.update {
            u.weighed = covers;
            u.sites = Update::sites(device, want.side, covers);
            for j in &mut u.jobs {
                j.group = None;
            }
            u.out_group =
                Update::out_group_with(device, &u.out_layout, &u.uniforms, &self.texels, &u.sites);
        }
    }

    /// Asks for its pipelines, over the ground's `layout`, once a scene has
    /// something that grows; true when this call did.
    pub(crate) fn start(&mut self, device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> bool {
        let Some(update) = self.update.as_mut().filter(|_| self.size.levels > 0) else {
            return false;
        };
        let first = update.pipeline.is_none();
        update.start(device, layout);
        first
    }

    /// Whether its pipelines were asked for and are not made yet.
    pub(crate) fn compiling(&self) -> bool {
        self.update.as_ref().is_some_and(|u| {
            (u.pipeline.as_ref()).is_some_and(|p| p.poll().is_none() || !u.growth.made())
        })
    }

    /// The canopy each placing scatter of `scene` holds
    /// and the trees its instance sets stand (`cover/canopy.rs`): what the
    /// covers placed after it and the terrain's blades grow under. Notes what the frame's bounds leave
    /// out ([`Self::limits`]).
    pub(crate) fn canopies(&mut self, scene: &crate::RenderScene) -> super::canopy::Canopies {
        let shares = super::canopy::shares(scene, &mut self.looks);
        self.limits = super::limits::of(scene, &shares);
        let trees = self.standing.of(scene, &mut self.looks);
        super::canopy::Canopies { shares, trees }
    }

    /// The trees the instance sets of `scene` stand.
    pub(crate) fn trees(
        &mut self,
        scene: &crate::RenderScene,
    ) -> std::sync::Arc<[super::canopy::Trees]> {
        self.standing.of(scene, &mut self.looks)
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
        canopies: &super::canopy::Canopies,
    ) -> CoverFieldFrame {
        let want = self.size;
        let mut view = ViewGpu::default();
        let natural = f32::from(u8::from(!scene.look.stylise.is_active()));
        view.look[0] = natural;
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
        // run. Waiting at encode would hold a played frame until the pipelines
        // are compiled, and replay an unfinished web ticket inline.
        if ground.group_layout().is_none_or(|layout| {
            update.start(device, layout).ready().is_none() || update.growth.ready().is_none()
        }) {
            view.info[0] = 0.0;
            crate::traffic::write_buffer(queue, &self.view, 0, bytemuck::bytes_of(&view));
            return frame;
        }
        // The texels of a frame that was planned and left are written whole.
        if std::mem::take(&mut self.unwritten) {
            self.windows = [None; MAX_LEVELS];
        }
        self.looks.keep(scene);
        // Each drawn terrain's covers as the kernel's job and the field's table.
        let mut given: Vec<Given> = Vec::new();
        let mut shades: Vec<u64> = Vec::new();
        // The ground whose trees came or went.
        let mut shadowed: Vec<Rect> = Vec::new();
        let mut jobs: Vec<Option<Planned>> = Vec::new();
        // What the terrains lie over whose copies reach farther or less far.
        let mut reached: Vec<Rect> = Vec::new();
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
            let clear = super::clear::of(scene, t, &layout, &canopies.trees);
            cg.ground.clearings = clear.clearings.clone();
            cg.ground.water = clear.water.clone();
            cg.ground.road = clear.road.clone();
            // The job's rules: the copies' in their order, then the
            // blades', which grow by the canopy every copy cover holds.
            let mut placed: Vec<usize> = (0..covers.len()).collect();
            placed.sort_by_key(|&n| matches!(covers[n].reach, Reach::Blades | Reach::Strewn));
            let rules: Vec<_> = placed.iter().map(|&n| covers[n].rule.clone()).collect();
            let shaded = super::edits::shaded(&rules);
            if shaded {
                cg.ground.standing = clear.standing.clone();
                cg.ground.fallen = clear.fallen.clone();
            }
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
            // The reaches apart: they follow the camera's focal length, so
            // a zoom moves them every frame.
            let mut reaches = [0.0; MAX_COVERS];
            for (to, c) in reaches.iter_mut().zip(&mut table) {
                *to = std::mem::take(&mut c.far[0]);
            }
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            bytemuck::bytes_of(&job.still()).hash(&mut hasher);
            clear.key.hash(&mut hasher);
            bytemuck::cast_slice::<_, u8>(&table).hash(&mut hasher);
            // Brush strokes must change the ground tint with the blades.
            // The rolling refresh for arriving tiles can lag by a full sweep.
            scene.terrain_revision(t.terrain.index()).hash(&mut hasher);
            t.transform
                .to_cols_array()
                .map(f32::to_bits)
                .hash(&mut hasher);
            maps.hash(&mut hasher);
            let over = Rect::of(t.transform, layout.size, origin);
            let key = hasher.finish();
            // Over the ground whose shade alone changed since it was given,
            // only that is written again.
            let shade = if shaded { clear.shade.id } else { 0 };
            if let Some(was) = self.given.iter().position(|g| *g == (key, over))
                && self.shades[was] != shade
            {
                let margin = super::edits::read_margin(&rules, &cg.ground, &cg.rasters);
                match clear.shade.ground_since(self.shades[was], margin) {
                    Some(regions) => shadowed.extend(regions.iter().map(|(lo, hi)| {
                        let middle = t.transform.transform_point3(Vec3::new(
                            (lo.x + hi.x) * 0.5,
                            0.0,
                            (lo.y + hi.y) * 0.5,
                        ));
                        let mut at = t.transform;
                        at.w_axis = middle.extend(1.0);
                        Rect::of(at, *hi - *lo, origin)
                    })),
                    None => shadowed.push(over),
                }
            }
            shades.push(shade);
            given.push((key, over));
            if update.jobs.len() <= i {
                update.jobs.push(Job::new(device));
            }
            let j = &mut update.jobs[i];
            let held = j.reaches.1.iter().zip(&reaches);
            if j.reaches.0 != key || held.into_iter().any(|(a, b)| (a - b).abs() > REACH_HELD) {
                // Under another key they are written at once with the rest.
                if j.reaches.0 == key {
                    reached.push(over);
                }
                j.reaches = (key, reaches);
            }
            for (c, reach) in table.iter_mut().zip(j.reaches.1) {
                c.far[0] = reach;
            }
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            bytemuck::bytes_of(&job.still()).hash(&mut hasher);
            clear.key.hash(&mut hasher);
            bytemuck::cast_slice::<_, u8>(&table).hash(&mut hasher);
            let fingerprint = hasher.finish();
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
                j.shade = super::edits::Uploaded::whole(&job, &clear.shade);
            } else if shaded && j.shade.id != clear.shade.id {
                j.shade.follow(queue, &j.job, &job, &clear.shade);
            }
            let quads = glam::Vec2::new((layout.columns - 1) as f32, (layout.rows - 1) as f32);
            jobs.push(Some(Planned {
                model: t.transform,
                over,
                size: layout.size,
                cell: layout.size / quads,
                corner: super::ground::CoverFrame::of(&layout).corner(),
                covers: covers.len() as u32,
            }));
        }
        let changes = changed(&self.given, &given).map(|mut c| {
            c.extend(shadowed);
            c
        });
        (self.given, self.shades) = (given, shades);
        let year = crate::foliage::LeafCalendar::gpu(scene.atmosphere.leaves);
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        bytemuck::bytes_of(&year).hash(&mut hasher);
        natural.to_bits().hash(&mut hasher);
        let key = hasher.finish();
        // A terrain's tiles that came or faded: of those drawn before, what
        // they lie over. One that came is written whole.
        let contents: Vec<(u64, u64)> = draws
            .iter()
            .map(|d| {
                let t = &scene.world.terrains[d.terrain()];
                (t.terrain.index() as u64, d.content())
            })
            .collect();
        let moved: Vec<Rect> = contents
            .iter()
            .zip(&jobs)
            .filter(|(c, _)| self.contents.iter().any(|o| o.0 == c.0 && o.1 != c.1))
            .filter_map(|(_, j)| Some(j.as_ref()?.over))
            .chain(reached)
            .collect();
        self.contents = contents;
        if key != self.year {
            self.year = key;
            self.remaining = want.side;
            self.stale = None;
        } else if !moved.is_empty() {
            let under_way = (self.remaining > 0).then_some(self.stale);
            // Everything stays everything; else what they span together.
            self.stale = match under_way {
                Some(None) => None,
                before => before
                    .flatten()
                    .into_iter()
                    .chain(moved)
                    .reduce(|a, b| Rect {
                        lo: std::array::from_fn(|k| a.lo[k].min(b.lo[k])),
                        hi: std::array::from_fn(|k| a.hi[k].max(b.hi[k])),
                    }),
            };
            self.remaining = want.side;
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
            let old = self.windows[l as usize].replace(lo);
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
            let window = Rect::window(lo, side);
            let whole = [side.unsigned_abs(); 2];
            // What is written at once: a texel two changes hold is written
            // twice alike, unless the window whole costs less.
            let mut parts: Vec<Rect<i32>> = match (&changes, old) {
                (Some(c), Some(_)) => {
                    let under = c.iter().filter_map(|r| r.texels(t).meet(&window));
                    under.collect()
                }
                _ => vec![window],
            };
            if parts.iter().map(Rect::area).sum::<i64>() >= window.area() {
                parts = vec![window];
            }
            let stale = self
                .stale
                .map_or(Some(window), |r| r.texels(t).meet(&window));
            let band_rows = if stale.is_some() { band_rows } else { 0 };
            let old = old.unwrap_or(lo);
            let mut passes: Vec<(Rect<i32>, [u32; 2], bool)> = parts
                .iter()
                .map(|p| {
                    (
                        *p,
                        std::array::from_fn(|k| (p.hi[k] - p.lo[k]) as u32),
                        true,
                    )
                })
                .collect();
            if parts != [window] && (old != lo || band_rows > 0) {
                // One line per entering row, column or refresh row. When they
                // would cost a full level, visit the torus in storage order.
                let lines = (band_rows
                    + lo[0].abs_diff(old[0]).min(want.side)
                    + lo[1].abs_diff(old[1]).min(want.side))
                .min(want.side);
                let reach = if old == lo {
                    stale.unwrap_or(window)
                } else {
                    window
                };
                passes.push((reach, [whole[0], lines], false));
            }
            for (reach, [across, lines], part) in passes {
                let over = |j: &Planned| j.over.texels(t).meet(&reach).is_some();
                let drawn = |only: bool| {
                    let kept = move |j: &&Planned| !only || over(j);
                    jobs.iter()
                        .enumerate()
                        .filter_map(move |(k, j)| Some((k, j.as_ref().filter(kept)?)))
                };
                // With no terrain over it, any one clears it.
                let mut on: Vec<(usize, &Planned)> = drawn(true).collect();
                if on.is_empty() {
                    on.extend(drawn(false).next());
                }
                let apart = |p: &Planned| p.cell.x * crate::ground::horizontal_scale(p.model);
                on.sort_by(|a, b| apart(b.1).total_cmp(&apart(a.1)));
                let stale = stale.filter(|_| band_rows > 0).unwrap_or(Rect {
                    lo: [0; 2],
                    hi: [0; 2],
                });
                for (n, (k, p)) in on.into_iter().enumerate() {
                    // The pyramid level whose samples are as far apart as the texels.
                    let along = crate::ground::horizontal_scale(p.model).max(1e-6);
                    let lod = (t / (p.cell.x * along).max(1e-3)).log2().floor().max(0.0);
                    rows.push(UpdateGpu {
                        to_terrain: p.model.inverse().to_cols_array_2d(),
                        window: [lo[0], lo[1], old[0], old[1]],
                        shape: [t, want.side as f32, l as f32, 0.0],
                        rows: [self.band % want.side, band_rows, n as u32 + 1, p.covers],
                        corner: [corner[0], corner[1], p.size.x, p.size.y],
                        ground: [lod, natural, p.cell.x, p.cell.y],
                        start: [p.corner[0], p.corner[1], 0, 0],
                        part: match part {
                            true => [reach.lo[0], reach.lo[1], across as i32, lines as i32],
                            false => [0; 4],
                        },
                        stale: [stale.lo[0], stale.lo[1], stale.hi[0], stale.hi[1]],
                        year,
                    });
                    frame.dispatches.push((k, [across.div_ceil(64), lines], 0));
                }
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
        self.unwritten = frame.has_work();
        frame
    }

    /// Records the frame's update (before every pass that reads it).
    pub(crate) fn encode(
        &mut self,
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
        self.unwritten = false;
        let growth = u.growth.pipeline().wait();
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cover field"),
            timestamp_writes: None,
        });
        for &(draw, [across, lines], offset) in &frame.dispatches {
            let Some((_, group, growth_group)) = &u.jobs[draw].group else {
                continue;
            };
            pass.set_bind_group(0, &u.out_group, &[offset]);
            pass.set_bind_group(1, draws[draw].group(), &[0]);
            pass.set_bind_group(2, group, &[]);
            pass.set_pipeline(sites);
            pass.dispatch_workgroups(across, lines, 1);
            pass.set_bind_group(0, growth_group, &[0]);
            pass.set_pipeline(growth);
            // Eight groups of eight texels per 64-site strip, each texel
            // sharing its terrain samples across the rules (cover_growth).
            pass.dispatch_workgroups(across, lines, 8);
            pass.set_bind_group(0, &u.out_group, &[offset]);
            pass.set_pipeline(pipeline);
            pass.dispatch_workgroups(across, lines, 1);
        }
    }
}

impl Update {
    /// A level's sites, a plane for every two of `covers`
    /// (cover_growth.wgsl), and whose each texel is
    /// (cover_field_update.wgsl `field_owner`).
    fn sites(device: &wgpu::Device, side: u32, covers: u32) -> wgpu::Buffer {
        crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("cover field sites"),
                size: u64::from(side * side) * u64::from(2 + covers.div_ceil(2)) * 16,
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
        let sites = Self::sites(device, field.size.side, 0);
        let out_group = Self::out_group_with(device, &out_layout, &uniforms, &field.texels, &sites);
        Update {
            growth,
            sites,
            weighed: 0,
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
            shade: Default::default(),
            reaches: (0, [0.0; MAX_COVERS]),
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

#[cfg(test)]
mod tests {
    use crate::{
        Camera, Grass, GrassDraw, RenderScene, Renderer, Terrain, TerrainData, TerrainLayer,
    };
    use glam::{Mat4, Vec2, Vec3};
    use std::sync::Arc;

    /// Grounds of 128 m under grass, each at its place and as high as it says.
    fn scene(grounds: &[(Vec3, f32)], eye: Vec3) -> RenderScene {
        let mut s = RenderScene::new();
        for &(at, height) in grounds {
            add(&mut s, at, height);
        }
        look(&mut s, eye);
        s
    }

    /// Cards that show a quarter of themselves dim the light under them,
    /// and hide the ground, a quarter as much as whole ones.
    #[test]
    fn a_field_of_cards_counts_what_their_picture_keeps() {
        let mut s = RenderScene::new();
        let mut canopy = |kept: usize| {
            let texture = s.add_texture(crate::TextureData {
                width: 8,
                height: 8,
                rgba: (0..64)
                    .flat_map(|i| [255, 255, 255, if i % 4 < kept { 255 } else { 0 }])
                    .collect(),
                ..Default::default()
            });
            let g = Grass {
                texture: Some(texture),
                ..Default::default()
            };
            crate::systems::cover::blades::canopy(&g, &s)[0]
        };
        let (quarter, whole) = (canopy(1), canopy(4));
        assert!((whole / quarter - 4.0).abs() < 1e-4, "{quarter} {whole}");
    }

    /// Wide cards among a meadow's blades leave it where it ended, and end
    /// no farther themselves.
    #[test]
    fn a_field_of_cards_does_not_draw_the_meadow_farther() {
        let budget = crate::VegetationBudget::of(crate::QualityPreset::High);
        let mut s = scene(&[(Vec3::ZERO, 0.0)], Vec3::Y);
        let alone = budget.meadow_reach(&s, 1000.0);
        let texture = Some(s.add_texture(crate::TextureData::default()));
        let cards = Grass {
            texture,
            width: 0.5,
            ..Default::default()
        };
        s.world.grass.push(GrassDraw {
            terrain: 0,
            grass: cards,
        });
        assert!(alone < budget.blade_reach);
        assert_eq!(budget.meadow_reach(&s, 1000.0), alone);
        assert!(budget.cards_reach(&cards, 1000.0, alone) <= alone);
    }

    fn add(s: &mut RenderScene, at: Vec3, height: f32) {
        let h = s.add_terrain(field(height));
        s.world.grass.push(GrassDraw {
            terrain: s.world.terrains.len(),
            grass: Grass {
                density: 60.0,
                noise_scale: 25.0,
                noise_threshold: 0.4,
                ..Default::default()
            },
        });
        s.world.terrains.push(Terrain {
            layers: vec![TerrainLayer::default(); 2],
            transform: Mat4::from_translation(at),
            ..Terrain::new(h)
        });
    }

    fn field(height: f32) -> TerrainData {
        let mut d = TerrainData::flat(Vec2::splat(128.0), 65, 65);
        for (i, h) in Arc::make_mut(&mut d.heights).iter_mut().enumerate() {
            *h = height
                * og_core::math::sin((i % 65) as f32 * 0.4)
                * og_core::math::cos((i / 65) as f32 * 0.3);
        }
        d
    }

    fn look(s: &mut RenderScene, eye: Vec3) {
        s.frame.camera = Camera {
            position: eye,
            target: Vec3::new(eye.x + 90.0, 0.0, 10.0),
            far: 2000.0,
            ..Default::default()
        };
        s.frame.reference = true;
    }

    fn frames(r: &mut Renderer, s: &RenderScene, n: usize) {
        for _ in 0..n {
            r.render(s, &crate::RenderTarget::Offscreen).unwrap();
        }
    }

    fn picture(r: &mut Renderer, s: &RenderScene) -> Vec<u8> {
        let shot = r.capture_frame(s, 0, 0).unwrap().1;
        let wait = std::time::Duration::from_secs(60);
        shot.wait(r, wait).unwrap().pixels
    }

    fn renderer() -> Renderer {
        Renderer::new_blocking(&crate::RenderDesc {
            width: 320,
            height: 180,
            ..Default::default()
        })
        .unwrap()
    }

    #[test]
    #[ignore = "requires GPU; skipped under OG_RENDERER=none"]
    fn grounds_that_come_go_and_change_leave_the_field_a_fresh_one_has() {
        let (near, far) = (Vec3::ZERO, Vec3::new(128.0, 0.0, 0.0));
        let (side, off) = (Vec3::new(0.0, 0.0, 128.0), Vec3::new(5000.0, 0.0, 0.0));
        let eye = Vec3::new(-40.0, 45.0, 0.0);
        let mut r = renderer();
        let mut s = scene(&[(near, 3.0), (side, 2.0), (off, 1.0)], eye);
        frames(&mut r, &s, 12);
        let before = picture(&mut r, &s);
        // One comes, one goes (its draw and its grass), one is another ground.
        add(&mut s, far, 4.0);
        frames(&mut r, &s, 3);
        s.world.terrains.remove(1);
        s.world.grass.remove(1);
        for (i, g) in s.world.grass.iter_mut().enumerate() {
            g.terrain = i;
        }
        s.set_terrain(s.world.terrains[0].terrain, field(6.0));
        frames(&mut r, &s, 3);
        // And the camera has moved on, in both axes.
        let on = eye + Vec3::new(17.0, 0.0, -23.0);
        look(&mut s, on);
        frames(&mut r, &s, 12);
        let after = picture(&mut r, &s);
        let fresh_scene = scene(&[(near, 6.0), (off, 1.0), (far, 4.0)], on);
        let mut fresh = renderer();
        frames(&mut fresh, &fresh_scene, 12);
        assert!(after != before);
        let differ = after
            .iter()
            .zip(&picture(&mut fresh, &fresh_scene))
            .filter(|(a, b)| a.abs_diff(**b) > 1)
            .count();
        assert_eq!(differ, 0, "of {} channels", after.len());
    }

    /// A bare ground buried under a meadow, coarser than it or finer, given
    /// after it or before, leaves the meadow's far colour as it was.
    #[test]
    #[ignore = "requires GPU; skipped under OG_RENDERER=none"]
    fn a_ground_under_a_meadow_leaves_its_colour() {
        let eye = Vec3::new(-40.0, 45.0, 0.0);
        let bury = |s: &mut RenderScene, at: usize, samples: u32| {
            let h = s.add_terrain(TerrainData::flat(Vec2::splat(96.0), samples, samples));
            s.world.terrains.insert(
                at,
                Terrain {
                    layers: vec![TerrainLayer::default(); 2],
                    transform: Mat4::from_translation(Vec3::new(0.0, -60.0, 0.0)),
                    ..Terrain::new(h)
                },
            );
            s.world.grass[0].terrain = 1 - at;
        };
        let shot = |s: &RenderScene| {
            let mut r = renderer();
            frames(&mut r, s, 12);
            picture(&mut r, s)
        };
        let meadow = || scene(&[(Vec3::ZERO, 2.0)], eye);
        let differ =
            |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 1).count();
        let alone = shot(&meadow());
        let bare = {
            let mut s = meadow();
            s.world.grass.clear();
            shot(&s)
        };
        assert!(differ(&alone, &bare) > 1000);
        for (at, samples) in [(1, 33), (0, 33), (1, 129), (0, 129)] {
            let mut s = meadow();
            bury(&mut s, at, samples);
            let differ = differ(&alone, &shot(&s));
            assert_eq!(differ, 0, "ground {at} of {samples} samples");
        }
    }

    /// Ways this could fail: the blades or the ground's tint keep the shade
    /// of a tree that went, or miss one's that came.
    #[test]
    #[ignore = "requires GPU; skipped under OG_RENDERER=none"]
    fn trees_that_come_and_go_leave_the_field_a_fresh_one_has() {
        use crate::systems::cover::canopy::stand;
        let eye = Vec3::new(-40.0, 25.0, 0.0);
        let bare = || {
            let mut s = scene(&[(Vec3::ZERO, 2.0)], eye);
            s.world.grass[0].grass.shade = [0.0, 0.2];
            s
        };
        let (a, b) = (Vec3::new(-5.0, 0.0, -20.0), Vec3::new(10.0, 0.0, 6.0));
        let anew = {
            let (mut fresh, mut s) = (renderer(), bare());
            stand(&mut s, 2, b);
            frames(&mut fresh, &s, 12);
            picture(&mut fresh, &s)
        };
        let (mut r, mut s) = (renderer(), bare());
        stand(&mut s, 1, a);
        frames(&mut r, &s, 12);
        stand(&mut s, 2, b);
        frames(&mut r, &s, 3);
        let both = picture(&mut r, &s);
        s.world.scatters.remove(0);
        s.world.instance_sets.remove(&1);
        frames(&mut r, &s, 12);
        let after = picture(&mut r, &s);
        let differ =
            |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 1).count();
        assert!(differ(&both, &after) > 1000);
        let differ = differ(&after, &anew);
        assert_eq!(differ, 0, "of {} channels", after.len());
    }

    /// Grass over a ground, by the density map it is given.
    #[test]
    #[ignore = "requires GPU; skipped under OG_RENDERER=none"]
    fn blades_grow_by_a_density_map_uploaded_after_they_were_placed() {
        let mut s = scene(&[(Vec3::ZERO, 1.0)], Vec3::new(-20.0, 2.0, 0.0));
        s.world.grass[0].grass.noise_threshold = 0.0;
        let mut r = renderer();
        frames(&mut r, &s, 4);
        // Two maps that each fill a display frame's upload budget, then the
        // density map: nothing grows by it, and its stand-in is not black.
        let side = 2048;
        let texture = |side: u32| crate::TextureData {
            width: side,
            height: side,
            rgba: [0, 0, 0, 255].repeat((side * side) as usize),
            ..Default::default()
        };
        s.add_texture(texture(side));
        s.add_texture(texture(side));
        let bare = s.add_texture(texture(4));
        s.world.grass[0].grass.density_map = Some(bare);
        s.frame.display = true;
        frames(&mut r, &s, 1);
        assert!(
            !r.texture_uploaded(&s, bare),
            "the budget held the map back"
        );
        frames(&mut r, &s, 8);
        assert!(r.texture_uploaded(&s, bare));
        let late = picture(&mut r, &s);
        let mut whole = renderer();
        s.frame.display = false;
        frames(&mut whole, &s, 12);
        let differ = late
            .iter()
            .zip(&picture(&mut whole, &s))
            .filter(|(a, b)| a.abs_diff(**b) > 1)
            .count();
        assert_eq!(differ, 0, "of {} channels", late.len());
    }
}
