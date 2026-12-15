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

/// Cached triangle mesh BVH payload per geometry handle.
pub(crate) type CachedTrimeshBvh = (
    MeshHandle,
    u64,
    std::sync::Arc<[glam::Vec3]>,
    std::sync::Arc<[[u32; 3]]>,
    std::sync::Arc<[og_core::bvh::BvhNode]>,
    std::sync::Arc<[u32]>,
);

/// The coarser levels a scattered mesh draws (`og_render::ScatterDraw::lods`).
pub(crate) type ScatterLods = [Option<(MeshHandle, f32)>; 2];

/// A model's levels of detail (`og-render`'s `lod.rs` picks one per
/// entity): per part, the meshes of its coarser levels with their fraction
/// of the full mesh's triangles, and the model's bounding sphere in its
/// own space.
#[derive(Clone, Debug)]
pub(crate) struct ModelLods {
    /// Per part, its coarser levels' meshes with their errors in the
    /// model's units (og-cook's `Lod::error`, the part's node scale in).
    pub parts: Vec<Vec<(MeshHandle, f32)>>,
    /// Per part and coarse level, the reparameterised surface, if any.
    pub materials: Vec<Vec<Option<MaterialHandle>>>,
    pub center: Vec3,
    pub radius: f32,
    /// Raw primitive meshes paired with their placed, model-space scatter
    /// mesh and that mesh's coarser levels with their errors, placed alike:
    /// og.GroundCover's, so 3D only.
    pub scatter_meshes: Vec<(MeshHandle, MeshHandle, ScatterLods)>,
    /// The model's impostor and its error: the level after the parts'
    /// coarsest (`og_render::Impostor`).
    pub impostor: Option<(og_render::Impostor, f32)>,
}

impl ModelLods {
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

    /// The model's error per level, level 0 first (0): the largest of its
    /// parts' at that level, a part with fewer levels standing at its
    /// coarsest; then its impostor's, when it has one. The impostor
    /// replaces the mesh levels whose error is no smaller than its own
    /// (it is the finer picture and the cheaper draw), so a model whose
    /// coarse levels simplify badly (a palm's fronds, metres off) still
    /// reaches its impostor rather than having its texel's error raised
    /// to theirs by `lod::select`.
    pub fn errors(&self) -> Vec<f32> {
        (0..self.mesh_levels())
            .map(|k| self.mesh_error(k))
            .chain(self.impostor.map(|i| i.1))
            .collect()
    }

    /// The level index of the impostor, when the model has one.
    pub fn impostor_level(&self) -> Option<usize> {
        self.impostor.map(|_| self.mesh_levels())
    }

    /// Mesh level `k`'s error (0: the full mesh, 0).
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

    /// How many mesh levels the chain keeps (the full mesh counted): all
    /// of them, or with an impostor those finer than it.
    pub(super) fn mesh_levels(&self) -> usize {
        let n = self.parts.iter().map(|p| p.len()).max().unwrap_or(0) + 1;
        let Some((_, limit)) = self.impostor else {
            return n;
        };
        let mut worst = 0.0f32;
        1 + (1..n)
            .take_while(|&k| {
                worst = worst.max(self.mesh_error(k));
                worst < limit
            })
            .count()
    }
}

