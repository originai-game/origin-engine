//! What extraction keeps between frames: queued text, models' levels of
//! detail and the render state.

use super::*;
use std::collections::BTreeMap;

/// A queued `og.render.text`.
#[derive(Clone, Debug)]
pub(crate) struct QueuedText {
    /// Its font's family (`crate::present::faces::family_of`).
    pub family: String,
    pub text: String,
    pub position: Vec3,
    pub size: f32,
    pub rotation: f32,
    pub color: [f32; 4],
    pub layer: i32,
    /// In the overlay (CSS pixels, y down), cut to this clip.
    pub screen: bool,
    pub clip: Option<[f32; 4]>,
    /// World text: an outline (width as a fraction of the distance range) and its colour.
    pub outline: f32,
    pub outline_color: [f32; 4],
    /// World text: a billboard (`TextDesc.facing`) turning about its
    /// position (`og_render::TextFacing`).
    pub facing: og_render::SpriteFacing,
    /// Each line placed `align` of its width back from the position (0
    /// its start, 0.5 its middle, 1 its end).
    pub align: f32,
}

/// One model's parts: per part the mesh, the material and the node's
/// transform within the model.
pub(crate) type Parts = Vec<(MeshHandle, MaterialHandle, Mat4)>;

/// A model's levels of detail (`og-render`'s `lod.rs` picks them, each
/// part its own where it stands, `frame/models.rs`): per part, the meshes
/// of its coarser levels with their errors, the sphere about the model and
/// the box about each part in the model's space.
#[derive(Clone, Debug)]
pub(crate) struct ModelLods {
    /// Per part, its coarser levels' meshes with their errors in the
    /// model's units (og-cook's `Lod::error`, the part's node scale in).
    pub parts: Vec<Vec<(MeshHandle, f32)>>,
    /// Per part and coarse level, the reparameterised surface, if any.
    pub materials: Vec<Vec<Option<MaterialHandle>>>,
    pub center: Vec3,
    pub radius: f32,
    /// Per part, the least and greatest corner of the box about it in the
    /// model's space: a part draws the level seen from its box's nearest
    /// point, so the far blocks of a crown the camera stands under are not
    /// held at the nearest's. A sphere about a block reaches metres past it.
    pub places: Vec<[Vec3; 2]>,
    /// Raw primitive meshes paired with their placed, model-space scatter
    /// mesh and that mesh's coarser levels with their errors, placed alike:
    /// og.GroundCover's, so 3D only.
    pub scatter_meshes: Vec<(MeshHandle, MeshHandle, og_render::ScatterLevels)>,
    /// The model's impostor and its error: the level after the parts'
    /// coarsest (`og_render::Impostor`).
    pub impostor: Option<(og_render::Impostor, f32)>,
    /// The errors of the model's levels after the full meshes
    /// ([`ModelLods::steps`]).
    steps: Vec<f32>,
    /// Per part, the errors of the levels it draws
    /// ([`ModelLods::part_errors`]).
    chains: Vec<Vec<f32>>,
}

impl ModelLods {
    pub(crate) fn new(
        parts: Vec<Vec<(MeshHandle, f32)>>,
        materials: Vec<Vec<Option<MaterialHandle>>>,
        (center, radius): (Vec3, f32),
        places: Vec<[Vec3; 2]>,
        scatter_meshes: Vec<(MeshHandle, MeshHandle, og_render::ScatterLevels)>,
        impostor: Option<(og_render::Impostor, f32)>,
    ) -> Self {
        let limit = impostor.map_or(f32::INFINITY, |i| i.1);
        let chains = parts
            .iter()
            .map(|p| {
                let coarser = p.iter().scan(0.0f32, |worst, l| {
                    *worst = worst.max(l.1);
                    Some(*worst)
                });
                std::iter::once(0.0)
                    .chain(coarser.take_while(|&e| e < limit))
                    .collect()
            })
            .collect();
        ModelLods {
            steps: Self::steps(&parts),
            chains,
            parts,
            materials,
            center,
            radius,
            places,
            scatter_meshes,
            impostor,
        }
    }

    /// The model's levels after the full meshes, as the errors they allow:
    /// every error at which some part has a coarser level to turn to. The
    /// model's level says how coarse it is as a whole (what a probe reads,
    /// and where its impostor takes over); what each part draws is its own
    /// choice among its own levels ([`ModelLods::part_errors`]). Errors
    /// closer than the hysteresis are one level, and the closest are
    /// merged into the larger while there are more than a chain keeps.
    fn steps(parts: &[Vec<(MeshHandle, f32)>]) -> Vec<f32> {
        let mut steps: Vec<f32> = parts
            .iter()
            .flat_map(|p| {
                p.iter().scan(0.0f32, |worst, l| {
                    *worst = worst.max(l.1);
                    Some(*worst)
                })
            })
            .collect();
        steps.sort_by(f32::total_cmp);
        steps.dedup();
        loop {
            let closest = steps
                .windows(2)
                .map(|w| w[1] / w[0])
                .enumerate()
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match closest {
                Some((i, ratio))
                    if ratio < 1.0 + og_render::lod::LOD_HYSTERESIS
                        || steps.len() >= og_render::lod::MAX_LOD_LEVELS =>
                {
                    steps.remove(i);
                }
                _ => break,
            }
        }
        steps
    }

    /// The error per level of its own that part `part` draws, its full
    /// mesh first (0): a level's error counts as at least the one before
    /// it. Each part turns at its own errors (`lod::select` on this
    /// chain), so a trunk whose last level stands metres off never holds
    /// the crown at a fine one, nor one block of a crown another whose
    /// levels stand closer. Its levels no finer than the model's impostor
    /// are never drawn: the impostor is the finer picture by then.
    pub fn part_errors(&self, part: usize) -> &[f32] {
        self.chains.get(part).map_or(&[], |c| c)
    }

    /// The material of `part` at `level` of its own.
    pub(crate) fn material(
        &self,
        part: usize,
        level: usize,
        source: MaterialHandle,
    ) -> MaterialHandle {
        let Some(levels) = self.materials.get(part).filter(|p| !p.is_empty()) else {
            return source;
        };
        level
            .checked_sub(1)
            .and_then(|k| levels[k.min(levels.len() - 1)])
            .unwrap_or(source)
    }

    /// The model's error per level, level 0 first (0), then each of its
    /// levels' ([`ModelLods::steps`]), then its impostor's, when it has
    /// one. The impostor replaces the mesh levels whose error is no
    /// smaller than its own (it is the finer picture and the cheaper
    /// draw), so a model whose coarse levels simplify badly (a palm's
    /// fronds, metres off) still reaches its impostor rather than having
    /// its texel's error raised to theirs by `lod::select`.
    pub fn errors(&self) -> Vec<f32> {
        std::iter::once(0.0)
            .chain(self.steps[..self.mesh_levels() - 1].iter().copied())
            .chain(self.impostor.map(|i| i.1))
            .collect()
    }

    /// The level index of the impostor, when the model has one.
    pub fn impostor_level(&self) -> Option<usize> {
        self.impostor.map(|_| self.mesh_levels())
    }

    /// The largest error of the parts' own level `k` (0: the full meshes,
    /// 0), a part with fewer levels standing at its coarsest: a crowd's
    /// parts turn together (`og_render::Crowd::errors`).
    pub(crate) fn mesh_error(&self, k: usize) -> f32 {
        if k == 0 {
            return 0.0;
        }
        self.parts
            .iter()
            .filter_map(|p| p.get(k - 1).or(p.last()))
            .map(|x| x.1)
            .fold(0.0, f32::max)
    }

    /// How many mesh levels the model has (the full meshes counted): all
    /// of them, or with an impostor those finer than it.
    pub(super) fn mesh_levels(&self) -> usize {
        let limit = self.impostor.map_or(f32::INFINITY, |i| i.1);
        1 + self.steps.iter().take_while(|&&e| e < limit).count()
    }
}

