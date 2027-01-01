//! Scatter: the copies of a mesh or a model an og.GroundCover grows over a
//! terrain ([`ScatterDraw`] in [`crate::RenderScene::scatters`]), and an
//! instance set's copies.
//!
//! **Placed in chunks.** The placement kernel (og-cover, `cover/place.rs`)
//! places a chunk's copies on the GPU the first time it comes within reach
//! ([`crate::VegetationBudget::reach`]), into a page of the cull's pool
//! (`scatter_cull.rs`), and again only when what it read changed: its
//! scatter's rules, its terrain's layers, turn, scale or height range, the
//! level-0 tiles under it, or an edit of the terrain that reaches its
//! ground (`edits.rs`). A streamed terrain's chunks are placed once the
//! level-0 tiles under them have arrived. An instance set's copies are
//! bucketed into chunks on the CPU (`instanced.rs`). Without compute
//! nothing is placed.
//!
//! **Drawn.** The GPU cull (`scatter_cull.rs`) lists each chunk's copies
//! by what they draw: a level of the mesh, or a model's impostor card.
//! The crossfade from a copy's mesh to its card thresholds pixels by the
//! one dithered transition every tier fades by (common.wgsl
//! `dither_cut`), the same in the lit, prepass and shadow passes.
//!
//! **Wind.** og.Wind sways the copies in the vertex stage of every pass: a
//! mesh with foliage as the meshlet path bends a model's tree
//! (foliage_sway.wgsl), any other by the stem level of the one wind
//! response (`sway_stem`). Its phases are reduced on the CPU in f64 from
//! the tick, so a long session sways as smoothly as its first minute, and
//! the previous frame's are kept for the motion vectors. A chunk's bounds
//! grow by the furthest a copy moves.

use crate::deferred::Deferred;
use crate::ground::{GroundDraw, GroundGpu, TerrainSource, horizontal_scale};
use crate::material::Side;
use crate::pipeline_features::{Features, Variants};
use crate::scene::{MaterialHandle, MeshHandle};
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::collections::HashMap;
use std::sync::Arc;

#[cfg(test)]
mod arrivals;
mod draw;
mod instanced;
mod pipelines;
mod prepare;
mod renderer;
mod source;
#[cfg(test)]
mod tiles;
use crate::crowd_card::{CARD_LAYOUT, CardBatch, CardInput, CardSource};
use pipelines::{CARD_BUFFERS, LitDesc};
pub(crate) use source::{scatter_lit_source, scatter_shadow_source};

/// Frames a chunk out of use is kept.
const KEEP_FRAMES: u64 = 240;
/// The share of its scale a copy keeps at the very edge of its layers or
/// its patches: a wood's margin of young trees.
const EDGE_SCALE: f32 = 0.5;

/// How copies are scattered (an og.GroundCover's rules): the zero value is
/// not usable; use `default()`. The placement kernel (og-cover) places
/// them from [`TerrainScatter::rule`]; how far they are drawn follows
/// from their size on screen and `RenderQuality::vegetation`
/// ([`crate::VegetationBudget`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainScatter {
    /// The terrain layers it grows on, a bit each (0: any): their summed
    /// weight's lead over the strongest other layer's (og-cover
    /// `presence`), read about where a slow noise moves the edge.
    pub layers: u32,
    /// How wide a layer's edge is, in its spacing: copies thin out and
    /// shrink towards `scale[0]` across it.
    pub edge: f32,
    /// Instances per square metre where its layers' presence is 1.
    pub density: f32,
    /// The range of their uniform scale.
    pub scale: [f32; 2],
    /// How their scales lean in it: 0 evenly, else `t^(2^skew)` of it for
    /// a uniform `t` (og-cover's `fixed::skewed`).
    pub scale_skew: f32,
    /// How far each axis's scale strays from the uniform one, as a share
    /// either way; the most each leans from its up (radians); how deep
    /// each is set in (m at scale 1, times one plus the ground's gradient);
    /// how far out its foot reaches (m at scale 1: og-cover's `girth`).
    pub jitter: f32,
    pub tilt: f32,
    pub sink: f32,
    pub girth: f32,
    /// How far they lean with the ground: 0 upright, 1 along its normal.
    pub align: f32,
    pub seed: u32,
    /// How much the [`crate::RenderScene::wind`] sways them: 1 as it
    /// blows, 0 still (stones). Not part of the placement.
    pub sway: f32,
    /// Each copy's own tone, its mesh's and card's alike: lighter or
    /// darker by up to `tint[0]` (a share), warmer or cooler by up to
    /// `tint[1]` (scatter_common.wgsl scatter_copy_tint). Not part of the
    /// placement.
    pub tint: [f32; 2],
    /// Whether the copies' feet blend into the ground, by their material's
    /// `seamWidth` ([`crate::InstanceFx::seam`]). Not part of the placement.
    pub seam: bool,
    /// Whether the light probes trace the copies of an instance set. Not part
    /// of the placement.
    pub traced: bool,
    /// Patches: copies grow only where a smooth noise of patches
    /// `noise_scale` metres across rises past `noise_threshold` (0..1; 0
    /// everywhere), their edges thinning out and their copies shrinking
    /// over 0.1 either side of it.
    pub noise_scale: f32,
    pub noise_threshold: f32,
    /// How far (m, along x and z) its copies and those of the covers
    /// placed before it on the same terrain keep apart: the larger of the
    /// two footprints. 0: none.
    pub footprint: f32,
    /// Placed before every cover of lower priority on the same terrain
    /// (equal: the scene's order), whose copies keep clear of its footprints.
    pub priority: u32,
    /// The depths of the scene's water ([`crate::RenderScene::water`]) a
    /// copy grows in, least and most (m): the water's resting level over
    /// its ground less the ground's height, negative where the ground
    /// stands above it (og-cover's `depths`: open from a million either
    /// way, the least then taking ground no water lies over).
    pub water_depth: [f32; 2],
    /// How far past either depth it fades out (m).
    pub water_depth_fade: f32,
    /// The canopy it grows under, least and most (shares, 0 to 1), and
    /// how far past them it fades out: the share of the sky the crowns of
    /// the covers placed before it shut over a place (og-cover's
    /// `canopy`). 0 to 1: any.
    pub shade: [f32; 2],
    pub shade_fade: f32,
    /// The ground's moisture it grows on, likewise (og-cover's
    /// `moisture`).
    pub moisture: [f32; 2],
    pub moisture_fade: f32,
    /// How far past the edge of the nearest of [`crate::Terrain::roads`] it
    /// grows, least and most (m, og-cover's `beside_road`), and how far past
    /// them it fades out.
    pub road: [f32; 2],
    pub road_fade: f32,
    /// The slopes it grows on, likewise (degrees).
    pub slope: [f32; 2],
    pub slope_fade: f32,
    /// Thins the copies where its red channel is below 1, over the
    /// terrain's extent as its control map, by each copy's own hash (the
    /// GPU cull, `scatter_cull.rs`).
    pub density_map: Option<crate::TextureHandle>,
    /// Which of how many unlike plants it draws, the copies dealt between
    /// them evenly by each copy's own hash. The first (0) places them all;
    /// the others follow it in the scene's list with its rules.
    pub individual: [u32; 2],
}