/// The render side of an engine, shared with the probe's capture hook.
pub(crate) struct RenderState {
    pub scene: RenderScene,
    pub backend: Option<Box<dyn RenderBackend>>,
    /// Material handles (`og.render.standardMaterial`, glTF materials) by index.
    pub materials: Vec<MaterialHandle>,
    /// Geometry handles (glTF primitives) by index.
    pub geometries: Vec<MeshHandle>,
    /// Visual convex planes by geometry, rebuilt only when its mesh changes.
    pub convex_planes: BTreeMap<u64, (MeshHandle, u64, std::sync::Arc<[glam::Vec4]>)>,
    /// Visual trimesh BVHs by geometry, rebuilt only when its mesh changes.
    pub trimesh_bvhs: BTreeMap<u64, CachedTrimeshBvh>,
    /// Model parts by asset handle bits.
    pub models: IdMap<u64, Parts>,
    /// The models' levels of detail by asset handle bits (models with one
    /// level have none).
    pub model_lods: IdMap<u64, ModelLods>,
    /// Per bundle, the textures and meshes loaded models share, and the
    /// materials theirs draw in the batches of (assets.rs `insert_model`).
    pub shared: IdMap<usize, og_bundle::runtime::GeometryCache>,
    /// The level each og.Model entity drew last (by entity bits): the
    /// hysteresis of the next choice, and what dump_entity reports.
    pub lod_drawn: IdMap<u64, u8>,
    /// The models cross-fading between two levels (`frame/models.rs`): the
    /// level each fades out from and the frame time in ticks its fade
    /// started (`crate::present::reveal::Reveal::now`).
    pub lod_fades: IdMap<u64, (u8, f64)>,
    /// The last frame's models, copied by a frame where they hold (`kept.rs`).
    pub kept_models: KeptModels,
    /// The water records rebased in earlier frames (`og_render::OriginMemo`).
    pub origin_memo: og_render::OriginMemo,
    /// The models and proxies fading in (`crate::present::reveal`).
    pub reveal: crate::present::reveal::Reveal,
    /// og.render.compile asked for the renderer's pipelines, and some are
    /// still to make: each frame makes a few ([`crate::present::loading`]).
    pub compile: bool,
    /// og.render.compile also asked for the work a played tick first
    /// reaches ([`crate::present::loading::warm_tick`]), done after the
    /// next frame.
    pub warm_tick: bool,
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
    /// The effects games declare as data (`crate::present::fx`), with the sprites
    /// and ribbons queued during the current tick.
    pub fx: crate::present::fx::FxState,
    /// Textures by Texture handle index (`og.load.texture`).
    pub textures: Vec<og_render::TextureHandle>,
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
    /// og.motion's model and the palettes it draws (`crate::bind::motion::present`).
    pub motion: crate::bind::motion::present::Presenter,
    /// Each particle system's ticks, by its id (`crate::present::presentation`).
    pub particle_history: IdMap<u64, std::sync::Arc<og_render::ParticleHistory>>,
    pub sweeps: crate::present::vfx::Sweeps,
    /// The presentation checkpoints kept for probe snapshots (`crate::present::presentation`).
    pub checkpoints: crate::present::presentation::Checkpoints,
    /// `KeptInstances::list` that `occlusion_fades` corresponds to (0: none).
    pub occlusion_fades_list: u64,
    /// Sorted `(instance_index, sightlines_mask)` faded by `occlusion::apply` last frame.
    pub occlusion_fades: Vec<(u32, u8)>,
    /// Reusable scratch for this frame's sorted occlusion fades.
    pub occlusion_fades_scratch: Vec<(u32, u8)>,
    /// Reusable scratch for `(entity, part)` instance keys during extraction.
    pub extract_keys: Vec<(u64, u32)>,
}

impl RenderState {
    pub(crate) fn buffering(&self) -> bool {
        self.video_stalled
            || (self.display.kind == crate::FrameKind::Display
                && self.backend.as_ref().is_some_and(|b| b.waiting_for_scene()))
    }

    pub fn new(options: Value) -> RenderState {
        RenderState {
            engine: 0,
            scene: RenderScene::new(),
            backend: None,
            materials: Vec::new(),
            geometries: Vec::new(),
            convex_planes: BTreeMap::new(),
            trimesh_bvhs: BTreeMap::new(),
            models: IdMap::new(),
            model_lods: IdMap::new(),
            shared: Default::default(),
            lod_drawn: IdMap::new(),
            lod_fades: IdMap::new(),
            kept_models: KeptModels::default(),
            origin_memo: og_render::OriginMemo::default(),
            reveal: Default::default(),
            compile: false,
            warm_tick: false,
            sway: Default::default(),
            probe_bakes: Default::default(),
            texts: Vec::new(),
            texts_tick: 0,
            capture_ms: 0.0,
            fx: crate::present::fx::FxState::default(),
            textures: Vec::new(),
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
            motion: Default::default(),
            particle_history: IdMap::new(),
            sweeps: Default::default(),
            checkpoints: Default::default(),
            occlusion_fades_list: 0,
            occlusion_fades: Vec::new(),
            occlusion_fades_scratch: Vec::new(),
            extract_keys: Vec::new(),
        }
    }
}