/// The render side of an engine, shared with the probe's capture hook.
pub(crate) struct RenderState {
    pub scene: RenderScene,
    /// Keep the game's record and player override with the extracted fields:
    /// either can change before the next dump_render command.
    pub quality_sources: Option<(&'static str, Option<og_render::QualityPreset>)>,
    pub backend: Option<Box<dyn RenderBackend>>,
    /// Material handles (`og.render.standardMaterial`, glTF materials) by index.
    pub materials: crate::world::assets::Slots<MaterialHandle>,
    /// Geometry handles (glTF primitives) by index.
    pub geometries: crate::world::assets::Slots<MeshHandle>,
    /// Visual convex planes by geometry, and the box they bound, rebuilt
    /// only when its mesh changes.
    pub convex_planes: BTreeMap<u64, (MeshHandle, u64, crate::bind::stands::Bounded)>,
    /// Visual trimesh BVHs by geometry, rebuilt only when its mesh changes.
    pub trimesh_bvhs: BTreeMap<u64, (MeshHandle, u64, super::frame::SolidMesh)>,
    /// What stands at the instances of instanced colliders.
    pub collider_stands: crate::bind::stands::Stands,
    /// How the colliders the frame collides with moved over the last tick.
    pub collider_history: super::frame::ColliderHistory,
    /// Model parts by asset handle bits.
    pub models: IdMap<u64, Parts>,
    /// A model's parts merged into one geometry, by asset handle bits: what a
    /// content reference to a model of many parts names in a record
    /// (`world::assets::bindings::model_geometry`).
    pub merged_models: IdMap<u64, u64>,
    /// The models' levels of detail by asset handle bits (models with one
    /// level have none).
    pub model_lods: IdMap<u64, ModelLods>,
    /// The other plants of a plant model's set, in order, by the asset
    /// handle bits of its first.
    pub individuals: IdMap<u64, Vec<u64>>,
    /// Per bundle, the textures and meshes loaded models share, and the
    /// materials theirs draw in the batches of (assets.rs `insert_model`).
    pub shared: IdMap<usize, og_bundle::runtime::GeometryCache>,
    /// The level each og.Model entity drew last (by entity bits): the
    /// hysteresis of the next choice, and what dump_entity reports.
    pub lod_drawn: IdMap<u64, u8>,
    /// The level of its own each part of an entity drew last
    /// ([`ModelLods::part_errors`]): the parts' hysteresis.
    pub lod_parts: IdMap<u64, Vec<u8>>,
    /// The models cross-fading with their impostor (`frame/models.rs`):
    /// the side each fades out from (its impostor's level, or 0 for its
    /// meshes) and the frame time in ticks its fade started
    /// (`crate::present::reveal::Reveal::now`).
    pub lod_fades: IdMap<u64, (u8, f64)>,
    /// The parts cross-fading between two of their own levels: per
    /// entity, the part, the level it fades out from and when the fade
    /// started.
    pub lod_part_fades: IdMap<u64, Vec<(u32, u8, f64)>>,
    /// The last frame's models, copied by a frame where they hold (`kept.rs`).
    pub kept_models: KeptModels,
    /// The water records rebased in earlier frames (`og_render::OriginMemo`).
    pub origin_memo: og_render::OriginMemo,
    /// The models and proxies fading in (`crate::present::reveal`).
    pub reveal: crate::present::reveal::Reveal,
    /// What blends into the ground (`crate::present::seam`).
    pub seams: crate::present::seam::Seams,
    /// The rooms with a light on (`crate::present::windows`).
    pub windows: crate::present::windows::Windows,
    /// og.render.compile asked for the renderer's pipelines, and some are
    /// still to make: each frame makes a few ([`crate::present::loading`]).
    pub compile: bool,
    /// Where few compile at once ([`RenderBackend::compiles_few`]), once
    /// those are made and the game is played: the lit variants with every
    /// feature, one at a time.
    pub compile_rest: bool,
    /// The game waits for its loading ([`crate::present::loading`]).
    pub loading: bool,
    /// og.render.compile also asked for the work a played tick first
    /// reaches ([`crate::present::loading::warm_tick`]), done after the
    /// next frame.
    pub warm_tick: bool,
    /// The scene was whole once (even if pipelines were still warming), or
    /// the game called og.loading.done: display frames from then on adapt their
    /// exposure; before it each meters its own (`SceneFrame::loading`).
    pub loaded: bool,
    /// The swaying models (og.Model.sway, `sway.rs`): their tops and the
    /// meshes given a trunk's foliage.
    pub sway: sway::SwayModels,
    /// The baked reflection probes' captures tried (`crate::present::probes`).
    pub probe_bakes: crate::present::probes::ProbeBakes,
    /// Text queued during the current tick, and that tick.
    pub texts: Vec<QueuedText>,
    pub texts_tick: u64,
    /// Wall time the probe's screenshots took (render, read back, PNG)
    /// since the step began: not the game's step time.
    pub capture_ms: f64,
    /// The camera the probe's last capture drew from, in world space
    /// (`og_probe::Capture::shot_camera`).
    pub shot_camera: Option<og_render::Camera>,
    /// The effects games declare as data (`crate::present::fx`), with the sprites
    /// and ribbons queued during the current tick.
    pub fx: crate::present::fx::FxState,
    /// Textures by Texture handle index (`og.load.texture`).
    pub textures: crate::world::assets::Slots<og_render::TextureHandle>,
    /// Texture arrays by TextureArray handle index (`og.load.textureArray`).
    pub texture_arrays: Vec<crate::world::assets::LoadedArray>,
    /// Videos by Video handle index (`og.load.video`), and og.VideoPlayer's layout.
    pub videos: Vec<crate::bind::video::LoadedVideo>,
    pub video_bundles: BTreeMap<usize, usize>,
    pub shader_bundles: BTreeMap<usize, usize>,
    pub released_shaders: std::collections::BTreeSet<usize>,
    pub video_player: Option<Layout>,
    /// A video player with `wait` is playing and its frame is not shown
    /// yet (set by extraction): the next display frame runs no tick, so the
    /// world waits for the footage (crate::engine::tick's `frame`).
    pub video_stalled: bool,
    /// Layouts of the engine records extraction reads.
    pub camera: Option<Layout>,
    pub settings: Option<Layout>,
    pub draw: DrawLayouts,
    /// The game's RenderOptions (antialias, shadowMapSize).
    pub options: Value,
    /// The play surface the host reported (`set_viewport`); `None` uses the
    /// render target at one CSS pixel per device pixel.
    pub viewport: Option<og_ui_model::Viewport>,
    /// The viewport og.ui.previewViewport set (a preview, `og inspect ui`'s
    /// phone at 2 device pixels per CSS pixel): over the host's, the CSS
    /// surface the screen overlay is laid on ([`crate::present::fx::viewport`]), as
    /// the UI lays out on it.
    pub preview: Option<og_ui_model::Viewport>,
    /// The command channel's `cover`: where a host's control would cover
    /// the surface (`Viewport.covered`), over whatever the host reports,
    /// so a native run lays out as the published page with its Back does.
    pub cover: Option<og_ui_model::Rect>,
    /// The player's colour vision filter (og.ui.configure's colorVision),
    /// over the whole frame whether or not the UI draws anything.
    pub color_filter: Option<og_render::ColorFilter>,
    /// The UI's icon atlas, which the new core lays out and paints with.
    pub ui_icons: og_ui::icons::IconAtlas,
    /// The font files TSX text is laid out from and rastered
    /// (`crate::present::faces`).
    pub ui_faces: crate::present::faces::Faces,
    /// World and overlay text's rasters and its layout scratch
    /// (`crate::present::faces::text_glyphs`).
    pub text_strikes: og_text::strike::Strikes,
    pub text_layout: og_text::layout::Text,
    /// Laid-out world and overlay texts, kept while what they were made from stands.
    pub text_cache: og_text::strike::TextCache,
    /// The documents, on og-ui's new core.
    pub ui: Option<Box<crate::present::ui::Ui>>,
    /// Warnings of the last extraction, for the engine's log.
    pub notes: Vec<String>,
    /// Streaming groups whose models were hidden this frame; extraction
    /// warns about missing or failed groups (`world::stream::warn_waiting`).
    pub waiting_groups: std::collections::BTreeSet<String>,
    /// The opening scene, while a host's loading screen covers it.
    pub opening: crate::present::opening::Opening,
    /// The engine this state draws (its id: the paths a river follows are
    /// its own, `timeline::path_of`).
    pub engine: u32,
    /// Each character a text drew, judged once a run: a face covers it, or
    /// it is warned of on the tick it was first drawn
    /// (`crate::present::faces::lacking`).
    pub glyphs_judged: std::collections::BTreeSet<char>,
    /// The last frame's og.Vfx: drawn, and left out past
    /// RenderSettings.maxVfx or maxVfxParticles (the render dump's `vfx`).
    pub vfx_drawn: u32,
    pub vfx_dropped: u32,
    /// The og.Vfx drawn with fewer particles, alone over
    /// RenderSettings.maxVfxParticles.
    pub vfx_thinned: u32,
    #[cfg(not(feature = "publish"))]
    pub vfx_limits: Vec<crate::present::vfx::Limited>,
    /// The last frame's og.Vfx, layer by layer (the dump's `vfx.effects`).
    #[cfg(not(feature = "publish"))]
    pub vfx_layers: Vec<crate::present::vfx::Layers>,
    /// The inspector (development builds): its panel is drawn over the
    /// frame, above the game's UI.
    #[cfg(not(feature = "publish"))]
    pub inspector: Option<Box<crate::author::inspector::Inspector>>,
    /// The feel modules' drawing state (`crate::present::feel`).
    pub feel: crate::present::feel::FeelRender,
    /// Presentation-only camera state (`crate::present::camera_presentation`).
    pub camera_presentation: crate::present::camera_presentation::SharedCameraPresentation,
    /// The atmosphere's and the physics extras' drawing state (`crate::present::atmosphere`).
    pub atmo: crate::present::atmosphere::AtmoState,
    /// The effect materials loaded (`crate::present::effect`).
    pub effects: crate::present::effect::EffectState,
    /// The pixel terrains' and pieces' textures (`crate::bind::destruction2d`).
    pub pixel: crate::bind::destruction2d::PixelRender,
    /// The environment maps loaded (`crate::present::environment`).
    pub env: crate::present::environment::EnvState,
    /// The terrains loaded (`crate::bind::terrain`).
    pub terrain: crate::bind::terrain::TerrainState,
    /// The last frame's hierarchy, kept for its allocations.
    pub hierarchy: Hierarchy,
    /// Where og.WorldOrigin put the world's zero for the last frame (R12):
    /// `scene.origin` is in the absolute world, so the world's place of a
    /// drawn position is it plus `scene.origin` less this.
    pub zero: Vec3,
    /// Runtime geometry, lines, points, debug draw (`crate::present::geometry`).
    pub geo: crate::present::geometry::GeoState,
    /// The entity of each drawable of the last extraction (`crate::author::describe`).
    pub ids: crate::author::describe::DrawIds,
    /// The frame drawn last (og-render's `FrameStats::frame`) while `ids`
    /// still describe it: the owners its cull record is read with.
    #[cfg(not(feature = "publish"))]
    pub drawn_frame: Option<u64>,
    /// The owners of the drawables of frames drawn before `ids` were made
    /// again, kept until their cull record answers (the web's readback, or
    /// a probe call that extracted since), newest last
    /// (`crate::author::describe`).
    #[cfg(not(feature = "publish"))]
    pub cull_ids: std::collections::VecDeque<crate::author::describe::CullIds>,
    /// Render targets, secondary cameras and custom post passes (`crate::present::views`).
    pub views: crate::present::views::ViewState,
    /// Baked lighting of the scenes instantiated (`crate::present::baked`).
    pub baked: crate::present::baked::BakedState,
    /// The HLOD trees of the scenes instantiated (`crate::present::hlod`).
    pub hlod: crate::present::hlod::HlodState,
    /// The review camera in force (`view`, `turntable`: `crate::author::review`).
    pub review: Option<crate::author::review::ReviewView>,
    /// The art contract's runtime defaults (`crate::present::art`).
    pub art: crate::present::art::ArtState,
    /// The vectors and UI materials elements draw with (`crate::present::ui_draw`).
    pub ui_draw: crate::present::ui_draw::UiDrawState,
    /// Interpolation between ticks (`crate::present::interpolate`).
    pub interp: crate::present::interpolate::InterpState,
    /// How the frame is presented (`crate::present::display`).
    pub display: crate::present::display::DisplayState,
    /// The cooked textures in the renderer, decoded again for a new
    /// device's encodings (`crate::world::assets::retranscode`).
    pub decoded: crate::world::assets::Decoded,
    /// Each particle system's ticks, by its id (`crate::present::presentation`).
    pub particle_history: IdMap<u64, std::sync::Arc<og_render::ParticleHistory>>,
    pub sweeps: crate::present::vfx::Sweeps,
    pub thrown: crate::present::vfx::Thrown,
    /// The drawings effects lay over this frame's whole picture, under the HUD.
    pub fills: Vec<og_render::Sprite>,
    /// The presentation checkpoints kept for probe snapshots (`crate::present::presentation`).
    pub checkpoints: crate::present::presentation::Checkpoints,
    /// The entities with an og.Weathered of their own this frame, and one more
    /// than each one's place in `SceneObjects::worn` (`weathered::name`).
    pub worn_named: IdMap<u64, u16>,
    /// `KeptInstances::list` that `touched` corresponds to (0: none).
    pub touched_list: u64,
    /// The instances, sorted, that last frame's passes over the finished
    /// list changed (`occlusion::apply`, `weathered::apply`), and to what.
    pub touched: Vec<(u32, super::frame::Touch)>,
    /// Reusable scratch for this frame's.
    pub touched_scratch: Vec<(u32, super::frame::Touch)>,
    /// Empty swap-in `RenderScene` held while `self.scene` is owned by a
    /// pipelined render worker, so `self.scene` keeps its retained `scene.id()`
    /// across frames without allocation or identity reset.
    pub spare_scene: Option<RenderScene>,
    /// Metadata for a pipelined frame currently running on the render worker.
    pub pending_frame: Option<PendingFrame>,
    /// Completed bookkeeping from the most recently finished pipelined frame,
    /// drained into `Engine::state` on the next `render()` / query.
    pub last_completed: Option<CompletedFrame>,
    /// Error returned by the most recently finished pipelined frame.
    pub last_error: Option<String>,
    /// Ordered uniform writes for the next frame, already validated
    /// against the immutable material and post definitions on the worker.
    pub deferred_params: Vec<ParamUpdate>,
    /// Public slots issued this tick. Only the worker's scene can allocate
    /// the corresponding renderer handles, in creation order on return.
    pub deferred_materials: Vec<(usize, og_render::StandardMaterial)>,
    /// Dynamic geometries' new meshes for the next frame, by mesh index:
    /// what a tick wrote while the renderer drew the last one. A tick reads
    /// them through [`TickMeshes`].
    pub deferred_meshes: BTreeMap<usize, (MeshHandle, og_render::MeshData)>,
    /// Text-entry update deferred while a pipelined frame was in flight.
    pub deferred_text_entry: Option<(Value, Option<String>)>,
    /// Cursor shape update deferred while a pipelined frame was in flight.
    pub deferred_cursor: Option<crate::host::ui_cursor::CursorShape>,
}

pub(crate) enum ParamUpdate {
    Material(og_render::MaterialHandle, String, Vec<f32>),
    Post(og_render::PostHandle, String, Vec<f32>),
}

/// Metadata for a pipelined frame currently executing on the render worker.
pub(crate) struct PendingFrame {
    pub tick: u64,
    pub interval_ms: Option<f64>,
    pub began: f64,
    pub t0: f64,
    pub engine_id: u32,
}

/// Bookkeeping produced when a frame finishes rendering, applied to
/// `Engine::state` on the main thread.
pub(crate) struct CompletedFrame {
    pub tick: u64,
    pub interval_ms: Option<f64>,
    pub began: f64,
    pub finished_ms: f64,
    pub t0: f64,
    pub render_ms: f64,
    pub passes: Vec<og_render::PassTiming>,
    pub gpu: Vec<og_render::GpuFrame>,
    pub frame: og_render::FrameStats,
    pub notes: Vec<String>,
    pub waiting_groups: std::collections::BTreeSet<String>,
    pub warm_tick: bool,
}

/// Owns [`RenderState`] behind a `RefCell` and transparently joins any
/// in-flight pipelined render before handing out a normal borrow.
///
/// Pure-metadata callers on the tick-to-tick overlap path use
/// [`borrow_detached`](Self::borrow_detached) /
/// [`borrow_mut_detached`](Self::borrow_mut_detached), which must never
/// touch `scene` or GPU `backend` methods.
pub(crate) struct RenderCell {
    inner: std::cell::RefCell<RenderState>,
    in_flight: std::cell::Cell<bool>,
}

impl RenderCell {
    pub(crate) fn new(state: RenderState) -> Self {
        Self {
            inner: std::cell::RefCell::new(state),
            in_flight: std::cell::Cell::new(false),
        }
    }