/// Rounds of the kernel's thinning a cover's placement runs: each fills
/// the gaps the last left, and widens the reach a chunk reads.
const ROUNDS: u32 = 2;
/// Copies per square metre two rounds of thinning keep at a spacing of
/// 1 m, the radius' scale for a density.
const PACKING: f32 = 0.7;

/// What places a scatter's copies besides its own rules and its terrain's
/// water and clearings (`cover/clear.rs`): the covers placed before it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScatterContext {
    /// The scatters over the same terrain placed before it (a higher
    /// priority, or the same and earlier in the scene), first placed
    /// first: its copies keep clear of their footprints and grow by the
    /// canopy they hold.
    pub before: Vec<TerrainScatter>,
    /// The share of the sky each of `before` shuts where its copies all
    /// grow, then its own (Q16; `cover/canopy.rs`).
    pub canopies: Vec<u32>,
}

/// A box nothing is scattered or grown in (og.CoverClearing): a floor, a
/// yard or a slab laid over a terrain. No [`TerrainScatter`] copy whose
/// root stands in it grows, nor any [`crate::GrassDraw`] blade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScatterClearing {
    /// The box's frame in the scene's space (as [`crate::WaterBody::transform`]):
    /// its centre, turn and scale.
    pub transform: Mat4,
    /// Its full extents along its own axes, before `transform`'s scale; 0
    /// on any axis clears nothing.
    pub size: Vec3,
}

impl ScatterClearing {
    /// The box from the scene's space to its own and its half extent, or
    /// `None` where it clears nothing (no size, or a transform that
    /// collapses it).
    pub(crate) fn local(&self) -> Option<(Mat4, Vec3)> {
        let ok = self.size.cmpgt(Vec3::ZERO).all()
            && self.size.is_finite()
            && self.transform.determinant().abs() > 1e-12;
        ok.then(|| (self.transform.inverse(), self.size * 0.5))
    }
}

impl ScatterContext {
    /// The context of scatter `index` of `all` (each with its terrain's
    /// data index, `canopies` the canopy of each): the usable scatters
    /// over the same data placed before it.
    pub fn of(
        all: &[(usize, TerrainScatter)],
        canopies: &[u32],
        index: usize,
        layers: usize,
    ) -> ScatterContext {
        let (data, me) = all[index];
        let canopy = |i: usize| canopies.get(i).copied().unwrap_or(0);
        let mut before: Vec<(u32, usize, TerrainScatter)> = all
            .iter()
            .enumerate()
            .filter(|&(i, &(d, o))| {
                d == data
                    && i != index
                    && o.usable(layers)
                    && (o.priority > me.priority || (o.priority == me.priority && i < index))
            })
            .map(|(i, &(_, o))| (o.priority, i, o))
            .collect();
        og_core::sort::sort_by(&mut before, |a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        ScatterContext {
            canopies: before
                .iter()
                .map(|b| canopy(b.1))
                .chain([canopy(index)])
                .collect(),
            before: before.into_iter().map(|b| b.2).collect(),
        }
    }

    /// The kernel's rules that place `s`, whose context this is: those
    /// placed before it, then its own, each with its canopy.
    pub fn rules(&self, s: &TerrainScatter) -> Vec<og_cover::rules::Rule> {
        self.before
            .iter()
            .chain([s])
            .zip(&self.canopies)
            .map(|(o, &canopy)| og_cover::rules::Rule { canopy, ..o.rule() })
            .collect()
    }
}

impl Default for TerrainScatter {
    fn default() -> Self {
        TerrainScatter {
            layers: 1,
            edge: 3.0,
            density: 2.0,
            scale: [0.8, 1.2],
            scale_skew: 0.0,
            jitter: 0.0,
            tilt: 0.0,
            sink: 0.0,
            girth: 0.0,
            align: 0.0,
            seed: 1,
            sway: 0.0,
            tint: [0.0; 2],
            seam: false,
            traced: true,
            noise_scale: 8.0,
            noise_threshold: 0.0,
            footprint: 0.0,
            priority: 0,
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
            density_map: None,
            individual: [0, 1],
        }
    }
}

impl TerrainScatter {
    /// What places its copies, as bits (a chunk's key).
    fn placement_bits(&self) -> Vec<u32> {
        let mut bits: Vec<u32> = [
            self.density,
            self.scale[0],
            self.scale[1],
            self.scale_skew,
            self.jitter,
            self.tilt,
            self.sink,
            self.girth,
            self.align,
            self.edge,
            self.noise_scale,
            self.noise_threshold,
            self.footprint,
            self.water_depth[0],
            self.water_depth[1],
            self.water_depth_fade,
            self.shade[0],
            self.shade[1],
            self.shade_fade,
            self.moisture[0],
            self.moisture[1],
            self.moisture_fade,
            self.road[0],
            self.road[1],
            self.road_fade,
            self.slope[0],
            self.slope[1],
            self.slope_fade,
        ]
        .map(f32::to_bits)
        .to_vec();
        bits.extend([self.layers, self.seed, self.priority]);
        bits
    }

    fn usable(&self, layers: usize) -> bool {
        let known = if layers >= 32 {
            u32::MAX
        } else {
            (1u32 << layers) - 1
        };
        (self.layers == 0 || self.layers & known != 0)
            && self.density > 0.0
            && self.density.is_finite()
    }

