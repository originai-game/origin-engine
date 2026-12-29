//! Grass: blades placed on the GPU over a terrain layer, chunk by chunk,
//! once, and drawn every frame from that (R6, `shaders/cover_blades*.wgsl`).
//!
//! A [`GrassDraw`] in [`crate::RenderScene::grass`] grows a field over one
//! of the frame's terrains where its layer shows. Candidates are the
//! points of a progressive blue-noise tile ([`blue_noise_tile`]) copied
//! over 16 m chunks, each copy offset by a hash of its chunk and cell; a
//! candidate is a blade while its rank is below the share its spot keeps
//! (the layer's weight, the density map, holes, clearings and water).
//! Ordered point-major, a chunk's candidates are a progressive sequence
//! too: thinning a chunk by distance is drawing a prefix of its blades.
//!
//! **Filled once** ([`cache`]): a chunk the view needs is filled at the
//! coarsest level (a power-of-two share of the tile's points) its nearest
//! point needs, into pages of a pool, by three compute passes
//! (cover_blades_fill.wgsl: evaluate, scan, compact) that also count its blades
//! per run of points (its rank table); it is filled again only nearer than
//! its level holds, when its terrain's tiles under it change, or when the
//! field or what it reads changes. Every blade's place follows from the
//! candidates alone, so a chunk holds the same blades on every run.
//!
//! **Each frame** the CPU lists the drawn chunks (in the view or, for a
//! field that casts, throwing their shadow into it) and their levels of
//! detail, and three compute passes (cover_blades_show.wgsl: mark, place,
//! list) walk the prefix of each chunk its nearest point keeps and list
//! the blades there that stand in the view (or throw their shadow into
//! it) and that it keeps, each by its own distance (the
//! survivors widen to keep the ground covered) at its level of detail
//! (a tapered ribbon, a tuft with a shorter side shoot, then from the
//! quality's strip distance quads standing for four blades, dithered over a 4 m band at each
//! boundary): an indexed indirect draw per chunk and level, of the blades
//! it shows and no other. The vertex stage reads a blade through the list
//! and bends it in og.Wind's simulated field (foliage_sway.wgsl
//! `sway_stem`) and the trample map. A fourth pass
//! (cover_blades_light.wgsl) gathers the irradiance field's light over the
//! ground round the camera into the field's light grid, which the blades'
//! fragments read in place of a gather each. Past the blades the terrain takes
//! the cover field's colour (cover/field.rs, terrain_cover.wgsl), so the
//! far field is the same colour as the near one.
//!
//! **Drawn** in the main camera's prepass and lit pass with pipelines and
//! groups of their own (group 1: the field's uniform, the pool, the drawn
//! chunks' records, the list and where each level starts in it, the wind
//! and trample maps; no binding is added to any other pipeline), and into
//! the sun's nearest cascades (as many as the
//! vegetation quality casts blades into), built as the camera sees them.
//!
//! Ported from bevy_grass v0.20.3 (third_party/bevy-grass: src/mirror.rs,
//! src/shader_model.rs, src/settings.rs and the shaders). MIT License,
//! Copyright (c) 2026 Gediminas Mikelenas. Permission is hereby granted,
//! free of charge, to any person obtaining a copy of this software and
//! associated documentation files (the "Software"), to deal in the
//! Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or
//! sell copies of the Software, and to permit persons to whom the Software
//! is furnished to do so, subject to the following conditions: The above
//! copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software. THE SOFTWARE IS
//! PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
//! INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
//! FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
//! FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
//! DEALINGS IN THE SOFTWARE.

use crate::ground::{GroundDraw, GroundGpu, horizontal_scale};
use crate::wind::WindFieldGpu;
use glam::{Mat4, Vec2, Vec3};
use std::sync::OnceLock;

mod cache;
mod draw;
mod plan;
mod prepare;
mod renderer;
mod uniforms;

pub use plan::*;
pub(crate) use renderer::*;
pub(crate) use uniforms::canopy;
use uniforms::*;