    pub(crate) fn is_in_flight(&self) -> bool {
        self.in_flight.get()
    }

    /// Marks a pipelined render as in flight after `start_render` returned
    /// `Ok(None)` and `rs.scene` was swapped with `rs.spare_scene`.
    pub(crate) fn mark_in_flight(&self) {
        self.in_flight.set(true);
    }

    /// Waits for an in-flight pipelined render to finish, restoring `rs.scene`
    /// and running post-render `RenderState` bookkeeping. Safe to call when
    /// idle (no-op) and panic-safe (`in_flight` is cleared before borrowing).
    pub(crate) fn flush(&self) {
        if !self.in_flight.get() {
            return;
        }
        self.in_flight.set(false);
        self.inner.borrow_mut().finish_in_flight();
    }

    /// Between two parts of long work: [`RenderBackend::waiting`], unless a
    /// frame is being drawn or the state is in use.
    pub(crate) fn waiting(&self) {
        if !self.in_flight.get()
            && let Ok(mut rs) = self.inner.try_borrow_mut()
        {
            waiting(&mut rs.backend);
        }
    }

    pub(crate) fn borrow(&self) -> std::cell::Ref<'_, RenderState> {
        self.flush();
        self.inner.borrow()
    }

    pub(crate) fn borrow_mut(&self) -> std::cell::RefMut<'_, RenderState> {
        self.flush();
        self.inner.borrow_mut()
    }

    pub(crate) fn try_borrow(
        &self,
    ) -> Result<std::cell::Ref<'_, RenderState>, std::cell::BorrowError> {
        if self.in_flight.get() {
            let mut rs = match self.inner.try_borrow_mut() {
                Ok(rs) => rs,
                Err(_) => {
                    let r = self.inner.try_borrow();
                    assert!(
                        r.is_err(),
                        "RenderCell::try_borrow called while a detached immutable borrow is active"
                    );
                    return r;
                }
            };
            self.in_flight.set(false);
            rs.finish_in_flight();
        }
        self.inner.try_borrow()
    }

    pub(crate) fn try_borrow_mut(
        &self,
    ) -> Result<std::cell::RefMut<'_, RenderState>, std::cell::BorrowMutError> {
        if self.in_flight.get() {
            let mut rs = self.inner.try_borrow_mut()?;
            self.in_flight.set(false);
            rs.finish_in_flight();
            return Ok(rs);
        }
        self.inner.try_borrow_mut()
    }

    /// A viewport query needs size and colour space, not the worker's result.
    pub(crate) fn try_borrow_frame(
        &self,
    ) -> Result<std::cell::Ref<'_, RenderState>, std::cell::BorrowError> {
        let state = self.try_borrow_detached()?;
        if self.is_in_flight() && state.submitted_frame().is_none() {
            drop(state);
            return self.try_borrow();
        }
        Ok(state)
    }

    /// Reads the inputs of the submitted frame when available. Use
    /// `RenderState::submitted_frame` before touching `scene` or `backend`.
    pub(crate) fn try_borrow_inputs(
        &self,
    ) -> Result<std::cell::RefMut<'_, RenderState>, std::cell::BorrowMutError> {
        let state = self.try_borrow_mut_detached()?;
        if self.is_in_flight() && state.submitted_frame().is_none() {
            drop(state);
            return self.try_borrow_mut();
        }
        Ok(state)
    }

    /// Borrows without flushing an in-flight pipelined render. Callers MUST NOT
    /// inspect `scene` (temporarily swapped with `spare_scene`) or call GPU
    /// methods on `backend`.
    pub(crate) fn borrow_detached(&self) -> std::cell::Ref<'_, RenderState> {
        self.inner.borrow()
    }

    /// Mutably borrows without flushing an in-flight pipelined render. Callers
    /// MUST NOT inspect `scene` or call GPU methods on `backend`.
    pub(crate) fn borrow_mut_detached(&self) -> std::cell::RefMut<'_, RenderState> {
        self.inner.borrow_mut()
    }

    pub(crate) fn try_borrow_detached(
        &self,
    ) -> Result<std::cell::Ref<'_, RenderState>, std::cell::BorrowError> {
        self.inner.try_borrow()
    }

    pub(crate) fn try_borrow_mut_detached(
        &self,
    ) -> Result<std::cell::RefMut<'_, RenderState>, std::cell::BorrowMutError> {
        self.inner.try_borrow_mut()
    }
}