    /// The least distance between two of its copies (m): two rounds of
    /// the kernel's thinning at it keep about `density` copies a square
    /// metre where they may all grow.
    pub(crate) fn spacing(&self) -> f32 {
        (PACKING / self.density.clamp(1e-4, 400.0)).sqrt()
    }

    /// Its grid's cell (m): one copy at most a cell (og-cover's
    /// `Grid::of`).
    pub(crate) fn cell(&self) -> f32 {
        self.spacing() * 46_340.0 / 65_536.0
    }

    /// Its placement as the kernel's rule, less its canopy
    /// ([`ScatterContext::rules`] gives it).
    pub fn rule(&self) -> og_cover::rules::Rule {
        use og_cover::fixed::{NONE, ONE};
        use og_cover::rules::{Cluster, MAX_DISTANCE, Presence, Rule, Shape};
        let units = crate::cover_place::units;
        let radius = units(self.spacing()).clamp(1, MAX_DISTANCE);
        let q16 = |v: f32| (v.clamp(0.0, 1.0) * ONE as f32) as u32;
        Rule {
            seed: self.seed,
            radius: [radius, radius],
            rounds: ROUNDS,
            priority: self.priority,
            footprint: units(self.footprint).min(MAX_DISTANCE),
            density: NONE,
            presence: (self.layers != 0).then(|| Presence {
                layers: self.layers,
                edge: (self.edge.clamp(0.0, 16.0) * 256.0) as u32,
            }),
            cluster: (self.noise_threshold > 0.0).then(|| Cluster {
                scale: units(self.noise_scale.max(0.1)),
                threshold: q16(self.noise_threshold),
                band: ONE / 10,
            }),
            depth: og_cover::rules::depths(self.water_depth, self.water_depth_fade),
            shade: og_cover::rules::shares(self.shade, self.shade_fade),
            moisture: og_cover::rules::shares(self.moisture, self.moisture_fade),
            road: og_cover::rules::beside_road(self.road, self.road_fade),
            slope: og_cover::rules::slopes(self.slope, self.slope_fade),
            shape: Shape {
                scale: self.scale,
                skew: (self.scale_skew.clamp(-4.0, 4.0) * 256.0) as i32,
                grade: NONE,
                jitter: q16(self.jitter),
                align: self.align.clamp(0.0, 1.0),
                tilt: self.tilt.clamp(0.0, 1.6),
                edge_scale: EDGE_SCALE,
                sink: self.sink.clamp(0.0, 64.0),
                girth: self.girth.clamp(0.0, 64.0),
            },
            ..Rule::default()
        }
    }
}

/// Copies of a mesh scattered over a terrain drawn this frame, placed and
/// drawn by the renderer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScatterDraw {
    /// The game's name for it (og.GroundCover's entity): the main
    /// camera's counts of its copies carry it ([`crate::ScatterCounts`]);
    /// the parts of one copy share it.
    pub id: u64,
    /// The terrain: an index into [`crate::RenderScene::terrains`] (its
    /// data, transform and layers place the copies).
    pub terrain: usize,
    pub mesh: MeshHandle,
    /// Its StandardMaterial (opaque or cut out).
    pub material: MaterialHandle,
    pub scatter: TerrainScatter,
    /// The mesh's impostor (`impostor.rs`): copies past where a texel of
    /// its card spans the budget's error on screen draw as it instead of
    /// the mesh, dithered across the last tenth before it. A receding
    /// mesh holds its share up to 15% farther (`scatter_cull.rs`).
    pub impostor: Option<crate::Impostor>,
    /// The scatter of the scene's list whose copies this one draws a
    /// further part of (a tree's leaves, its wood the first part): placed
    /// by that one's rules and where its copies are, swaying with them as
    /// one plant, and leaving the impostor's card to it. `None`: copies of
    /// its own.
    pub with: Option<usize>,
    /// The mesh's coarser levels of detail, finest first: each one's mesh
    /// and its error in the mesh's units (`og-cook`'s `Lod::error`). Where
    /// the copies are culled on the GPU, a copy draws the coarsest level
    /// whose error is under the vegetation budget's `lod_pixels` on screen;
    /// elsewhere the mesh. A level after a `None` is not drawn.
    pub lods: crate::ScatterLevels,
    /// Reparameterised levels' materials, otherwise `material`.
    pub lod_materials: [Option<MaterialHandle>; crate::scatter_cull::SCATTER_LEVELS - 1],
    /// Copies from a cooked instance set in place of a placement over
    /// `terrain` (which is then not read): each where the set put it.
    pub instances: Option<ScatterInstances>,
}

impl ScatterDraw {
    /// Every mesh its copies may draw: the finest and its coarser levels.
    pub(crate) fn meshes(&self) -> impl Iterator<Item = MeshHandle> {
        std::iter::once(self.mesh).chain(self.lods.into_iter().flatten().map(|(mesh, _)| mesh))
    }
}

/// A [`ScatterDraw`]'s copies from an instance set: its instances of
/// `kind`, each its transform in the set (`og_render_data::instances`)
/// from the set's origin, placed by `transform` in the scene's space. The
/// scatter's reach, sway, impostor and levels draw them; its placement
/// rules do nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScatterInstances {
    /// Its key in [`crate::RenderScene`]'s `world.instance_sets`.
    pub set: usize,
    pub kind: u16,
    pub transform: Mat4,
}

impl ScatterDraw {
    /// The scatter of `all` that places the copies scatter `index` draws:
    /// itself, or the one it is a part of (which must be no part itself).
    pub(crate) fn placed_by(all: &[ScatterDraw], index: usize) -> usize {
        all[index]
            .with
            .filter(|&h| all.get(h).is_some_and(|d| d.with.is_none()))
            .unwrap_or(index)
    }