/// The share of its height a blade keeps at the very edge of its field's
/// layers: the fringe is short grass.
const EDGE_SCALE: f32 = 0.55;

/// A field of grass: the zero value is not usable; use `default()`, a
/// meadow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grass {
    /// The terrain layers whose weight places the blades, a bit each (0:
    /// every layer): where they lead the others.
    pub layers: u32,
    /// How wide the layers' edge is, in clump spacings: the field
    /// frays into tufts and its blades shorten across it.
    pub edge: f32,
    /// Patches, as a scatter's ([`crate::TerrainScatter::noise_scale`]):
    /// blades grow only where a smooth noise of patches `noise_scale`
    /// metres across rises past `noise_threshold` (0..1; 0 everywhere),
    /// fraying into tufts over 0.1 either side of it.
    pub noise_scale: f32,
    pub noise_threshold: f32,
    /// Blades per square metre where the layers' weight is 1, near the
    /// camera, at full vegetation quality. How far they reach is the
    /// quality's ([`crate::VegetationBudget::blade_reach`]).
    pub density: f32,
    /// The tallest blade (m) and how much shorter blades are, 0..1.
    pub height: f32,
    pub height_variation: f32,
    /// A blade's width at its root (m).
    pub width: f32,
    /// How far blades droop along their length, 0..1.
    pub curve: f32,
    /// How far blades lean at rest along their face, as a share of height;
    /// far past 1 they lie on the ground along its slope, as fallen leaves do.
    pub lean: f32,
    /// The clumps' size (m), how far blades lean out from their clump's
    /// centre, and how far they are pulled in towards it (tufts), 0..1.
    pub clump_size: f32,
    pub clump_lean: f32,
    pub tufts: f32,
    /// Linear colours: roots, tips and dry grass.
    pub base_color: Vec3,
    pub tip_color: Vec3,
    pub dry_color: Vec3,
    /// How much blades vary in colour by clump, blade and patch, 0..1.
    pub color_variation: f32,
    /// The share of clumps that are dry, and how dry tips get, 0..1.
    pub dryness: f32,
    /// How much light passes through a blade lit from behind, 0..1.
    pub translucency: f32,
    /// The blade's roughness.
    pub roughness: f32,
    /// How much og.Wind bends the blades (0: still), how stiff they are
    /// (0..1), and how much full-detail tips flutter.
    pub sway: f32,
    pub stiffness: f32,
    pub flutter: f32,
    /// Blades cure and lie dormant with og.Season's year (0: evergreen).
    pub seasonal: bool,
    pub seed: u32,
    /// Seconds trampled blades take to stand again (`trample.rs`).
    pub recovery: f32,
    /// Share of root width kept at the tip, 0..1 (0: pointed). A textured
    /// blade is its whole card whatever this says.
    pub tip_width: f32,
    /// Each blade is two, crossed at a right angle.
    pub crossed: bool,
    /// How many leaves a root grows, 1 to [`MAX_LEAVES`]: they share its
    /// width, and near the eye each bends, tapers and yellows its own way,
    /// some lying dead beside it. One in a stylised look, and of a crossed or
    /// textured blade.
    pub leaves: u32,
    /// Low growth among taller fields: it casts no shadow of its own, bends
    /// in fewer steps, and ends where it is too small to see, not with the
    /// meadow.
    pub undergrowth: bool,
    /// The card each blade is cut from: its colour over the blade's own,
    /// its alpha the blade's outline, `variants` tiles of equal width side
    /// by side (`None`: a plain blade).
    pub texture: Option<crate::TextureHandle>,
    /// Tiles in `texture`, 1..16.
    pub variants: u32,
    /// A clump's blades share one tile; else each blade has its own.
    pub variant_by_clump: bool,
    /// Multiply the density and the height (their red channels), laid out
    /// over the terrain's extent as its control map.
    pub density_map: Option<crate::TextureHandle>,
    pub height_map: Option<crate::TextureHandle>,
    /// The depths of the scene's water (`RenderScene::water`) a blade grows
    /// in, least and most (m), as [`crate::TerrainScatter::water_depth`].
    pub water_depth: [f32; 2],
    /// How far past either depth the blades thin out (m).
    pub water_depth_fade: f32,
    /// The canopy a blade grows under and the moisture it grows on, least
    /// and most, and how far past them each fades out, as
    /// [`crate::TerrainScatter::shade`] and `moisture`: every cover of the
    /// terrain that holds a canopy is placed before the blades.
    pub shade: [f32; 2],
    pub shade_fade: f32,
    pub moisture: [f32; 2],
    pub moisture_fade: f32,
    /// How far past a road's edge a blade grows and on which slopes, as
    /// [`crate::TerrainScatter::road`] and `slope`.
    pub road: [f32; 2],
    pub road_fade: f32,
    pub slope: [f32; 2],
    pub slope_fade: f32,
    /// It is what a species of tree shed, that one's place in the world's
    /// `sheds`: it lies under those that stand and downwind of them, in
    /// place of `shade`.
    pub fallen: Option<u32>,
}