impl Drop for RenderCell {
    fn drop(&mut self) {
        if self.in_flight.get() {
            self.in_flight.set(false);
            self.inner.get_mut().finish_in_flight();
        }
    }
}

/// The scene a tick reads: the submitted frame's while the renderer draws it
/// ([`RenderCell::try_borrow_inputs`]), else the state's own.
pub(crate) fn inputs<'a>(
    scene: &'a RenderScene,
    backend: &'a Option<Box<dyn RenderBackend>>,
    pending: &Option<PendingFrame>,
) -> &'a RenderScene {
    if pending.is_none() {
        return scene;
    }
    let submitted = backend.as_ref().and_then(|b| b.submitted_frame());
    submitted.expect("frame inputs").scene
}

/// The meshes as a tick reads them: the scene's ([`inputs`]) under those
/// written since the renderer took it ([`RenderState::deferred_meshes`]), so
/// what a tick finds does not depend on whether a frame is being drawn.
#[derive(Clone, Copy)]
pub(crate) struct TickMeshes<'a> {
    pub scene: &'a RenderScene,
    pub next: &'a BTreeMap<usize, (MeshHandle, og_render::MeshData)>,
}

impl<'a> TickMeshes<'a> {
    pub(crate) fn mesh(&self, handle: MeshHandle) -> Option<&'a og_render::MeshData> {
        match self.next.get(&handle.index()) {
            Some((h, mesh)) => (*h == handle).then_some(mesh),
            None => self.scene.mesh(handle),
        }
    }

    /// The mesh's revision, a waiting one's as the scene will count it.
    pub(crate) fn revision(&self, index: usize) -> u64 {
        self.scene.mesh_revision(index) + u64::from(self.next.contains_key(&index))
    }
}