    /// The scatters of `all` that place copies, each with its terrain's
    /// index (what [`ScatterContext::of`] orders), and for every scatter
    /// of `all` its place in that list: a part's is its first part's and an
    /// individual's its set's first's, so it is placed as one with it and
    /// clears no footprint of its own.
    pub(crate) fn placing(all: &[ScatterDraw]) -> (Vec<(usize, TerrainScatter)>, Vec<usize>) {
        let mut placing = Vec::new();
        let mut slot = vec![usize::MAX; all.len()];
        for (i, d) in all.iter().enumerate() {
            if Self::placed_by(all, i) == i {
                if d.scatter.individual[0] > 0 && !placing.is_empty() {
                    slot[i] = placing.len() - 1;
                    continue;
                }
                slot[i] = placing.len();
                // A set's copies keep no footprint with a terrain's.
                let terrain = if d.instances.is_some() {
                    usize::MAX
                } else {
                    d.terrain
                };
                placing.push((terrain, d.scatter));
            }
        }
        for i in 0..all.len() {
            slot[i] = slot[Self::placed_by(all, i)];
        }
        (placing, slot)
    }

    /// The parts of one plant placed at `slot` of [`Self::placing`]: its
    /// set's first.
    pub(crate) fn plant<'a>(
        all: &'a [ScatterDraw],
        slots: &[usize],
        slot: usize,
    ) -> Vec<&'a ScatterDraw> {
        all.iter()
            .zip(slots)
            .filter(|&(d, &s)| s == slot && d.scatter.individual[0] == 0)
            .map(|(d, _)| d)
            .collect()
    }

    /// The rules of the scatters of `all` that hold a canopy over terrain
    /// `terrain` (`canopies`: each placing scatter's, `cover/canopy.rs`),
    /// in placement order: what the terrain's blades grow under.
    pub(crate) fn canopy_rules(
        all: &[ScatterDraw],
        canopies: &[u32],
        terrain: usize,
        layers: usize,
    ) -> Vec<og_cover::rules::Rule> {
        let (placing, _) = Self::placing(all);
        let mut held: Vec<(u32, usize)> = placing
            .iter()
            .enumerate()
            .filter(|&(i, (t, s))| {
                *t == terrain && s.usable(layers) && canopies.get(i).is_some_and(|&c| c > 0)
            })
            .map(|(i, (_, s))| (s.priority, i))
            .collect();
        og_core::sort::sort_by(&mut held, |a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        held.into_iter()
            .map(|(_, i)| og_cover::rules::Rule {
                canopy: canopies[i],
                ..placing[i].1.rule()
            })
            .collect()
    }
}

// ── drawing ─────────────────────────────────────────────────────────────────

/// `ScatterUniform` in scatter_common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ScatterGpu {
    camera: [f32; 4],
    fade: [f32; 4],
    view_proj: [[f32; 4]; 4],
    prev_view_proj: [[f32; 4]; 4],
    /// xy: og.Wind's horizontal direction (x, z), z: the scatter's sway
    /// (0: still); the lean is the wind field's (`wind_field.rs`).
    wind: [f32; 4],
    /// y: the mesh's top above its origin (m), zw: the scene's origin's x
    /// and z (`origin.rs`).
    wind_shape: [f32; 4],
    /// The impostor's sphere in the model's space (xyz centre, w radius),
    /// its grid and distance (x frames per side, y the distance past which
    /// copies draw as it: 0 never, z 1 when the lit pass has MSAA and so
    /// alpha to coverage, else its edge is the cut), and the direction to
    /// the sun (xyz).
    impostor: [f32; 4],
    impostor_grid: [f32; 4],
    impostor_light: [f32; 4],
    /// The impostor's card outline ([`crate::CardTrim`]): its strips'
    /// boundary half-widths (x..w, then the next row's x), its bottom
    /// and top (y, z).
    impostor_trim: [[f32; 4]; 2],
    /// The trample map (`trample.rs` `Trample::grid`).
    trample: [f32; 4],
    /// The mesh's foliage header ([`crate::meshlet::MeshFoliage::pool_rows`]'s
    /// first five rows: canopy centre and top, flags, season, shift and
    /// the crown's reach, the two autumn colours, the crown and its
    /// extinction); zero without.
    foliage: [[f32; 4]; 5],
    /// The year the seasonal leaves are drawn in (foliage_season.wgsl `LeafYear`).
    leaf_year: [[f32; 4]; 2],
    /// The year the impostor card's leaf texels follow ([`card_leaves_gpu`]):
    /// rows 1 to 3 of the header of the plant's part with seasonal leaves,
    /// which is rarely the part that draws the card (a tree's wood), then
    /// that part's own colour before its texture and, in w, the translucency
    /// its leaves are baked with; zero for a card as baked.
    card_leaves: [[f32; 4]; 4],
    /// Of a plant that flowers before its leaves, the flowers' header's row 1
    /// and their own colour and translucency: its card is baked in flower, and
    /// takes the leaves' colour once they hang; zero without.
    card_flowers: [[f32; 4]; 2],
    /// The crown the impostor card's leaf texels stand in
    /// ([`card_crown_gpu`]): of the header of the plant's first part with
    /// a crown, its centre with its reach (the header's row 1's w) and its
    /// half-extents with its extinction (row 4), so a card hides the sky
    /// and the sun from its leaves as
    /// its mesh's crown does (impostor.wgsl imp_crown); zero without.
    card_crown: [[f32; 4]; 2],
    /// xyz: where the terrain's copies stand in the frame: its place, which
    /// a copy (placed about it, `prepare.rs`) is drawn moved by; zero for a
    /// model impostor's, whose instances are in the frame.
    terrain: [f32; 4],
    /// xyz: how far the terrain moved since the last frame (the frame's
    /// metres), which a copy's previous position is moved back by; w: how
    /// far (m) it runs into what it touches ([`crate::InstanceFx::join`]).
    moved: [f32; 4],
    /// xy: [`TerrainScatter::tint`]; zw: how far up a copy the ground climbs
    /// (m) and how much of it shows ([`TerrainScatter::seam`]); zero for a
    /// model impostor's.
    tint: [f32; 4],
}