impl Default for Grass {
    fn default() -> Self {
        Grass {
            layers: 1,
            noise_scale: 8.0,
            noise_threshold: 0.0,
            edge: 3.0,
            density: 400.0,
            height: 0.45,
            height_variation: 0.6,
            width: 0.016,
            curve: 0.5,
            lean: 0.3,
            clump_size: 1.1,
            clump_lean: 0.45,
            tufts: 0.08,
            base_color: Vec3::new(0.04, 0.085, 0.024),
            tip_color: Vec3::new(0.235, 0.39, 0.11),
            dry_color: Vec3::new(0.45, 0.38, 0.17),
            color_variation: 0.35,
            dryness: 0.15,
            translucency: 0.6,
            roughness: 0.6,
            sway: 1.0,
            stiffness: 0.5,
            flutter: 0.3,
            seasonal: true,
            seed: 1,
            recovery: 4.0,
            tip_width: 0.0,
            crossed: false,
            leaves: 1,
            undergrowth: false,
            texture: None,
            variants: 1,
            variant_by_clump: false,
            density_map: None,
            height_map: None,
            water_depth: [-og_cover::rules::OPEN_DEPTH, og_cover::rules::OPEN_DEPTH],
            water_depth_fade: 0.0,
            shade: [0.0, 1.0],
            shade_fade: 0.0,
            moisture: [0.0, 1.0],
            moisture_fade: 0.0,
            road: og_cover::rules::ROAD_REACH,
            road_fade: 0.0,
            slope: [0.0, 90.0],
            slope_fade: 0.0,
            fallen: None,
        }
    }
}

/// A field of grass drawn this frame over terrain `terrain` (an index into
/// [`crate::RenderScene::terrains`], a drawn one: its data, placement and
/// layers place the blades).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrassDraw {
    pub terrain: usize,
    pub grass: Grass,
}

impl Grass {
    /// The tallest blade (m).
    pub fn tallest(&self) -> f32 {
        self.height.max(0.0)
    }

    /// The widest root (m).
    pub fn widest(&self) -> f32 {
        self.width.max(0.0)
    }

    /// A blade's area over a pointed blade's as wide at its root: its
    /// taper (cover_blades_vertex.wgsl `grass_vertex`: its width falls to
    /// `tip_width` by t^1.4 up it) or, textured, the share of its card its
    /// picture keeps (a pointed blade's where the scene does not know it),
    /// and a crossed pair shows about 1.4 of one blade from any side. What
    /// the field's canopy and its cover of the ground scale by.
    pub(crate) fn area(&self, scene: &crate::RenderScene) -> f32 {
        let taper = |tip: f32| 1.0 - (1.0 - tip) / 2.4;
        let own = match self.texture {
            Some(t) => scene.texture_kept(t).unwrap_or(taper(0.0)),
            None => taper(self.tip_width.clamp(0.0, 1.0)),
        };
        own / taper(0.0) * if self.crossed { 1.4 } else { 1.0 }
    }