impl RenderState {
    /// Only read-only inputs are available until the renderer returns.
    /// Backends that cannot share them fall back to a normal borrow.
    pub(crate) fn submitted_frame(&self) -> Option<og_render::SubmittedFrame<'_>> {
        self.pending_frame.as_ref()?;
        self.backend.as_ref()?.submitted_frame()
    }

    pub(crate) fn buffering(&self) -> bool {
        self.video_stalled
            || (self.display.kind == crate::FrameKind::Display
                && self.backend.as_ref().is_some_and(|b| b.waiting_for_scene()))
    }

    pub fn new(options: Value) -> RenderState {
        RenderState {
            engine: 0,
            scene: RenderScene::new(),
            quality_sources: None,
            backend: None,
            materials: Default::default(),
            geometries: Default::default(),
            convex_planes: BTreeMap::new(),
            trimesh_bvhs: BTreeMap::new(),
            collider_stands: Default::default(),
            collider_history: Default::default(),
            models: IdMap::new(),
            merged_models: IdMap::new(),
            model_lods: IdMap::new(),
            individuals: IdMap::new(),
            shared: Default::default(),
            lod_drawn: IdMap::new(),
            lod_parts: IdMap::new(),
            lod_fades: IdMap::new(),
            lod_part_fades: IdMap::new(),
            kept_models: KeptModels::default(),
            seams: Default::default(),
            windows: Default::default(),
            origin_memo: og_render::OriginMemo::default(),
            reveal: Default::default(),
            compile: false,
            compile_rest: false,
            loading: false,
            warm_tick: false,
            loaded: false,
            sway: Default::default(),
            probe_bakes: Default::default(),
            texts: Vec::new(),
            texts_tick: 0,
            capture_ms: 0.0,
            shot_camera: None,
            fx: crate::present::fx::FxState::default(),
            textures: Default::default(),
            texture_arrays: Vec::new(),
            videos: Vec::new(),
            video_bundles: BTreeMap::new(),
            shader_bundles: BTreeMap::new(),
            released_shaders: std::collections::BTreeSet::new(),
            video_player: None,
            video_stalled: false,
            camera: None,
            settings: None,
            draw: DrawLayouts::default(),
            options,
            viewport: None,
            preview: None,
            cover: None,
            color_filter: None,
            ui_icons: Default::default(),
            ui_faces: Default::default(),
            text_strikes: Default::default(),
            text_layout: Default::default(),
            text_cache: Default::default(),
            ui: None,
            notes: Vec::new(),
            waiting_groups: Default::default(),
            opening: Default::default(),
            glyphs_judged: Default::default(),
            vfx_drawn: 0,
            vfx_dropped: 0,
            vfx_thinned: 0,
            #[cfg(not(feature = "publish"))]
            vfx_limits: Vec::new(),
            #[cfg(not(feature = "publish"))]
            vfx_layers: Vec::new(),
            #[cfg(not(feature = "publish"))]
            inspector: None,
            feel: Default::default(),
            camera_presentation: crate::present::camera_presentation::CameraPresentation::shared(),
            atmo: Default::default(),
            effects: Default::default(),
            pixel: Default::default(),
            env: Default::default(),
            terrain: Default::default(),
            hierarchy: Hierarchy::default(),
            zero: Vec3::ZERO,
            geo: Default::default(),
            ids: Default::default(),
            #[cfg(not(feature = "publish"))]
            drawn_frame: None,
            #[cfg(not(feature = "publish"))]
            cull_ids: Default::default(),
            views: Default::default(),
            baked: Default::default(),
            hlod: Default::default(),
            review: None,
            art: Default::default(),
            ui_draw: Default::default(),
            interp: Default::default(),
            display: Default::default(),
            decoded: Default::default(),
            particle_history: IdMap::new(),
            sweeps: Default::default(),
            thrown: Default::default(),
            fills: Vec::new(),
            checkpoints: Default::default(),
            worn_named: Default::default(),
            touched_list: 0,
            touched: Vec::new(),
            touched_scratch: Vec::new(),
            spare_scene: None,
            pending_frame: None,
            last_completed: None,
            last_error: None,
            deferred_params: Vec::new(),
            deferred_materials: Vec::new(),
            deferred_meshes: BTreeMap::new(),
            deferred_text_entry: None,
            deferred_cursor: None,
        }
    }

    /// Collects post-render timings, stats, probe bakes, cover limits, and
    /// loading steps from `self.backend` after a frame finishes rendering.
    pub(crate) fn apply_rendered_frame(&mut self, pending: PendingFrame) -> CompletedFrame {
        let mut passes = Vec::new();
        let mut gpu = Vec::new();
        let mut frame = og_render::FrameStats::default();
        #[cfg(not(feature = "publish"))]
        let mut cull_asked = None;
        if let Some(b) = self.backend.as_mut() {
            self.probe_bakes
                .captured(&**b, &self.scene, &mut self.notes);
            #[cfg(not(feature = "publish"))]
            {
                cull_asked = b.cull_asked();
            }
            passes = b.pass_timings();
            gpu = b.gpu_timings(false);
            frame = b.frame_stats();
            if crate::author::perf::sample(pending.engine_id, &frame) {
                // The frame is already excluded from timings. Read its own
                // counts now, not the previous sample's lagged triangles.
                b.read_counts();
                frame = b.frame_stats();
            }
            // The og.GroundCover the renderer's bounds left out of
            // something: a warning and the entity's probe (`scatterIssue`).
            for limit in b.cover_limits() {
                let e = match limit.cover {
                    og_render::CoverRef::Blades(i) => self.ids.grass.get(i).copied(),
                    og_render::CoverRef::Copies(id) => Some(id),
                };
                let Some(e) = e else { continue };
                self.notes
                    .push(format!("og.GroundCover on entity {e}: {}", limit.what));
                self.terrain.scatter_issues.entry(e).or_insert(limit.what);
            }
            self.display.surface_wait_ms = f64::from(frame.present_wait_us) / 1000.0;
            // The decoded models' pairs were started by this frame, and
            // stay asked for until a frame finds their pipelines made: a
            // scene loaded ahead is prepared once the list is empty
            // (world/assets/closure.rs `prepared`).
            if !frame.compiling_ahead {
                self.scene.objects.prepare.clear();
            }
            let stages = b.stage_timings();
            crate::author::perf::stages(pending.engine_id, stages);
            crate::author::trace::stages(pending.engine_id, pending.tick, stages);
            // The fades held for pipelines this frame made ahead.
            self.reveal.drawn(frame.compiling_ahead);
            crate::author::perf::held(pending.engine_id, frame.compiling_ahead, self.reveal.held());
            #[cfg(not(feature = "publish"))]
            {
                self.drawn_frame = Some(frame.frame);
            }
        }
        // A frame whose cull record answers on a later call keeps the
        // owners of its drawables until then (describe.rs).
        #[cfg(not(feature = "publish"))]
        if cull_asked.is_some_and(|f| Some(f) == self.drawn_frame) {
            crate::author::describe::keep_drawn(self);
        }
        crate::present::loading::compile_step(self);
        let notes = std::mem::take(&mut self.notes);
        let waiting_groups = std::mem::take(&mut self.waiting_groups);
        self.opening.drawn(&waiting_groups);
        let warm_tick = std::mem::take(&mut self.warm_tick);
        let finished_ms = crate::author::probe::now_ms();
        CompletedFrame {
            tick: pending.tick,
            interval_ms: pending.interval_ms,
            began: pending.began,
            finished_ms,
            t0: pending.t0,
            render_ms: finished_ms - pending.t0,
            passes,
            gpu,
            frame,
            notes,
            waiting_groups,
            warm_tick,
        }
    }

    /// Joins an in-flight pipelined render, restoring `self.scene` (preserving
    /// its retained `scene.id()`), flushing deferred `text_entry`/`cursor`
    /// updates, and recording `last_completed` or `last_error`.
    pub(crate) fn finish_in_flight(&mut self) {
        let pending = self.pending_frame.take();
        let finished = self.backend.as_mut().map(|b| {
            let (returned, res) = b.finish_render();
            if let Some((target, copy)) = self.deferred_text_entry.take() {
                b.text_entry(&target, copy.as_deref());
            }
            if let Some(shape) = self.deferred_cursor.take() {
                b.cursor(&shape);
            }
            (returned, res)
        });
        if let Some((returned, res)) = finished {
            self.spare_scene = Some(std::mem::replace(&mut self.scene, returned));
            self.decoded.install_queued(&mut self.scene);
            match res {
                Ok(()) => {
                    if let Some(pending) = pending {
                        self.last_completed = Some(self.apply_rendered_frame(pending));
                    }
                }
                Err(e) => {
                    self.last_error = Some(e);
                }
            }
            // A shader cannot be replaced or its handle released without
            // taking a normal borrow first. Even a failed draw returns the
            // scene and must keep the next tick's writes.
            for (index, material) in self.deferred_materials.drain(..) {
                let h = self.scene.add_standard_material(material);
                let number = (index >= crate::world::assets::TICKS).then_some(index);
                let placed = self.materials.put(number, h);
                debug_assert_eq!(placed, index);
            }
            for update in self.deferred_params.drain(..) {
                let applied = match update {
                    ParamUpdate::Material(h, name, value) => {
                        self.scene.set_shader_param(h, &name, &value)
                    }
                    ParamUpdate::Post(h, name, value) => {
                        self.scene.set_post_param(h, &name, &value)
                    }
                };
                debug_assert!(applied);
            }
            for (handle, mesh) in std::mem::take(&mut self.deferred_meshes).into_values() {
                let applied = self.scene.set_mesh(handle, mesh);
                debug_assert!(applied);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    };

    struct MockPipelinedBackend {
        in_flight_scene: Option<RenderScene>,
        fail_next: bool,
        finished_count: Arc<AtomicUsize>,
        text_calls: Arc<AtomicUsize>,
        cursor_calls: Arc<AtomicUsize>,
        dropped_while_in_flight: Arc<AtomicBool>,
        frame_counter: u64,
    }

    impl MockPipelinedBackend {
        fn new(
            finished_count: Arc<AtomicUsize>,
            text_calls: Arc<AtomicUsize>,
            cursor_calls: Arc<AtomicUsize>,
            dropped_while_in_flight: Arc<AtomicBool>,
        ) -> Self {
            Self {
                in_flight_scene: None,
                fail_next: false,
                finished_count,
                text_calls,
                cursor_calls,
                dropped_while_in_flight,
                frame_counter: 0,
            }
        }
    }

    impl Drop for MockPipelinedBackend {
        fn drop(&mut self) {
            if self.in_flight_scene.is_some() {
                self.dropped_while_in_flight.store(true, Ordering::SeqCst);
            }
        }
    }

    impl RenderBackend for MockPipelinedBackend {
        fn submitted_frame(&self) -> Option<og_render::SubmittedFrame<'_>> {
            Some(og_render::SubmittedFrame {
                scene: self.in_flight_scene.as_ref()?,
                size: self.size(),
                wide_gamut: true,
                hdr: false,
            })
        }
        fn tier(&self) -> String {
            "mock".into()
        }
        fn size(&self) -> (u32, u32) {
            (64, 64)
        }
        fn texture_formats(&self) -> Option<og_render::TextureFormats> {
            let any = og_render::TextureFormat::Rgba8;
            Some(og_render::TextureFormats {
                color: any,
                color_opaque: any,
                normal: any,
                data: any,
                single: any,
                supported: vec![any],
            })
        }
        fn render(&mut self, _scene: &RenderScene) -> Result<(), String> {
            self.frame_counter += 1;
            Ok(())
        }
        fn capture(
            &mut self,
            _scene: &RenderScene,
            _width: u32,
            _height: u32,
        ) -> Option<og_render::RgbaImage> {
            None
        }
        fn supports_pipelined(&self) -> bool {
            true
        }
        fn start_render(
            &mut self,
            scene: RenderScene,
        ) -> Result<Option<RenderScene>, Box<(RenderScene, String)>> {
            self.in_flight_scene = Some(scene);
            Ok(None)
        }
        fn finish_render(&mut self) -> (RenderScene, Result<(), String>) {
            let scene = self.in_flight_scene.take().expect("in-flight scene");
            self.finished_count.fetch_add(1, Ordering::SeqCst);
            if self.fail_next {
                self.fail_next = false;
                (scene, Err("mock worker failure".into()))
            } else {
                self.frame_counter += 1;
                (scene, Ok(()))
            }
        }
        fn frame_stats(&self) -> og_render::FrameStats {
            og_render::FrameStats {
                frame: self.frame_counter,
                ..Default::default()
            }
        }
        fn text_entry(&mut self, _target: &Value, _copy: Option<&str>) {
            self.text_calls.fetch_add(1, Ordering::SeqCst);
        }
        fn cursor(&mut self, _shape: &crate::host::ui_cursor::CursorShape) {
            self.cursor_calls.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn dispatch_in_flight(cell: &RenderCell, tick: u64) {
        {
            let mut rs = cell.borrow_mut();
            let spare = rs.spare_scene.take().unwrap_or_default();
            let scene = std::mem::replace(&mut rs.scene, spare);
            let b = rs.backend.as_mut().expect("backend");
            let started = b.start_render(scene).expect("start_render");
            assert!(started.is_none());
            rs.pending_frame = Some(PendingFrame {
                tick,
                interval_ms: Some(16.6),
                began: 0.0,
                t0: 1.0,
                engine_id: 1,
            });
        }
        cell.mark_in_flight();
    }

    #[test]
    fn standard_materials_wait_for_the_scene_without_joining_the_worker() {
        struct Make;
        impl crate::Hooks for Make {
            fn dispatch(&self, call: &crate::Dispatch) -> Result<Value, String> {
                if call.id == 71 {
                    let desc = crate::wire::encode_value(&crate::wire::WireValue::from(
                        serde_json::json!({"roughness":0.25}),
                    ));
                    let handle = crate::og_render_standard_material(call.engine, Some(&desc))?;
                    assert_eq!(
                        handle,
                        crate::world::assets::handle(crate::world::assets::TICKS)
                    );
                }
                Ok(Value::Null)
            }
        }
        crate::set_hooks(std::rc::Rc::new(Make));
        crate::og_host_begin_bundle();
        let empty = crate::wire::encode_value(&crate::wire::WireValue::from(serde_json::json!({})));
        let system = crate::og_system_define_system("Paint".into(), &empty, 71);
        let game = crate::wire::encode_value(&crate::wire::WireValue::from(
            serde_json::json!({"systems":[system]}),
        ));
        let id = crate::og_engine_create(crate::og_game_game(Some(&game)), &empty).unwrap();
        let eng = crate::engine::engine(id).unwrap();
        let joins = Arc::new(AtomicUsize::new(0));
        eng.render.borrow_mut().backend = Some(Box::new(MockPipelinedBackend::new(
            joins.clone(),
            Default::default(),
            Default::default(),
            Default::default(),
        )));
        let first = crate::og_present_frame(id, 1000.0);
        assert!(first.ok && eng.render.is_in_flight());
        let a = crate::og_render_standard_material(id, Some(&empty)).unwrap();
        assert!(crate::og_engine_advance(id, 1).ok);
        let b = crate::og_render_standard_material(id, Some(&empty)).unwrap();
        assert_ne!(a, b);
        assert_eq!(joins.load(Ordering::SeqCst), 0);
        dispatch_in_flight(&eng.render, 1);
        {
            let rs = eng.render.borrow_detached();
            let scene = rs.submitted_frame().unwrap().scene;
            let paint = rs.materials[crate::world::assets::TICKS];
            assert_eq!(scene.standard_material(paint).unwrap().roughness, 0.25);
        }
        // Replay the same asset number, as restoring the count block does.
        eng.modules.numbers.store(0, Ordering::Relaxed);
        assert!(crate::og_engine_advance(id, 1).ok);
        assert_eq!(joins.load(Ordering::SeqCst), 1);
        for h in [a, b] {
            crate::og_render_destroy_material(id, h as f64).unwrap();
        }
        drop(eng);
        crate::og_engine_destroy(id);
    }

    #[test]
    fn pipeline_warmup_keeps_loading_busy_without_resetting_the_meter() {
        crate::og_host_begin_bundle();
        let empty = crate::wire::encode_value(&crate::wire::WireValue::from(serde_json::json!({})));
        let id = crate::og_engine_create(crate::og_game_game(Some(&empty)), &empty).unwrap();
        let eng = crate::engine::engine(id).unwrap();
        eng.render.borrow_mut().backend = Some(Box::new(MockPipelinedBackend::new(
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
        )));
        crate::og_render_compile(id);
        assert!(!crate::og_loading_idle(id));
        crate::engine::extract_frame(&eng, &eng.world_ref().unwrap(), None, true).unwrap();
        assert!(!eng.render.borrow().scene.frame.loading);
        drop(eng);
        crate::og_engine_destroy(id);
    }

    #[test]
    fn presenting_a_cursor_keeps_the_frame_in_flight() {
        crate::og_host_begin_bundle();
        let empty = crate::wire::encode_value(&crate::wire::WireValue::from(serde_json::json!({})));
        let id = crate::og_engine_create(crate::og_game_game(Some(&empty)), &empty).unwrap();
        let eng = crate::engine::engine(id).unwrap();
        let joins = Arc::new(AtomicUsize::new(0));
        let texts = Arc::new(AtomicUsize::new(0));
        let cursors = Arc::new(AtomicUsize::new(0));
        {
            let mut rs = eng.render.borrow_mut();
            rs.display.kind = crate::FrameKind::Display;
            rs.backend = Some(Box::new(MockPipelinedBackend::new(
                joins.clone(),
                texts.clone(),
                cursors.clone(),
                Default::default(),
            )));
        }
        let answer = crate::og_present_frame(id, 1000.0);
        assert!(answer.ok, "{:?}", answer.reason);
        assert_eq!(answer.drawn, Some(true));
        assert!(eng.render.is_in_flight());
        assert_eq!(crate::host::ui_cursor::shape(&eng).keyword, "default");
        assert!(crate::bind::video::wanted_chunks(&eng).is_empty());
        {
            let world = eng.world_ref().unwrap();
            crate::present::presentation::before_tick(&eng, &world);
        }
        assert!(eng.render.is_in_flight());
        assert_eq!(joins.load(Ordering::SeqCst), 0);
        assert_eq!(texts.load(Ordering::SeqCst), 0);
        assert_eq!(cursors.load(Ordering::SeqCst), 0);
        eng.render.flush();
        assert_eq!(joins.load(Ordering::SeqCst), 1);
        assert_eq!(texts.load(Ordering::SeqCst), 1);
        assert_eq!(cursors.load(Ordering::SeqCst), 1);
        drop(eng);
        crate::og_engine_destroy(id);
    }

    #[test]
    fn pipelined_terrain_tick_keeps_the_previous_frame_in_flight() {
        crate::og_host_begin_bundle();
        let input = |v| crate::wire::encode_value(&crate::wire::WireValue::from(v));
        let empty = input(serde_json::json!({}));
        let id = crate::og_engine_create(crate::og_game_game(Some(&empty)), &empty).unwrap();
        let eng = crate::engine::engine(id).unwrap();
        let terrain = input(serde_json::json!({
            "size": { "x": 8, "y": 8 }, "columns": 5, "rows": 5, "heights": vec![0.0; 25],
        }));
        let data = crate::og_terrain_create(id, Some(&terrain)).unwrap().data;
        eng.render.borrow_mut().backend = Some(Box::new(MockPipelinedBackend::new(
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
        )));
        let first = crate::og_present_frame(id, 1000.0);
        assert!(first.ok && eng.render.is_in_flight());
        let answer = crate::og_engine_advance(id, 1);
        assert!(answer.ok, "{:?}", answer.reason);
        assert_eq!(answer.value, first.tick.map(|t| t + 1.0));
        assert!(eng.render.is_in_flight());
        crate::og_terrain_destroy(id, data as f64).unwrap();
        assert!(!eng.render.is_in_flight());
        drop(eng);
        crate::og_engine_destroy(id);
    }

    #[test]
    fn pipelined_vfx_reads_bound_arrays_and_waits_to_rebind() {
        use crate::bind::vfx::{Link, Loaded};
        use og_bundle::vfx::{Vfx, VfxElement, VfxKind};
        use serde_json::json;

        crate::og_host_begin_bundle();
        let input = |v| crate::wire::encode_value(&crate::wire::WireValue::from(v));
        let empty = input(json!({}));
        let id = crate::og_engine_create(crate::og_game_game(Some(&empty)), &empty).unwrap();
        let eng = crate::engine::engine(id).unwrap();
        let array = og_render::TextureArrayHandle::from_slot(1).unwrap();
        let emitter = {
            let mut rs = eng.render.borrow_mut();
            rs.backend = Some(Box::new(MockPipelinedBackend::new(
                Default::default(),
                Default::default(),
                Default::default(),
                Default::default(),
            )));
            rs.effects.vfx = Some(eng.modules.vfx.0.clone());
            rs.scene.frame.quality.max_vfx_particles = 64;
            let h = rs.scene.add_emitter(og_render::ParticleEmitter {
                max_particles: 256,
                array: Some(array),
                ..Default::default()
            });
            rs.fx.emitters.push(h);
            rs.fx.emitter_arrays.insert(0, 0);
            rs.texture_arrays.push(crate::world::assets::LoadedArray {
                id: "sparks".into(),
                bundle: None,
                handle: Some(array),
                layers: 1,
                size: (1, 1),
            });
            h
        };
        og_core::lock(&eng.modules.vfx.0).push(Arc::new(Loaded {
            id: "effect".into(),
            bundle: None,
            has_emitters: true,
            has_sim_elements: true,
            links: vec![Link::Emitter(0, emitter)],
            contacts: vec![None],
            lives: vec![1.5],
            vfx: Vfx {
                duration: 1.0,
                looping: false,
                sustain: None,
                events: vec![],
                params: vec![],
                elements: vec![VfxElement {
                    muted: false,
                    at: 0.0,
                    life: 1.0,
                    offset: Default::default(),
                    rotate: Default::default(),
                    velocity: Default::default(),
                    acceleration: Default::default(),
                    when: None,
                    amount: None,
                    stretch: None,
                    color_source: None,
                    kind: VfxKind::Emitter {
                        id: "sparks".into(),
                        seed: 1,
                        brightness: og_render::EffectValue::Constant(1.0),
                    },
                }],
            },
        }));
        let asset = crate::og_load_vfx(id, "effect".into()).unwrap();
        crate::og_vfx_spawn(id, Some(&input(json!({"asset": asset})))).unwrap();
        let tick = || crate::present::presentation::before_tick(&eng, &eng.world_ref().unwrap());
        tick();
        let reference = eng.render.borrow().particle_history.clone();
        assert_eq!(reference.len(), 1);
        assert_eq!(
            reference
                .values()
                .next()
                .unwrap()
                .ticks()
                .last()
                .unwrap()
                .emission,
            0.25
        );
        for handle in [
            Some(array),
            og_render::TextureArrayHandle::from_slot(2),
            None,
        ] {
            {
                let mut rs = eng.render.borrow_mut();
                rs.particle_history.clear();
                rs.texture_arrays[0].handle = handle;
            }
            dispatch_in_flight(&eng.render, 0);
            tick();
            assert_eq!(eng.render.is_in_flight(), handle == Some(array));
            let rs = eng.render.borrow();
            if handle.is_some() {
                assert_eq!(rs.scene.emitter(emitter).unwrap().array, handle);
                assert_eq!(rs.particle_history, reference);
            } else {
                assert!(rs.particle_history.is_empty());
            }
        }
        drop(eng);
        crate::og_engine_destroy(id);
    }

    #[test]
    fn a_completed_frame_does_not_count_the_next_frames_ticks() {
        use crate::author::perf;
        crate::og_host_begin_bundle();
        let empty = crate::wire::encode_value(&crate::wire::WireValue::from(serde_json::json!({})));
        let id = crate::og_engine_create(crate::og_game_game(Some(&empty)), &empty).unwrap();
        let eng = crate::engine::engine(id).unwrap();
        eng.render.borrow_mut().backend = Some(Box::new(MockPipelinedBackend::new(
            Default::default(),
            Default::default(),
            Default::default(),
            Default::default(),
        )));
        perf::set(id, true, false);
        let first = crate::og_present_frame(id, 1000.0);
        let second = crate::og_present_frame(id, 1050.0);
        assert!(first.ok && second.ok && second.ticks > first.ticks);
        assert!(eng.render.is_in_flight());
        let report = perf::report(id, &Default::default()).json.unwrap();
        perf::set(id, false, false);
        drop(eng);
        crate::og_engine_destroy(id);
        assert_eq!(report.frames, 1);
        assert_eq!(report.ticks, f64::from(first.ticks.unwrap_or_default()));
    }

    #[test]
    fn tick_inputs_and_uniforms_preserve_the_submitted_frame() {
        use crate::world::assets::handle;
        crate::og_host_begin_bundle();
        let input = |v| crate::wire::encode_value(&crate::wire::WireValue::from(v));
        let empty = input(serde_json::json!({}));
        let id = crate::og_engine_create(crate::og_game_game(Some(&empty)), &empty).unwrap();
        let eng = crate::engine::engine(id).unwrap();
        let cell = &eng.render;
        let joins = Arc::new(AtomicUsize::new(0));
        let (material, post, m, p) = {
            let mut rs = cell.borrow_mut();
            rs.backend = Some(Box::new(MockPipelinedBackend::new(
                joins.clone(),
                Default::default(),
                Default::default(),
                Default::default(),
            )));
            let param = og_render::ShaderParam {
                name: "weight".into(),
                kind: og_render::ParamKind::Float,
                default: [0.; 4],
            };
            let mat = rs.scene.add_standard_material(Default::default());
            let shader = rs.scene.add_shader(og_render::MaterialShader {
                name: "tint".into(),
                code: String::new(),
                params: vec![param.clone()],
                mode: Default::default(),
            });
            assert!(rs.scene.set_material_shader(mat, Some(shader)));
            let post = rs.scene.add_post(og_render::PostShader {
                name: "fog".into(),
                code: String::new(),
                params: vec![param],
            });
            let m = handle(rs.materials.put(None, mat)) as f64;
            let p = handle(rs.views.posts.len()) as f64;
            rs.views.posts.push(post);
            (mat, post, m, p)
        };
        // The UI pack is normally resident before the first play tick.
        // This empty patch reads the submitted material table.
        let mut ui = crate::present::ui::Ui::new();
        ui.draws = true;
        cell.borrow_mut().ui = Some(Box::new(ui));
        crate::present::ui::pack_images(id);
        dispatch_in_flight(cell, 10);
        let a = input(serde_json::json!([0.25, 0.75]));
        let b = input(serde_json::json!([0.5]));
        crate::og_render_set_shader_param(id, m, "weight".into(), &a).unwrap();
        crate::og_render_set_post_param(id, p, "weight".into(), &a).unwrap();
        assert!(crate::og_render_set_shader_param(id, m, "absent".into(), &b).is_err());
        assert!(crate::og_render_set_post_param(id, p, "absent".into(), &b).is_err());
        crate::og_render_set_shader_param(id, m, "weight".into(), &b).unwrap();
        {
            let rs = cell.borrow_detached();
            let scene = rs.submitted_frame().unwrap().scene;
            assert_eq!(scene.material_shader(material).unwrap().1[0], [0.; 4]);
            assert_eq!(scene.look.post_params[post.index()][0], [0.; 4]);
        }
        assert!(crate::bind::modules::viewport_of(id).wide_gamut);
        crate::present::ui::apply_command_slice(&eng, &[4, 0, 0, 0, 0, 0, 0, 0]).unwrap();
        assert_eq!(joins.load(Ordering::SeqCst), 0);
        {
            let rs = cell.borrow();
            assert_eq!(
                rs.scene.material_shader(material).unwrap().1[0],
                [0.5, 0., 0., 0.]
            );
            assert_eq!(
                rs.scene.look.post_params[post.index()][0],
                [0.25, 0., 0., 0.]
            );
            assert!(rs.deferred_params.is_empty());
        }
        assert_eq!(joins.load(Ordering::SeqCst), 1);
        drop(eng);
        crate::og_engine_destroy(id);
    }

    /// A geometry rewritten while a frame is drawn: that frame keeps the mesh
    /// it was given, a tick reads the new one, and the next frame takes it.
    #[test]
    fn a_rewritten_geometry_leaves_the_frame_in_flight_and_is_read_at_once() {
        use crate::present::geometry::{Sightline, mesh_bounds};
        use og_api::wire::{self, BufferGeometryDesc};
        // A square across the z axis, its middle `x` aside.
        let square = |x: f32, dynamic| {
            wire::encode_value(&BufferGeometryDesc {
                positions: vec![
                    x - 1.,
                    -1.,
                    -5.,
                    x + 1.,
                    -1.,
                    -5.,
                    x + 1.,
                    1.,
                    -5.,
                    x - 1.,
                    1.,
                    -5.,
                ],
                indices: Some(vec![0, 1, 2, 0, 2, 3]),
                dynamic,
                ..Default::default()
            })
        };
        crate::og_host_begin_bundle();
        let empty = crate::wire::encode_value(&crate::wire::WireValue::from(serde_json::json!({})));
        let id = crate::og_engine_create(crate::og_game_game(Some(&empty)), &empty).unwrap();
        let eng = crate::engine::engine(id).unwrap();
        let cell = &eng.render;
        let joins = Arc::new(AtomicUsize::new(0));
        cell.borrow_mut().backend = Some(Box::new(MockPipelinedBackend::new(
            joins.clone(),
            Default::default(),
            Default::default(),
            Default::default(),
        )));
        let made = |dynamic| {
            crate::og_render_buffer_geometry(id, Some(square(100., dynamic))).unwrap() as f64
        };
        let (moving, fixed) = (made(true), made(false));
        let index = crate::world::assets::index_of(moving).unwrap();
        let mesh = cell.borrow().geometries[index];
        // Where a tick finds the square, and whether it stands in a sight
        // down the axis.
        let found = || {
            let rs = &mut *cell.try_borrow_inputs().unwrap();
            let meshes = TickMeshes {
                scene: inputs(&rs.scene, &rs.backend, &rs.pending_frame),
                next: &rs.deferred_meshes,
            };
            let sight = Sightline::new(Vec3::ZERO, Vec3::NEG_Z * 10.).unwrap();
            let hit = sight.hits(&mut rs.geo, meshes, mesh, Mat4::IDENTITY);
            (meshes.mesh(mesh).unwrap().vertices[0].position[0], hit)
        };
        let update = |to, x| crate::og_render_update_geometry(id, to, Some(square(x, true)));
        let drawn = |scene: &RenderScene| scene.mesh(mesh).unwrap().vertices[0].position[0];
        assert_eq!(found(), (99., false));
        // More than one tick may write it beside one frame.
        dispatch_in_flight(cell, 10);
        for (x, hit) in [(0., true), (50., false), (0.5, true)] {
            update(moving, x).unwrap();
            assert_eq!(found(), (x - 1., hit));
        }
        assert!(update(fixed, 0.).unwrap_err().contains("is static"));
        assert!(update(fixed + 1., 0.).unwrap_err().contains("is not alive"));
        assert_eq!(
            drawn(cell.borrow_detached().submitted_frame().unwrap().scene),
            99.
        );
        assert_eq!(joins.load(Ordering::SeqCst), 0);
        {
            let rs = &mut *cell.borrow_mut();
            assert_eq!(drawn(&rs.scene), -0.5);
            assert!(rs.deferred_meshes.is_empty());
            assert_eq!(mesh_bounds(rs, mesh).unwrap().0.x, -0.5);
        }
        assert_eq!(joins.load(Ordering::SeqCst), 1);
        // With no frame being drawn it goes straight to the scene.
        update(moving, 3.).unwrap();
        assert_eq!(drawn(&cell.borrow().scene), 2.);
        assert_eq!(found(), (2., false));
        drop(eng);
        crate::og_engine_destroy(id);
    }

    /// The UI's boxes, states and paint at the end of each of a few ticks, a
    /// pointer and a key coming in before each, and the frames joined on the
    /// way: with a frame in flight all along, or none.
    fn ui_ticks(drawing: bool) -> (Vec<String>, usize) {
        use og_api::wire::{self, UiHostTag, UiOp};
        let input = |v| crate::wire::encode_value(&crate::wire::WireValue::from(v));
        crate::og_host_begin_bundle();
        let empty = input(serde_json::json!({}));
        let id = crate::og_engine_create(crate::og_game_game(Some(&empty)), &empty).unwrap();
        let eng = crate::engine::engine(id).unwrap();
        let cell = &eng.render;
        let joins = Arc::new(AtomicUsize::new(0));
        let texture = {
            let mut rs = cell.borrow_mut();
            rs.backend = Some(Box::new(MockPipelinedBackend::new(
                joins.clone(),
                Default::default(),
                Default::default(),
                Default::default(),
            )));
            let old = rs.scene.add_texture(crate::world::stream::placeholder());
            assert!(rs.scene.remove_texture(old));
            drop(rs);
            // Mount the pack's materials before submission. The picture
            // arrives later, while the previous frame is still drawing.
            let mount = wire::encode_value(&wire::UiPatch::default());
            crate::present::ui::og_engine_ui_patch(id, &mount);
            assert!(crate::og_engine_advance(id, 1).ok);
            if drawing {
                dispatch_in_flight(cell, 1);
            }
            let mut rs = cell.try_borrow_inputs().unwrap();
            let data = og_render::TextureSource::Rgba(og_render::TextureData {
                width: 8,
                height: 8,
                rgba: [19, 42, 83, 255].repeat(8 * 8),
                ..crate::world::stream::placeholder()
            });
            let tex = rs.register_image(
                "icon".into(),
                None,
                (data, false, og_render::UiOrientation::UPRIGHT, false),
            );
            assert_ne!(tex, old);
            crate::world::assets::handle(rs.textures.put(None, tex))
        };
        let desc = input(serde_json::json!({ "map": texture }));
        let material = crate::og_render_standard_material(id, Some(&desc)).unwrap();
        let index = crate::world::assets::index_of(material as f64).unwrap();
        let mut ops = Vec::new();
        // An image fitted by its texture's size, and a button under the pointer.
        for (id, tag, class, props) in [
            (
                1,
                UiHostTag::Image,
                "absolute left-0 top-0 object-contain w-[40px] h-[20px]",
                vec![("src", texture.to_string())],
            ),
            (
                2,
                UiHostTag::View,
                "absolute left-0 top-0 w-[30px] h-[30px]",
                vec![("role", "button".into()), ("tabIndex", "0".into())],
            ),
        ] {
            ops.push(UiOp::Create(wire::UiCreateOp { id, tag }));
            let text = class.into();
            ops.push(UiOp::SetClass(wire::UiTextOp { id, text }));
            ops.extend(props.into_iter().map(|(name, value)| {
                let name = name.into();
                UiOp::SetProp(wire::UiPropOp { id, name, value })
            }));
            ops.push(UiOp::Insert(wire::UiInsertOp {
                parent: 0,
                child: id,
                before: u32::MAX,
            }));
        }
        let patch = wire::encode_value(&wire::UiPatch {
            ops,
            ..Default::default()
        });
        let reply = crate::present::ui::og_engine_ui_patch(id, &patch);
        let reply: wire::UiPatchReply = wire::decode(Some(&reply), "reply").unwrap();
        assert!(reply.refusal.is_empty(), "{}", reply.refusal);
        assert!(crate::og_engine_advance(id, 1).ok);
        let mut ticks = Vec::new();
        for (pointer, key) in [("move", "down"), ("down", "up"), ("up", "down")] {
            for event in [
                serde_json::json!({ "kind": "pointer", "action": pointer, "x": 9, "y": 9, "button": "left" }),
                serde_json::json!({ "kind": "key", "key": "Tab", "action": key }),
            ] {
                assert!(crate::og_runtime_probe_input(id, &input(event)));
            }
            assert!(crate::og_engine_advance(id, 1).ok);
            let rs = cell.borrow_detached();
            let ui = rs.ui.as_ref().unwrap();
            ticks.push(format!("{:?} {:?}", ui.elements(), ui.paint.quads));
        }
        assert_eq!(cell.is_in_flight(), drawing);
        let joined = joins.load(Ordering::SeqCst);
        {
            let rs = cell.borrow();
            assert_eq!(rs.scene.texture_size(rs.textures[0]), Some((8, 8)));
            let maps = rs.scene.material_textures(rs.materials[index]);
            assert_eq!(maps, [rs.textures[0]]);
            assert_eq!(
                rs.scene.texture(maps[0]).unwrap().rgba,
                [19, 42, 83, 255].repeat(8 * 8)
            );
        }
        drop(eng);
        crate::og_engine_destroy(id);
        (ticks, joined)
    }

    #[test]
    fn input_and_the_ui_of_a_tick_leave_the_frame_in_flight_and_come_out_the_same() {
        let (alone, _) = ui_ticks(false);
        let (beside, joined) = ui_ticks(true);
        assert_eq!(joined, 0);
        assert_eq!(beside, alone);
        assert_ne!(alone[0], alone[1], "the press shows");
    }

    #[test]
    fn queued_sprites_and_ribbons_do_not_join_the_render_worker() {
        fn input(v: Value) -> Vec<u8> {
            crate::wire::encode_value(&crate::wire::WireValue::from(v))
        }
        crate::og_host_begin_bundle();
        let desc = input(serde_json::json!({}));
        let id = crate::og_engine_create(crate::og_game_game(Some(&desc)), &desc).unwrap();
        let eng = crate::engine::engine(id).unwrap();
        let cell = &eng.render;
        let finished = Arc::new(AtomicUsize::new(0));
        cell.borrow_mut().backend = Some(Box::new(MockPipelinedBackend::new(
            finished.clone(),
            Default::default(),
            Default::default(),
            Default::default(),
        )));
        let texture = {
            let mut rs = cell.borrow_mut();
            let tex = rs.scene.add_texture(og_render::TextureData {
                width: 8,
                height: 8,
                rgba: vec![255; 8 * 8 * 4],
                ..crate::world::stream::placeholder()
            });
            crate::world::assets::handle(rs.textures.put(None, tex))
        };
        dispatch_in_flight(cell, 10);
        let textured = input(serde_json::json!({ "texture": texture }));
        crate::og_render_sprite(id, Some(&textured)).unwrap();
        let bad = input(serde_json::json!({ "texture": texture + 1 }));
        assert!(crate::og_render_sprite(id, Some(&bad)).is_err());
        crate::og_render_sprite(id, Some(&desc)).unwrap();
        let line = input(serde_json::json!({
            "texture": texture,
            "points": [
                { "position": { "x": 0, "y": 0, "z": 0 }, "width": 0.2 },
                { "position": { "x": 0, "y": 1, "z": 0 }, "width": 0.1 }
            ]
        }));
        crate::og_render_ribbon(id, Some(&line)).unwrap();
        assert!(cell.is_in_flight());
        assert_eq!(finished.load(Ordering::SeqCst), 0);
        // A standalone nine-slice needs the actual texture dimensions. Joining
        // restores the scene without overwriting the next tick's queues.
        let panel = input(serde_json::json!({
            "texture": texture, "width": 16, "height": 16, "slice": [1, 1, 1, 1]
        }));
        crate::og_render_sprite(id, Some(&panel)).unwrap();
        assert_eq!(finished.load(Ordering::SeqCst), 1);
        {
            let rs = cell.borrow();
            assert_eq!(rs.fx.sprites.len(), 2 + 9);
            assert_eq!(rs.fx.ribbons.len(), 1);
        }
        drop(eng);
        crate::og_engine_destroy(id);
    }

    #[test]
    fn render_cell_detached_overlap_auto_flush_and_scene_id_preservation() {
        let finished = Arc::new(AtomicUsize::new(0));
        let text_calls = Arc::new(AtomicUsize::new(0));
        let cursor_calls = Arc::new(AtomicUsize::new(0));
        let dropped_in_flight = Arc::new(AtomicBool::new(false));

        let mut rs = RenderState::new(Value::Null);
        let original_id = rs.scene.id();
        rs.backend = Some(Box::new(MockPipelinedBackend::new(
            finished.clone(),
            text_calls.clone(),
            cursor_calls.clone(),
            dropped_in_flight.clone(),
        )));
        let cell = RenderCell::new(rs);

        dispatch_in_flight(&cell, 10);
        assert!(cell.is_in_flight());
        assert_eq!(finished.load(Ordering::SeqCst), 0);

        // Detached borrows must not flush the worker.
        {
            let detached = cell.borrow_detached();
            assert_eq!(detached.engine, 0);
            assert_ne!(detached.scene.id(), original_id);
        }
        assert!(cell.is_in_flight());
        assert_eq!(finished.load(Ordering::SeqCst), 0);

        // Defer text_entry and cursor while in flight.
        {
            let mut detached = cell.borrow_mut_detached();
            detached.deferred_text_entry = Some((Value::Null, Some("hi".into())));
            detached.deferred_cursor = Some(crate::host::ui_cursor::CursorShape {
                keyword: "pointer",
                image: None,
            });
        }
        assert!(cell.is_in_flight());
        assert_eq!(text_calls.load(Ordering::SeqCst), 0);
        assert_eq!(cursor_calls.load(Ordering::SeqCst), 0);

        // Normal borrow auto-flushes, restores original scene.id(), applies deferred UI,
        // and records last_completed.
        {
            let rs = cell.borrow();
            assert!(!cell.is_in_flight());
            assert_eq!(finished.load(Ordering::SeqCst), 1);
            assert_eq!(rs.scene.id(), original_id);
            assert!(rs.spare_scene.is_some());
            assert_eq!(text_calls.load(Ordering::SeqCst), 1);
            assert_eq!(cursor_calls.load(Ordering::SeqCst), 1);
            let completed = rs.last_completed.as_ref().expect("last_completed");
            assert_eq!(completed.tick, 10);
            assert_eq!(completed.frame.frame, 1);
            assert!(rs.last_error.is_none());
        }

        // Error path preserves scene.id(), recycles spare_scene, and records last_error.
        {
            let mut rs = cell.borrow_mut();
            let mut failing = MockPipelinedBackend::new(
                finished.clone(),
                text_calls.clone(),
                cursor_calls.clone(),
                dropped_in_flight.clone(),
            );
            failing.fail_next = true;
            rs.backend = Some(Box::new(failing));
            rs.last_completed = None;
        }
        dispatch_in_flight(&cell, 11);
        {
            let rs = cell.borrow_mut();
            assert!(!cell.is_in_flight());
            assert_eq!(rs.scene.id(), original_id);
            assert!(rs.spare_scene.is_some());
            assert_eq!(rs.last_error.as_deref(), Some("mock worker failure"));
            assert!(rs.last_completed.is_none());
        }

        // Drop drains an in-flight render before dropping the backend.
        dispatch_in_flight(&cell, 12);
        assert!(cell.is_in_flight());
        drop(cell);
        assert_eq!(finished.load(Ordering::SeqCst), 3);
        assert!(!dropped_in_flight.load(Ordering::SeqCst));
    }

    #[test]
    fn each_part_turns_at_its_own_errors() {
        let m = RenderScene::new().add_mesh(og_render::MeshData::default());
        let lods = |parts: Vec<Vec<f32>>| {
            let parts = parts
                .into_iter()
                .map(|p| p.into_iter().map(|e| (m, e)).collect())
                .collect();
            ModelLods::new(
                parts,
                Vec::new(),
                (Vec3::ZERO, 1.0),
                Vec::new(),
                Vec::new(),
                None,
            )
        };
        // A trunk whose last level stands metres off beside a crown with
        // more and finer levels: the model has a level per error, each
        // part its own.
        let tree = lods(vec![vec![0.02, 4.0], vec![0.03, 0.06, 0.15, 0.3]]);
        assert_eq!(tree.errors(), [0.0, 0.02, 0.03, 0.06, 0.15, 0.3, 4.0]);
        assert_eq!(tree.part_errors(0), [0.0, 0.02, 4.0]);
        assert_eq!(tree.part_errors(1), [0.0, 0.03, 0.06, 0.15, 0.3]);
        // Errors within the hysteresis of each other are one level of the
        // model's, and still each part's own.
        let pair = lods(vec![vec![0.10], vec![0.11]]);
        assert_eq!(pair.errors(), [0.0, 0.11]);
        assert_eq!(pair.part_errors(0), [0.0, 0.10]);
        assert_eq!(pair.part_errors(1), [0.0, 0.11]);
        // The model has no more levels than a chain keeps, the coarsest
        // among them; the part keeps every one of its own, each counted at
        // least the one before it.
        let many = lods(vec![(1..=12).map(|k| (k % 6 + k) as f32).collect()]);
        assert_eq!(many.errors().len(), og_render::lod::MAX_LOD_LEVELS);
        assert_eq!(many.errors().last(), Some(&16.0));
        let own = many.part_errors(0);
        assert_eq!(own.len(), 13);
        assert!(own.windows(2).all(|w| w[0] <= w[1]));
    }
}