/// [`ScatterGpu::card_leaves`] and [`ScatterGpu::card_flowers`] of a plant of
/// `parts` (mesh, material): of the first part whose leaves follow the year,
/// its foliage header's rows
/// 1 to 3 and the colour its leaves are before their texture, its
/// material's colour times its mesh's mean vertex colour, which the card
/// divides out of its baked albedo to put the autumn colour in at the
/// point the mesh does (impostor.wgsl imp_leaf_surface); and of its flowers.
fn card_leaves_gpu<'a>(
    scene: &crate::RenderScene,
    gpu_mesh: &impl Fn(usize) -> Option<&'a crate::GpuMesh>,
    parts: impl IntoIterator<Item = (crate::MeshHandle, crate::MaterialHandle)>,
) -> ([[f32; 4]; 4], [[f32; 4]; 2]) {
    let (mut leaves, mut flowers) = (None, None);
    for (mesh, material) in parts {
        let Some(f) = scene.mesh_foliage(mesh).filter(|f| f.season.season > 0.0) else {
            continue;
        };
        let flower = f.season.bloom > 0.0;
        if (flower && flowers.is_some()) || (!flower && leaves.is_some()) {
            continue;
        }
        let rows = f.crown_rows();
        let mean = || {
            let vertices = scene.mesh(mesh).map_or(&[][..], |m| &m.vertices[..]);
            if vertices.is_empty() {
                return Vec3::ONE;
            }
            vertices
                .iter()
                .fold(Vec3::ZERO, |a, v| a + Vec3::from_slice(&v.color[..3]))
                / vertices.len() as f32
        };
        let mean = gpu_mesh(mesh.index())
            .and_then(|m| m.foliage.as_ref())
            .map_or_else(mean, |g| *g.card_mean.get_or_init(mean));
        let (color, through) = scene
            .standard_material(material)
            .map_or((Vec3::ONE, 0.0), |m| (m.color, m.foliage));
        let own = (color * mean).extend(through).to_array();
        match flower {
            true => flowers = Some([rows[1], own]),
            false => leaves = Some([rows[1], rows[2], rows[3], own]),
        }
    }
    (leaves.unwrap_or_default(), flowers.unwrap_or_default())
}

/// [`ScatterGpu::card_crown`] of a plant of `parts` (mesh, material): the
/// crown of its first part that has one (foliage_canopy.wgsl `meshlet_crown`'s
/// `h0`, its w the crown's `outline`, and `h4`).
fn card_crown_gpu(
    scene: &crate::RenderScene,
    parts: impl IntoIterator<Item = (crate::MeshHandle, crate::MaterialHandle)>,
) -> [[f32; 4]; 2] {
    parts
        .into_iter()
        .filter_map(|(mesh, _)| scene.mesh_foliage(mesh))
        .map(|f| f.crown_rows())
        .find(|rows| rows[4][3] > 0.0)
        .map_or([[0.0; 4]; 2], |rows| {
            let [x, y, z, _] = rows[0];
            [[x, y, z, rows[1][3]], rows[4]]
        })
}

/// [`ScatterGpu::foliage`] of a mesh's foliage.
fn foliage_gpu(f: Option<&crate::meshlet::MeshFoliage>) -> [[f32; 4]; 5] {
    f.map_or([[0.0; 4]; 5], |f| f.crown_rows())
}

/// [`ScatterGpu::impostor_trim`] for `t`.
fn trim_gpu(t: crate::CardTrim) -> [[f32; 4]; 2] {
    let w = t.widths;
    [[w[0], w[1], w[2], w[3]], [w[4], t.y[0], t.y[1], 0.0]]
}

impl ScatterGpu {
    fn impostor(&mut self, i: &crate::Impostor, distance: f32, light: Vec3, msaa: bool) {
        self.impostor = i.center.extend(i.radius).to_array();
        self.impostor_grid = [
            i.grid as f32,
            distance,
            f32::from(u8::from(msaa)),
            if !i.material_atlas {
                0.0
            } else if i.front_depth {
                2.0
            } else {
                1.0
            },
        ];
        self.impostor_light = light.extend(f32::from(u8::from(i.below))).to_array();
        self.impostor_trim = trim_gpu(i.trim);
    }
}

/// One pass's stride in the uniform buffer: a [`ScatterGpu`] rounded up to
/// the 256-byte dynamic offset alignment, so a slot never reads its
/// neighbour's.
const SLOT: u64 = (std::mem::size_of::<ScatterGpu>() as u64).next_multiple_of(256);
/// The pipelines' kinds past a [`ScatterPass`]'s: its impostor's, and its
/// crowd cards'.
const IMPOSTOR_KIND: u8 = 3;
const CARD_KIND: u8 = 6;
/// Past a lit pipeline's kind, its twin over the prepass's own depth
/// (single-sampled, `post::shares_prepass_depth`): the prepass placed every
/// copy's vertices with the same stage, so each fragment that survives meets
/// its own depth exactly, and an Equal test with no depth write lets the GPU
/// reject the hidden ones before shading them (a LessEqual test that writes
/// depth from a shader that may discard shades every fragment first).
const EQUAL_KIND: u8 = 9;
/// Past a mesh pipeline's kind, its twin for a mesh with foliage
/// ([`crate::RenderScene::set_mesh_foliage`]): it reads the mesh's foliage
/// stream ([`crate::FOLIAGE_LAYOUT`]) as a third vertex buffer, so its
/// copies bend, flutter, grow, turn and drop their leaves and shade their
/// crown as the meshlet path's (foliage_canopy.wgsl).
const FOLIAGE_KIND: u8 = 16;
/// Past a shadow pipeline's kind, its opaque twin (`fs_shadow_opaque`): skips
/// `base_color_tex` sampling, and a material shader's colour, for opaque
/// trunks, rocks and boulders.
const OPAQUE_SHADOW_KIND: u8 = 32;

#[derive(Clone, Copy, PartialEq, Eq)]
enum MeshStream {
    Plain = 0,
    Foliage = FOLIAGE_KIND as isize,
    // Culled mesh records carry both drawn states of the root.
    Rooted = 64,
}

/// A scattered mesh's buffers as a draw binds them: its vertices, indices
/// and index count, and its foliage stream when it has foliage.
pub(crate) struct ScatterMesh<'a> {
    pub vertices: wgpu::BufferSlice<'a>,
    pub indices: wgpu::BufferSlice<'a>,
    pub count: u32,
    pub foliage: Option<(wgpu::BufferSlice<'a>, wgpu::BufferSlice<'a>)>,
}