    /// Whether its blades keep the slope of the ground they grow from
    /// (cover_blades_fill.wgsl): those that lie on it, and under a
    /// `stylised` look an even sward, which no clump leans or tints.
    pub(crate) fn slopes(&self, stylised: bool) -> bool {
        self.lean >= 3.0 || (stylised && self.texture.is_none() && self.clump_lean <= 0.0)
    }

    /// The size (m) of the patches its tone varies in: six clumps, as the
    /// swales its blades' heights lie in (cover_blades_fill.wgsl).
    pub(crate) fn patch(&self) -> f32 {
        self.clump_size.max(0.05) * 6.0
    }

    pub(crate) fn usable(&self) -> bool {
        self.density > 0.0 && self.height > 0.0 && self.width > 0.0 && self.density.is_finite()
    }

    /// Where its blades grow, as the placement kernel's rule (og-cover):
    /// the one the fill keeps blades by and the cover field weighs.
    pub(crate) fn rule(&self) -> og_cover::rules::Rule {
        let mut rule = crate::systems::cover::field_inputs::rule_of(
            self.layers,
            self.edge,
            self.clump_size.max(self.density.max(1e-3).sqrt().recip()),
            (self.noise_scale, self.noise_threshold),
            self.seed,
        );
        rule.depth = og_cover::rules::depths(self.water_depth, self.water_depth_fade);
        rule.fallen = self.fallen;
        if self.fallen.is_none() {
            rule.shade = og_cover::rules::shares(self.shade, self.shade_fade);
        }
        rule.moisture = og_cover::rules::shares(self.moisture, self.moisture_fade);
        rule.road = og_cover::rules::beside_road(self.road, self.road_fade);
        rule.slope = og_cover::rules::slopes(self.slope, self.slope_fade);
        rule.shape.edge_scale = EDGE_SCALE;
        rule
    }
}

// ── the CPU model (twins of cover_blades_fill.wgsl and cover_blades_vertex.wgsl) ────────

/// A chunk's side (m in the world, divided by the terrain's horizontal scale).
pub const CHUNK: f32 = 16.0;
/// Points in the blue-noise tile.
pub const TILE_POINTS: u32 = 1024;
/// One candidate per lane so even a single chunk upgrade runs in parallel.
pub const SLICE: u32 = 64;
/// Points of the tile a rank table's bucket counts (cover_blades_fill.wgsl GRASS_BUCKET).
pub const BUCKET: u32 = 16;
/// A chunk's rank table: buckets of [`BUCKET`] points.
pub const BUCKETS: u32 = TILE_POINTS / BUCKET;
/// The coarsest levels a chunk is filled at: level k keeps the tile's first
/// 2^-k of its points.
pub const LEVELS: u32 = 7;
/// Blades a page of the pool holds.
pub const PAGE: u32 = 4096;
/// The most blades a field's pool holds (64 MiB): past it, the plan thins
/// the whole field evenly (its survivors widen) rather than dropping the
/// far chunks.
pub const POOL_BLADES: u32 = 1 << 22;
/// The most chunks a field holds, and so draws in a frame
/// (cover_blades_vertex.wgsl `grass_records`).
pub const MAX_CHUNKS: u32 = 2048;
/// Blades of the pool one workgroup lists the shown of, and one of its
/// lanes (cover_blades_show.wgsl).
pub const SHOW_SLICE: u32 = 1024;
pub const SHOW_BLOCK: u32 = 16;
/// The most slices a field fills in a frame; the rest wait for the next.
pub const FILL_SLICES: u32 = POOL_BLADES / 2 / SLICE;
/// Rows of each level of detail's strip (15 and 7 vertices; the farthest
/// level a quad of 4 standing for several blades, cover_blades_vertex.wgsl
/// `grass_strip_cut`).
pub const LOD_ROWS: [u32; 3] = [7, 3, 1];
/// The most leaves a root grows ([`Grass::leaves`]).
pub const MAX_LEAVES: u32 = 3;
/// Blades one strip of the farthest level stands for
/// (cover_blades_view.wgsl `GRASS_STRIP_BLADES`).
const STRIP_BLADES: f32 = 4.0;
/// The step a blade's rank is stored in (cover_blades_common.wgsl
/// `grass_pack`: 12 bits).
const RANK_STEP: f32 = 1.0 / 4095.0;
/// How far past its shadow on level ground a blade outside the view is
/// still listed when its field casts (m): a shadow map's filter reads
/// round a receiver, and ground that falls away from the sun carries a
/// shadow farther.
const CAST_MARGIN: f32 = 2.0;
/// The most cells a side of a field's light grid (cover_blades_light.wgsl; a
/// multiple of its workgroup's 8), and the least a cell's side (m): the
/// irradiance field's finest probes stand about that far apart.
pub const LIGHT_CELLS: u32 = 320;
const LIGHT_CELL: f32 = 1.0;
/// The narrowest a blade draws (px).
const MIN_WIDTH_PX: f32 = 1.0;
/// The upper blade's gloss (cover_blades.wgsl grass_sheen): gusts show as
/// moving sheen.
const SHEEN: f32 = 0.4;
/// How much of a blade's width blocks a ray crossing the field's canopy
/// (the canopy's extinction is blades per square metre times their width
/// times this, per metre of the ray).
const CANOPY_BLOCKING: f32 = 0.5;
/// How far a blade seen edge-on turns towards the eye.
const TURN_TO_EYE: f32 = 0.4;

// ── drawing ────────────────────────────────────────────────────────────────

/// One field's work this frame: its cache's slot, its terrain's draw (the
/// group the fill binds), its fill and draws, and whether it casts.
pub(crate) struct GrassField {
    slot: usize,
    /// Its maps (fill group 2).
    maps: wgpu::BindGroup,
    terrain_draw: usize,
    /// Fill jobs and slices this frame (0: none).
    jobs: u32,
    slices: u32,
    /// Draws this frame: each one's chunk record times 4 plus its level
    /// of detail, its place in the draws' arguments.
    draws: Vec<u32>,
    /// Its light grid's group (cover_blades_light.wgsl).
    light: wgpu::BindGroup,
    /// Fingerprint of inputs to `cover_blades_light.wgsl` and whether it needs dispatch.
    light_key: u64,
    light_dirty: bool,
    /// The chunks it draws, and the slices of the pool their blades reach
    /// (cover_blades_show.wgsl).
    shown_chunks: u32,
    show_slices: u32,
    cast: bool,
    /// The sun's cascades it casts into (the quality's).
    cascades: usize,
    /// How far from the camera the nearest ground a blade of LOD 1 and of
    /// LOD 2 can shade lies (m): a shadow pass whose receivers are all
    /// nearer draws neither.
    shades_from: [f32; 2],
}

/// The fields to fill and draw this frame.
#[derive(Default)]
pub(crate) struct GrassFrame {
    fields: Vec<GrassField>,
}

impl GrassFrame {
    /// Whether a field of the frame casts shadows.
    pub(crate) fn casts(&self) -> bool {
        self.fields.iter().any(|f| f.cast)
    }

    /// The sun's cascades the frame's fields cast into.
    pub(crate) fn cascades(&self) -> usize {
        self.fields
            .iter()
            .filter(|f| f.cast)
            .map(|f| f.cascades)
            .max()
            .unwrap_or(0)
    }
}

/// Which pass grass draws into.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum GrassPass {
    Lit,
    Prepass,
    Shadow,
    /// The lit pass over the depth the prepass laid (`post::shares_prepass_depth`).
    LitOver,
    /// Its depth alone, in a lit pass no prepass laid any for: `LitOver`
    /// follows it there, so a blade behind others is not lit.
    Depth,
}