/// What a scatter's chunks were built from, the same for all of them: its
/// terrain's data and placement, the placement's parameters, the layers
/// and the mesh. An edit of the terrain in place keeps it: the chunks
/// whose ground the edit changed go (`edits.rs`, [`ScatterRenderer::edited`]).
#[derive(Debug, PartialEq, Eq, Hash)]
struct ScatterKey {
    /// The terrain data (`usize::MAX`: an instance set's copies).
    data: usize,
    /// The rest of its source: a terrain's height range (both bounds'
    /// bits), which the chunks' bounds span; an instance set's pointer.
    source: u64,
    /// The placement's parameters: the scatter's, the scatters' placed
    /// before it and, when a rule reads it, the water's (as bits).
    params: Vec<u32>,
    /// The terrain's turn and scale (its transform without its place): the
    /// copies are placed about the terrain, so its place, and the scene's
    /// origin (`origin.rs`), move them without placing them again.
    transform: [u32; 16],
    layers: Vec<u32>,
    mesh: usize,
    // A card's mesh share is writable per draw, even when translated
    // placements would otherwise share all of their source transforms.
    writer: Option<usize>,
}

/// A [`ScatterKey`] its chunks' keys share, hashed once. A frame keeps the
/// one of the frame before while its scatter's is the same
/// (`Scatters::shared`), so the keys a frame looks up mostly compare by
/// pointer; any two compare by value, as the key did when every chunk
/// carried its own copy.
#[derive(Clone, Debug)]
struct SharedKey {
    key: Arc<ScatterKey>,
    hash: u64,
}

impl SharedKey {
    /// Keep pointer equality on the hot path for every chunk of a scatter.
    fn reuse(previous: &mut Option<Self>, key: ScatterKey) -> (Self, bool) {
        if let Some(k) = previous
            && *k.key == key
        {
            return (k.clone(), false);
        }
        let replanted = previous.as_ref().is_some_and(|k| k.key.data == key.data);
        use std::hash::{Hash, Hasher};
        // Fixed keys: equal keys hash the same in every map.
        let mut h = std::hash::DefaultHasher::new();
        key.hash(&mut h);
        let shared = SharedKey {
            key: Arc::new(key),
            hash: h.finish(),
        };
        (previous.insert(shared).clone(), replanted)
    }
}

impl PartialEq for SharedKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.key, &other.key) || (self.hash == other.hash && self.key == other.key)
    }
}

impl Eq for SharedKey {}

impl std::hash::Hash for SharedKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

/// Spheres (centre, radius): [`Chunk::bounds`].
type Bounds = Arc<[Vec4]>;

/// What a chunk was built from: its scatter's [`ScatterKey`] and the
/// chunk's place.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ChunkKey {
    scatter: SharedKey,
    chunk: (u32, u32),
}

/// A model's parts share the same terrain footprint. Cache the tile numbers,
/// never their resident slots: a tile can arrive or leave between frames.
struct Footprint {
    layout: crate::terrain_tiles::TerrainLayout,
    span: f32,
    halo: i32,
    bounds: [u32; 4],
    eye: Vec2,
    cells: Vec<Cell>,
}

struct Cell {
    chunk: (u32, u32),
    own: og_cover::grid::Area,
    tiles: Vec<u32>,
    distance: f32,
}

struct Chunk {
    /// Its copies (none: it has none) from `offset`: a page of the GPU
    /// cull's pool at its `slot` (`scatter_cull.rs` ChunkPool), or its own
    /// buffer without compute.
    buffer: Option<wgpu::Buffer>,
    offset: u64,
    slot: Option<crate::scatter_cull::Slot>,
    /// Its copies on the CPU: 0 for a chunk placed on the GPU, whose count
    /// and draws follow its copies in its buffer (`Placed`).
    count: u32,
    placed: Option<Placed>,
    center: Vec3,
    radius: f32,
    /// Spheres about its copies where they stand, for a view its own sphere
    /// reaches: one a copy where they are few enough to ask one by one
    /// ([`instanced::FEW`]), else one a clump of them. None for a chunk
    /// placed on the GPU: its own tells.
    bounds: Bounds,
    root_radius: f32,
    /// Where the copy in each of `bounds` stands, which its level is told
    /// by; none where they bound clumps.
    roots: Vec<Vec3>,
    used: u64,
    /// The level-0 tiles of its terrain under the ground it read, as the GPU
    /// held them when it was placed (none for an instance set's); `None`
    /// once an edit of the terrain away from it kept it: then those the GPU
    /// holds when it is next looked up.
    under: Option<Vec<usize>>,
    /// The rectangle of the terrain's space an edit of which places it
    /// again: the ground it read, grown by how far a decision reads around
    /// a point (`edits.rs`).
    reads: (Vec2, Vec2),
    /// The shade of its terrain's trees it was placed under (`shade.rs`; 0:
    /// it reads none) and the last known to be the same over it.
    shade: u64,
    shade_read: u64,
}

/// Casting copies as the shadow layers ask for them: one sphere about all,
/// then those in it.
pub(crate) struct CasterBound {
    pub center: Vec3,
    pub radius: f32,
    bounds: Bounds,
    /// What the centres and radii of `bounds` lack.
    at: Vec3,
    sway: f32,
}

impl CasterBound {
    pub(crate) fn reaches(&self, visible: impl Fn(Vec3, f32) -> bool) -> bool {
        visible(self.center, self.radius) && in_bounds(&self.bounds, self.at, self.sway, visible)
    }
}

/// Whether `visible` keeps any of `bounds` drawn about `at`, each `sway`
/// wider; it does where there are none to ask.
fn in_bounds(bounds: &[Vec4], at: Vec3, sway: f32, visible: impl Fn(Vec3, f32) -> bool) -> bool {
    bounds.is_empty() || (bounds.iter()).any(|b| visible(b.truncate() + at, b.w + sway))
}

impl Chunk {
    /// Whether `shade` lies over it as it did when it was placed; `told`
    /// holds the ground each older one differs over.
    fn shade_holds(
        &mut self,
        shade: &crate::systems::cover::shade::Changes,
        told: &mut HashMap<u64, Option<Vec<(Vec2, Vec2)>>>,
    ) -> bool {
        if self.shade_read == shade.id {
            return true;
        }
        let regions = (told.entry(self.shade_read))
            .or_insert_with(|| shade.ground_since(self.shade_read, 0.0));
        let holds = regions
            .as_ref()
            .is_some_and(|r| !crate::systems::cover::edits::touches(r, self.reads.0, self.reads.1));
        if holds {
            self.shade_read = shade.id;
        }
        holds
    }
}

/// A chunk placed on the GPU (`cover/place.rs`): the index count its draw
/// was last given.
struct Placed {
    index_count: u32,
    /// `u32::MAX` until placement finishes, then the exact count. A
    /// replaced chunk has its own cell even when it reuses a pool slot.
    copies: Arc<std::sync::atomic::AtomicU32>,
}

/// The work ([`crate::cover_place::work`]) a frame spends on chunks that
/// came into reach: a little over 2 ms of an RTX 3090.
const ARRIVAL_WORK: u64 = 20_000;

/// The chunks that came into reach, placed nearest first over the frames
/// [`ARRIVAL_WORK`] spreads them on, whatever cover or terrain they are of.
#[derive(Default)]
struct Arrivals {
    spent: u64,
    /// How far from the camera a chunk is placed this frame (m).
    within: f32,
    /// The distance and work of those a frame left for the next.
    waiting: Vec<(f32, u64)>,
}

impl Arrivals {
    /// Starts a frame: it reaches as far as its work covers what the last
    /// one left, and a quarter further, so a camera moving away from them
    /// still has some in reach.
    fn begin(&mut self) {
        self.spent = 0;
        self.within = f32::INFINITY;
        self.waiting.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut sum = 0;
        for (distance, work) in self.waiting.drain(..) {
            sum += work;
            if sum >= ARRIVAL_WORK {
                self.within = self.within.min(distance * 1.25);
            }
        }
    }

    /// Whether a chunk `distance` away is placed this frame. The first is
    /// whatever its work, so one larger than a frame's still comes.
    fn admit(&mut self, distance: f32, work: u64) -> bool {
        let fits = self.spent == 0 || self.spent + work <= ARRIVAL_WORK;
        if distance <= self.within && fits {
            self.spent += work;
            return true;
        }
        self.waiting.push((distance, work));
        false
    }
}

/// One scatter's chunks to draw this frame.
pub(crate) struct ScatterBatch {
    pub mesh: usize,
    pub material: usize,
    /// Its material's shader (the scene's index): the lit and prepass
    /// pipelines run its hooks.
    pub shader: Option<usize>,
    pub cast_shadows: bool,
    /// A tree crown above the ground, not grass or debris.
    shelters: bool,
    /// A caster whose shape cannot change with the camera, the wind or its
    /// shader's clock: its shadow is kept (`CullItem::redrawn`).
    still_shadow: bool,
    /// The sun's cascades it casts into, by its size
    /// ([`crate::VegetationBudget::small_cascades`] and `large_cascades`).
    pub cascades: u32,
    /// Whether each level casts whole: its material is solid and the shader
    /// discards nothing.
    opaque: [bool; crate::scatter_cull::SCATTER_LEVELS],
    pub side: Side,
    offset: u32,
    chunks: Vec<ChunkKey>,
    /// The mesh's coarser levels (`ScatterDraw::lods`): the scene's meshes.
    lods: [Option<usize>; crate::scatter_cull::SCATTER_LEVELS - 1],
    lod_materials: [Option<usize>; crate::scatter_cull::SCATTER_LEVELS - 1],
    /// Per chunk, where the GPU cull listed its copies (`None`: drawn
    /// whole).
    culled: Vec<Option<crate::scatter_cull::Culled>>,
    /// How far the wind moves a copy at most: the chunks' bounds grow by it.
    sway: f32,
    /// Where its terrain stands in the frame: its chunks' copies and
    /// bounds are about it.
    at: Vec3,
    /// The impostor's material: the chunks' copies past the impostor
    /// distance draw as it.
    impostor: Option<usize>,
    stream: MeshStream,
}

/// The vertices of an impostor's card: four strips up its height, two
/// triangles each (impostor_common.wgsl `IMP_ROWS`; cover_place.wgsl and
/// scatter_cull.wgsl write the same count into their cards' draws).
pub(crate) const IMPOSTOR_CARD_VERTICES: u32 = 2 * (crate::impostor::CARD_ROWS as u32 + 1);

/// A model batch shares its atlas, sway and top bits (0 and 0: still),
/// foliage and shadow policy.
pub(crate) type ImpostorKey = (
    crate::Impostor,
    u32,
    u32,
    [Option<(crate::MeshHandle, crate::MaterialHandle)>; 2],
    bool,
);

/// The model impostors of one atlas and sway drawn this frame
/// ([`crate::RenderScene::impostors`]): a range of the frame's impostor
/// instances, with their bounds.
pub(crate) struct ImpostorBatch {
    material: usize,
    cast_shadows: bool,
    offset: u32,
    first: u32,
    count: u32,
    center: Vec3,
    radius: f32,
}

/// What [`ScatterRenderer::prepare`] answers: the scatters' batches, the
/// model impostors' and the crowds' cards.
#[derive(Default)]
pub(crate) struct ScatterBatches {
    pub scatters: Vec<ScatterBatch>,
    pub split_depth: bool,
    /// Each due cube's lists, indexed by the original cull item.
    probes: Vec<Vec<crate::scatter_cull::Culled>>,
    pub impostors: Vec<ImpostorBatch>,
    pub cards: Vec<CardBatch>,
}