/// What [`GrassRenderer::new`] builds its pipelines from.
pub(crate) struct GrassPipelines<'a> {
    pub growth: super::growth::Growth,
    pub frame_layout: &'a wgpu::BindGroupLayout,
    pub shadow_layout: &'a wgpu::BindGroupLayout,
    pub fx_layout: &'a wgpu::BindGroupLayout,
    pub samples: u32,
    /// The simulated wind field's lean (`wind_field.rs`), read by the generation.
    pub wind_field: wgpu::TextureView,
    /// The trample map (`trample.rs`), read by the generation.
    pub trample: wgpu::TextureView,
    /// The lit features the renderer is made without (pipeline_features.rs).
    pub off: crate::pipeline_features::Features,
    /// True when the device supports vertex-stage storage buffers and >= 6
    /// storage buffers per compute stage: stores the blades and the list
    /// of the shown ones in linear storage buffers instead of 2D
    /// DataTextures.
    pub vertex_storage: bool,
    /// Enable `Tier::Full` PCSS blocker-search shadows (`ShaderDefines::SHADOW_PCSS`).
    pub pcss: bool,
}

/// What a frame's grass is prepared for: the main camera.
pub(crate) struct GrassView<'a> {
    pub camera: Vec3,
    pub frame: &'a crate::frame::CameraFrame,
    pub prev_view_proj: Mat4,
    pub height: u32,
    /// The same two presented states as the trees.
    pub wind: [WindFieldGpu; 2],
    /// The trample map this frame (`trample.rs` `Trample::grid`).
    pub trample: [f32; 4],
    /// The irradiance field's buffer and moments atlas (`field.rs`), which
    /// the fields' light grids are gathered from.
    pub probes: &'a wgpu::Buffer,
    pub moments: &'a wgpu::TextureView,
    pub field_revision: u64,
    pub has_probes: bool,
}

/// Fills and draws [`GrassDraw`]s.
pub(crate) struct GrassRenderer {
    /// The fields of the last frame with ground in reach whose terrain had
    /// no room for it (`cover/limits.rs`).
    pub(crate) unheld: Vec<crate::CoverLimit>,
    growth: super::growth::Growth,
    fill_layout: wgpu::BindGroupLayout,
    show_layout: wgpu::BindGroupLayout,
    light_layout: wgpu::BindGroupLayout,
    /// The fill's group 2: a field's density and height maps and their
    /// sampler; `white` stands in for a map a field lacks.
    maps_layout: wgpu::BindGroupLayout,
    white: wgpu::TextureView,
    map_sampler: wgpu::Sampler,
    draw_layout: wgpu::BindGroupLayout,
    /// The simulated wind field's lean (`wind_field.rs`) and the trample map.
    wind_field: wgpu::TextureView,
    trample: wgpu::TextureView,
    lit_layout: wgpu::PipelineLayout,
    prepass_layout: wgpu::PipelineLayout,
    shadow_layout: wgpu::PipelineLayout,
    samples: u32,
    filter: crate::pipeline_features::Features,
    /// The lit features its lit module is made without (pipeline_features.rs).
    off: crate::pipeline_features::Features,
    /// The pool and the list of shown blades in linear storage buffers on
    /// `Tier::Full` (`Caps::VERTEX_STORAGE`), `DataTexture`s on
    /// `Tier::Compat`.
    vertex_storage: bool,
    /// Enable `Tier::Full` PCSS blocker-search shadows (`ShaderDefines::SHADOW_PCSS`).
    pcss: bool,
    /// The lit, prepass and shadow pipelines, asked for the first frame a
    /// field is in the scene (gpu/deferred.rs).
    pipelines: Option<[crate::deferred::Deferred<wgpu::RenderPipeline>; 5]>,
    /// The fill pipelines (sites, growth, evaluate, scan, compact) over the terrain
    /// layout, the shown blades' (mark, place, list) and the light
    /// grid's, asked for as the draw pipelines are.
    fill: Option<crate::deferred::Deferred<[wgpu::ComputePipeline; 8]>>,
    tile: wgpu::Buffer,
    indices: wgpu::Buffer,
    fields: Vec<cache::FieldCache>,
    /// The fills [`GrassRenderer::prepare`] last planned are not encoded
    /// yet: the caches hold chunks without blades.
    unfilled: bool,
}