impl ScatterBatches {
    /// Whether any copy, model impostor or crowd card this frame casts a shadow.
    pub(crate) fn casts(&self) -> bool {
        self.scatters.iter().any(|b| b.cast_shadows)
            || self.impostors.iter().any(|b| b.cast_shadows)
            || self.cards.iter().any(|b| b.input.cast_shadows)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ScatterView {
    Camera,
    Foreground,
    Background,
    Other,
    Probe(usize),
}

/// Which pass a scatter draws into.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScatterPass {
    Lit,
    Prepass,
    Shadow,
}

/// What [`ScatterRenderer::new`] builds its pipelines from.
pub(crate) struct ScatterPipelines<'a> {
    pub growth: super::growth::Growth,
    pub frame_layout: &'a wgpu::BindGroupLayout,
    pub material_layout: &'a wgpu::BindGroupLayout,
    pub shadow_layout: &'a wgpu::BindGroupLayout,
    /// The lit passes' effect group (the screen-space AO), group 3 of the lit pipelines.
    pub fx_layout: &'a wgpu::BindGroupLayout,
    /// The lit module's source with a material shader's hooks.
    pub lit_wgsl: Box<dyn Fn(&str) -> String + Send + Sync>,
    pub samples: u32,
    /// The wind field's lean (`wind_field.rs`) the copies and cards sway by.
    pub wind_field: wgpu::TextureView,
    /// The trample map (`trample.rs`) they part by.
    pub trample: wgpu::TextureView,
    /// Whether compute runs: the main camera's copies are culled on the GPU.
    pub compute: bool,
    /// [`crate::Caps::RG32_STORAGE`]: the cards' lit stage may read the
    /// prepass's view depth (`lit_wgsl` has impostor_kept.wgsl).
    pub kept_depth: bool,
    /// [`crate::RenderInfo::indirect_per_draw`]: the cull's draws read
    /// args of their own (`indirect_own.rs`).
    pub indirect_per_draw: bool,
}

/// A lit or prepass pipeline as its variants.
type LitVariants = Variants<Deferred<wgpu::RenderPipeline>>;

/// Draws [`ScatterDraw`]s from cached chunks.
pub(crate) struct ScatterRenderer {
    /// Shared by lit and prepass shading, including projected wet gloss.
    lit_fx_layout: wgpu::PipelineLayout,
    /// The main camera's scatter group layout with the prepass's view
    /// depth, and the cards' lit layout over it (renderer.rs); none under
    /// MSAA or without compute.
    card_depth: Option<(wgpu::BindGroupLayout, wgpu::PipelineLayout)>,
    card_depth_cache:
        std::cell::RefCell<crate::gpu::bind_cache::BindCache<(wgpu::Buffer, wgpu::TextureView)>>,
    shadow_layout: wgpu::PipelineLayout,
    lit_module: wgpu::ShaderModule,
    /// The features the lit module declares (pipeline_features.rs).
    declared: Features,
    shadow_module: wgpu::ShaderModule,
    /// The lit module with each material shader's hooks (the scene's
    /// shader index), made when a scatter's material first uses it, with
    /// the features it declares; the shadow module with them, and whether
    /// they may discard.
    hooked: HashMap<usize, (wgpu::ShaderModule, Features, wgpu::ShaderModule, bool)>,
    lit_wgsl: Box<dyn Fn(&str) -> String + Send + Sync>,
    samples: u32,
    /// The lit and prepass kinds' pipelines, each as the variant for the
    /// frame's features and the full one (pipeline_features.rs).
    pipelines: HashMap<(Option<usize>, Side, u8), LitVariants>,
    /// The features the frame's lit and prepass pipelines draw with (the
    /// renderer's `frame_features`: every one in a capture).
    pub features: Features,
    /// The shadow kinds' pipelines (single-pass R32Float, shadow_target.rs).
    shadow_pipelines: HashMap<(Option<usize>, Side, u8), Deferred<wgpu::RenderPipeline>>,
    uniform_layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    uniform_bytes: Vec<u8>,
    slots: u64,
    group: wgpu::BindGroup,
    chunks: rustc_hash::FxHashMap<ChunkKey, Chunk>,
    /// Each instance set's copies of a kind by chunk (`instanced.rs`), by
    /// the set's pointer and the kind, the set kept so the pointer is not
    /// reused while it is here.
    instance_buckets: HashMap<
        (usize, u16),
        (
            Arc<og_render_data::instances::InstanceSet>,
            Arc<instanced::Buckets>,
        ),
    >,
    /// Per scatter (its index in the scene's), the [`SharedKey`] its
    /// chunks were last looked up by.
    shared: Vec<Option<SharedKey>>,
    footprints: Vec<Option<Footprint>>,
    cull_items: Vec<crate::scatter_cull::CullItem>,
    /// Per terrain data, the revision its chunks were last brought to
    /// ([`ScatterRenderer::edited`]).
    revisions: Vec<Option<u64>>,
    /// Per scatter, where its terrain stood in the world the last frame
    /// (its place plus the scene's origin): how far it moved since.
    stood: Vec<Option<Vec3>>,
    /// The plants on show, by their name and first part's mesh: what is new
    /// waits for the pipelines of all its parts.
    drawn: std::collections::HashSet<(u64, usize)>,
    /// Whether the frame draws the copies' and the models' cards, and the
    /// crowds': not before every pass can.
    cards_shown: bool,
    crowd_cards_shown: bool,
    frame: u64,
    /// Chunks built for the last frame.
    pub built: u32,
    /// An in-reach, resident chunk had to wait for the next placement budget.
    pub placement_pending: bool,
    /// The covers of the last frame with ground in reach whose terrain had
    /// no room for it (`cover/limits.rs`).
    pub(crate) unheld: Vec<crate::CoverLimit>,
    arrivals: Arrivals,
    /// Whether any cover was placed yet: the chunks held do not say, as a
    /// camera cut far away evicts them all.
    planted: bool,
    /// The chunks an edit of their ground took this frame: placed again in
    /// it, so no cover goes and comes back under a brush.
    uprooted: std::collections::HashSet<ChunkKey>,
    /// The wind field's lean (`wind_field.rs`) and the trample map.
    wind_field: wgpu::TextureView,
    trample: wgpu::TextureView,
    /// The frame's model impostors' transforms, and how many it holds.
    impostor_instances: Option<(wgpu::Buffer, u64)>,
    /// A card's quad (6 indices) and the CPU path's card records, with
    /// their capacity in bytes.
    card_quad: wgpu::Buffer,
    card_instances: Option<(wgpu::Buffer, u64)>,
    /// The GPU cull (with compute), whose pool holds the chunks' copies.
    pub(crate) cull: Option<crate::scatter_cull::ScatterCull>,
    /// The GPU placement (with compute) and this frame's placed chunks, in
    /// the order of their jobs.
    place: Option<crate::cover_place::CoverPlace>,
    placed_chunks: Vec<ChunkKey>,
    /// Chunks awaiting a placement count, including earlier submissions.
    counting: Arc<std::sync::atomic::AtomicUsize>,
}
