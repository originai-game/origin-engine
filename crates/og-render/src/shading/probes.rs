//! Reflection probes: a box of the world whose
//! reflections come from a cube captured at a point inside it rather than
//! from the environment map.
//!
//! A probe's capture is six 90° views of the scene from its position, drawn
//! with the lit pipelines into a cube (the sun, the environment, every
//! local light and the sky over the opaque, skinned and transparent
//! meshes, terrain, scattered copies, water and 3D fluids, then particles,
//! lines and points and world sprites and text on every layer; `lib.rs`'s
//! probe pass), copied into a radiance cube with mips and GGX-prefiltered
//! into its layer of the reflection atlas (`ibl.rs`'s probe filter,
//! reflection_atlas.rs), one over the distance each texel saw in the alpha
//! (distance.rs). A face reflects the environment alone (reflect.wgsl
//! `reflection_at`), so no capture feeds back into itself.
//!
//! A face with water, 3D fluids or soft particles first draws its own
//! depth prepass (the view prepass's draws, `lib.rs`'s `depth_prepass`),
//! which its soft particles fade against, and its 3D fluids' depth,
//! thickness and smoothing through its camera
//! (`Fluid3dRenderer::camera_frame`). With water or fluids it ends its
//! pass after the sky to copy itself, so the water and fluids there
//! refract the face drawn so far and the water darkens and foams by the
//! depth below, as in the frame. The targets ([`FaceTargets`]) are one
//! set per face size, made the first time a capture needs them and drawn
//! only while one is due: a frame without a due capture pays nothing, and
//! only a realtime probe keeps them between its captures.
//!
//! A baked probe uses its map ([`ReflectionProbe::baked`]) or caches a
//! capture of the settled room until the live sky changes by two stops, or the
//! irradiance field comes to light more of the room: it is drawn as that light
//! first shows, and once more as it has settled. A new capture comes in over
//! [`EASE`] seconds in the place of what showed before it. A realtime probe
//! publishes a complete cube every [`ReflectionProbe::interval`] ticks.
//! A stationary probe can draw the faces over the last six ticks while
//! materials keep sampling the previous filtered layer. A probe keeps
//! its layer while it stays among the frame's probes. A displaced baked
//! room can return from its filtered layer without redrawing six faces.
//!
//! The frame's probes are the scene's first
//! [`crate::RenderQuality::reflection_layers`] (within the tier's); each
//! lit fragment finds those whose reach holds it in the probe table
//! (reflection_atlas.rs `probe_table`) and blends at most two, the
//! smallest box first, with the environment by the distance past their
//! faces. No draw binds a group of its own for its probe.

use crate::frame::FrameUniform;
use crate::scene::{Camera, Projection};
use crate::{DEPTH_FORMAT, EnvironmentMapHandle, HDR_FORMAT};
use glam::{Mat3, Quat, Vec2, Vec3};

pub(crate) mod distance;

/// The most probes one frame samples (the highest quality's reflection
/// atlas layers): the first ones of [`crate::RenderScene::reflection_probes`].
pub const MAX_REFLECTION_PROBES: usize = 16;
/// A probe's capture read back: its prefiltered cube's face size and its
/// [`crate::ENVIRONMENT_MAP_LEVELS`] prefiltered levels, each six faces of
/// linear RGB floats (`environment::bake::PrefilteredCube`'s layout).
pub type ProbeCapture = (u32, Vec<Vec<f32>>);

/// The face sizes a probe captures at (powers of two).
pub const PROBE_MIN_RESOLUTION: u32 = 16;
pub const PROBE_MAX_RESOLUTION: u32 = 1024;

/// When a probe's capture is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ProbeMode {
    /// From [`ReflectionProbe::baked`] or a capture cached under the sky's light.
    #[default]
    Baked,
    /// Every [`ReflectionProbe::interval`] ticks.
    Realtime,
}

/// A reflection probe of a [`crate::RenderScene`]: a box centred on
/// `position` whose surfaces reflect the cube captured there, fading into
/// the environment past its faces. The cube's own faces look along the
/// world's axes, however the box is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReflectionProbe {
    /// Who it is across frames (an entity id): its cube is kept by it.
    pub id: u64,
    /// The capture point and the box's centre (world).
    pub position: Vec3,
    /// The box's full extents along its own axes (world units).
    pub size: Vec3,
    /// How the box is turned.
    pub rotation: Quat,
    /// The face size it captures at: rounded up to a power of two and
    /// clamped to [`PROBE_MIN_RESOLUTION`]..=[`PROBE_MAX_RESOLUTION`].
    pub resolution: u32,
    pub mode: ProbeMode,
    /// Ticks between a realtime probe's captures (0: every frame).
    pub interval: u32,
    /// Scales what it reflects.
    pub intensity: f32,
    /// How far past the box's faces the probe fades into the environment
    /// map (m; 0: a hard edge).
    pub fade: f32,
    /// A baked capture to sample instead of drawing one (an environment map
    /// asset of the probe's face size: `og bake probes`).
    pub baked: Option<EnvironmentMapHandle>,
    /// Keep existing reflections but don't cache an incomplete room during streaming.
    pub defer_capture: bool,
}

impl ReflectionProbe {
    /// Incident sky light saved with a room capture, before camera exposure.
    pub fn sky_light(scene: &crate::RenderScene) -> Option<f32> {
        crate::sky_clear::live_light(scene)
    }

    pub fn stale(&self, old: Option<f32>, now: Option<f32>) -> bool {
        self.mode == ProbeMode::Baked && crate::sky_clear::light_changed(old, now)
    }

    /// A baked probe at `position` with a box of `size`: 128² faces,
    /// intensity 1, a hard edge.
    pub fn new(id: u64, position: Vec3, size: Vec3) -> ReflectionProbe {
        ReflectionProbe {
            id,
            position,
            size,
            rotation: Quat::IDENTITY,
            resolution: 128,
            mode: ProbeMode::Baked,
            interval: 30,
            intensity: 1.0,
            fade: 0.0,
            baked: None,
            defer_capture: false,
        }
    }

    /// The face size its capture is drawn at.
    pub fn face_size(&self) -> u32 {
        self.resolution
            .clamp(PROBE_MIN_RESOLUTION, PROBE_MAX_RESOLUTION)
            .next_power_of_two()
    }

    /// The size of the box along the world's axes that holds its own.
    fn span(&self) -> Vec3 {
        let (m, s) = (Mat3::from_quat(self.rotation), self.size.abs());
        m.x_axis.abs() * s.x + m.y_axis.abs() * s.y + m.z_axis.abs() * s.z
    }

    /// The min and max corners of the box along the world's axes that holds
    /// its own.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let h = self.span() * 0.5;
        (self.position - h, self.position + h)
    }

    /// The box its light stays in: its bounds grown by its fade.
    pub fn reach(&self) -> (Vec3, Vec3) {
        let (lo, hi) = self.bounds();
        let fade = Vec3::splat(self.fade.max(0.0));
        (lo - fade, hi + fade)
    }
}

/// Whether a sphere is near a probe's box (min, max): within the box's own
/// half extent of it. A capture draws scattered copies only there.
pub(crate) fn near_box((lo, hi): (Vec3, Vec3)) -> impl Fn(Vec3, f32) -> bool {
    let margin = (hi - lo) * 0.5;
    let (lo, hi) = (lo - margin, hi + margin);
    move |c: Vec3, r: f32| c.clamp(lo, hi).distance_squared(c) <= r * r
}

/// What the frame is drawn for ([`Probes::prepare`]).
#[derive(Clone, Copy)]
pub(crate) struct Shown {
    /// The display in play: it draws one face of one room, as a whole cube is
    /// several frames' work.
    pub paced: bool,
    /// Play, on the display or recorded: a new capture eases in.
    pub plays: bool,
    /// Another view than the last one shown: what came in is there at once.
    pub cut: bool,
}

/// The seconds a room's new capture takes to come in.
const EASE: f32 = 1.0;

/// A face camera's near plane (m).
const FACE_NEAR: f32 = 0.05;

/// The camera that draws cube face `face` (wgpu's order: +x, -x, +y, -y,
/// +z, -z) from `at`: right-handed, so each face comes out mirrored across
/// its vertical axis, which `ibl.wgsl`'s `fs_probe_copy` undoes.
pub(crate) fn face_camera(base: &Camera, at: Vec3, face: u32, far: f32) -> Camera {
    let (forward, up) = match face {
        0 => (Vec3::X, Vec3::Y),
        1 => (Vec3::NEG_X, Vec3::Y),
        2 => (Vec3::Y, Vec3::NEG_Z),
        3 => (Vec3::NEG_Y, Vec3::Z),
        4 => (Vec3::Z, Vec3::Y),
        _ => (Vec3::NEG_Z, Vec3::Y),
    };
    Camera {
        position: at,
        target: at + forward,
        up,
        projection: Projection::Perspective {
            fov_y_degrees: 90.0,
        },
        near: FACE_NEAR,
        far,
        exposure: base.exposure,
    }
}

/// Realtime probes follow their authored interval. A cached room instead
/// depends on its face cameras and the box that culls scattered copies.
#[derive(Clone, Copy, PartialEq)]
pub enum CaptureView {
    Realtime,
    Room {
        position: Vec3,
        size: Vec3,
        far: f32,
    },
}

impl ReflectionProbe {
    pub fn capture_view(&self, scene: &crate::RenderScene) -> CaptureView {
        match self.mode {
            ProbeMode::Realtime => CaptureView::Realtime,
            ProbeMode::Baked => CaptureView::Room {
                position: self.position + scene.frame.origin,
                size: self.span(),
                far: scene.frame.camera.far,
            },
        }
    }
}

/// How much of a room the irradiance field lights
/// ([`crate::gi_probes::GiProbes::lights`]). What it does not light holds the
/// open sky's light indoors.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Eq, Ord)]
pub(crate) enum RoomLight {
    Dark,
    /// Round its capture point: a hall may be longer than the field reaches
    /// from one end.
    Point,
    /// The same, for long enough that what bounces between its walls is in it.
    PointSettled,
    Whole,
    WholeSettled,
}

/// When a probe's faces were drawn, and under what.
#[derive(Clone, Copy)]
pub(crate) struct Captured {
    pub tick: u64,
    pub sky: Option<f32>,
    pub view: CaptureView,
    /// How much of the room the irradiance field lit then. Where it did not
    /// reach (`None`), the faces hold the open sky's light indoors.
    pub lit: Option<RoomLight>,
}

impl Captured {
    /// Whether `p`'s faces are to be drawn again: the sky's light changed, or
    /// the field lights more of its room than then (`lit`). Faces in the open
    /// sky's light are out as soon as it comes: nothing is to show them from
    /// within, whether or not its probes show their light yet.
    fn stale(&self, p: &ReflectionProbe, sky: Option<f32>, lit: Option<RoomLight>) -> bool {
        p.stale(self.sky, sky) || (p.mode == ProbeMode::Baked && self.lit < lit)
    }

    /// Whether the faces show the room, if only until they are drawn again: a
    /// hall lit in part shows as it is until the whole is drawn.
    fn shows(&self, p: &ReflectionProbe, sky: Option<f32>, lit: Option<RoomLight>) -> bool {
        !self.stale(p, sky, lit) || (self.lit > Some(RoomLight::Dark) && !p.stale(self.sky, sky))
    }

    /// Whether the faces drawn instead wait for that light to settle: the
    /// field stands in for them until then.
    fn waits(&self, lit: Option<RoomLight>) -> bool {
        self.lit.is_none() && lit == Some(RoomLight::Dark)
    }
}

/// One probe's cube and what draws and filters it.
pub(crate) struct ProbeSlot {
    pub backgrounds: std::sync::Mutex<[Option<BackgroundFace>; 6]>,
    pub id: u64,
    pub size: u32,
    samples: u32,
    pub captured: Option<Captured>,
    /// The view when the last cube finished and its next cube's progress.
    pub refresh: Refresh,
    /// The atlas layer its last capture was filtered into.
    pub layer: Option<u32>,
    /// Whether that capture comes in over what showed before it.
    eases: bool,
    /// The six faces as drawn (one level): each one's view, the MSAA
    /// target it resolves from and the depth.
    pub faces: [wgpu::TextureView; 6],
    /// The six faces' texture (a face is copied out of it for the water
    /// drawn over it: [`FaceTargets::copy`]).
    pub capture: wgpu::Texture,
    pub msaa: Option<wgpu::TextureView>,
    pub depth: wgpu::TextureView,
    /// Its radiance cube and its filtering into its atlas layer.
    pub filter: (wgpu::Texture, crate::ibl::ProbeFilter),
    _textures: Vec<wgpu::Texture>,
}

#[derive(Default)]
pub(crate) struct Refresh {
    view: Option<(Vec3, Vec3, f32, u32)>,
    pub drawn: usize,
    /// The sky's light, and how much of the room the field lit, as the
    /// next cube's first face was drawn: what changes before its last leaves
    /// the cube stale.
    pub begun: (Option<f32>, Option<RoomLight>),
}

impl Refresh {
    fn view(p: &ReflectionProbe, scene: &crate::RenderScene) -> (Vec3, Vec3, f32, u32) {
        (
            p.position + scene.frame.origin,
            p.span(),
            scene.frame.camera.far,
            p.interval,
        )
    }

    // Work backwards from the authored deadline. Catch up on skipped ticks;
    // never mix faces captured from different positions or projections.
    fn faces(
        &mut self,
        p: &ReflectionProbe,
        scene: &crate::RenderScene,
        at: u64,
    ) -> std::ops::Range<usize> {
        let tick = scene.frame.tick;
        let left = u64::from(p.interval).saturating_sub(tick.saturating_sub(at));
        let end = 6usize.saturating_sub(left as usize);
        if self.view != Some(Self::view(p, scene)) || tick < at || end < self.drawn {
            self.drawn = 0;
            self.view = None;
        }
        if left == 0 || tick < at {
            self.drawn..6
        } else if self.view.is_some() && p.interval >= 6 {
            self.drawn..end
        } else {
            0..0
        }
    }

    /// The next face of a room's cube, drawn a face a frame.
    fn next(&mut self, p: &ReflectionProbe, scene: &crate::RenderScene) -> std::ops::Range<usize> {
        let view = Some(Self::view(p, scene));
        if self.view != view {
            self.drawn = 0;
            self.view = view;
        }
        self.drawn..self.drawn + 1
    }

    pub fn finish(&mut self, p: &ReflectionProbe, scene: &crate::RenderScene) {
        self.drawn = 0;
        self.view = Some(Self::view(p, scene));
    }
}

/// The rigid draws alone. Never draw a moving object into either attachment:
/// each capture starts from a copy, including when the last mover left.
pub(crate) struct BackgroundFace {
    pub key: u64,
    pub image: wgpu::TextureView,
    pub depth: wgpu::TextureView,
}

impl BackgroundFace {
    pub fn new(device: &wgpu::Device, size: u32, format: wgpu::TextureFormat, key: u64) -> Self {
        let make = |format| {
            texture(
                device,
                "probe static face",
                size,
                1,
                1,
                1,
                format,
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
            )
            .create_view(&Default::default())
        };
        Self {
            key,
            image: make(format),
            depth: make(DEPTH_FORMAT),
        }
    }

    pub fn restore(
        &self,
        encoder: &mut crate::Encoder,
        image: &wgpu::Texture,
        layer: u32,
        depth: &wgpu::TextureView,
    ) {
        let mut dst = image.as_image_copy();
        dst.origin.z = layer;
        let size = self.depth.texture().size();
        encoder.copy_texture_to_texture(self.image.texture().as_image_copy(), dst, size);
        encoder.copy_texture_to_texture(
            self.depth.texture().as_image_copy(),
            depth.texture().as_image_copy(),
            size,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn texture(
    device: &wgpu::Device,
    label: &str,
    size: u32,
    layers: u32,
    mips: u32,
    samples: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: layers,
        },
        mip_level_count: mips,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        // A probe's six-layer textures are cubes (WebGPU compatibility mode
        // infers `2d-array` for six layers).
        texture_binding_view_dimension: (layers == 6).then_some(wgpu::TextureViewDimension::Cube),
    })
}

impl ProbeSlot {
    /// A probe's slot, its capture filtered into a layer of an atlas of
    /// `atlas` (side and levels).
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ibl: &crate::ibl::IblGenerator,
        (id, size, samples): (u64, u32, u32),
        atlas: (u32, u32),
    ) -> ProbeSlot {
        let attach = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let capture = texture(
            device,
            "probe capture",
            size,
            6,
            1,
            1,
            HDR_FORMAT,
            attach | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
        );
        let depth = texture(
            device,
            "probe depth",
            size,
            1,
            1,
            samples,
            DEPTH_FORMAT,
            attach
                | if samples == 1 {
                    wgpu::TextureUsages::COPY_DST
                } else {
                    wgpu::TextureUsages::empty()
                },
        );
        let msaa = (samples > 1).then(|| {
            texture(
                device,
                "probe msaa",
                size,
                1,
                1,
                samples,
                HDR_FORMAT,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            )
        });
        let faces = std::array::from_fn(|face| {
            capture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("probe face"),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: face as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });
        let radiance = texture(
            device,
            "probe radiance",
            size,
            6,
            size.ilog2() + 1,
            1,
            HDR_FORMAT,
            attach,
        );
        let filter = ibl.probe_filter(device, queue, &capture, &radiance, None, size, atlas);
        let filter = (radiance, filter);
        let depth_view = depth.create_view(&Default::default());
        let msaa_view = msaa.as_ref().map(|t| t.create_view(&Default::default()));
        let mut textures = vec![depth];
        textures.extend(msaa);
        ProbeSlot {
            backgrounds: Default::default(),
            id,
            size,
            samples,
            captured: None,
            refresh: Refresh::default(),
            layer: None,
            eases: false,
            faces,
            capture,
            msaa: msaa_view,
            depth: depth_view,
            filter,
            _textures: textures,
        }
    }
}

/// What a due face draws besides its capture, for the captures of one face
/// size: its depth prepass (the linear depth water, soft particles and 3D
/// fluids read) and the copy of the face drawn so far (what water and 3D
/// fluids show through). One set serves every face of that size, as the
/// faces are drawn one after the other; made the first frame a capture needs it, kept while a capture
/// of that size is due or a realtime probe of that size draws its own
/// (`face_target_sizes`), so a baked probe's are freed after its capture.
pub(crate) struct FaceTargets {
    pub size: u32,
    pub prepass: crate::views::DepthPrepass,
    pub copy: Option<wgpu::TextureView>,
}

/// What the frame does with its probes ([`Probes::prepare`]).
#[derive(Default)]
pub(crate) struct ProbeFrame {
    pub sky_light: Option<f32>,
    /// The probes this frame (the scene's first
    /// [`crate::RenderQuality::reflection_layers`]), each with its slot
    /// (`None`: baked from an environment map).
    pub active: Vec<(ReflectionProbe, Option<usize>)>,
    /// Their atlas layers, in `active`'s order.
    pub layers: Vec<u32>,
    /// Slots whose capture is drawn this frame, with their active index.
    pub due: Vec<(usize, usize)>,
    /// Faces to draw for each entry in `due`, in cube order.
    pub faces: Vec<std::ops::Range<usize>>,
}

impl ProbeFrame {
    /// The atlas layer due capture `due` is filtered into.
    pub fn layer(&self, due: usize) -> u32 {
        self.layers[self.due[due].1]
    }
}

/// Cached per-face particle/line uniform buffers and bind groups so probe
/// refreshes update uniform buffers in place instead of reallocating per face.
pub(crate) struct FaceCameraCache {
    pub particle_buf: wgpu::Buffer,
    pub line_buf: wgpu::Buffer,
    pub line_group: wgpu::BindGroup,
    pub particle_group: Option<(wgpu::TextureView, wgpu::BindGroup)>,
}

struct SavedRoom {
    id: u64,
    size: u32,
    captured: Captured,
    image: crate::reflection_atlas::AtlasLayers,
}

/// The renderer's probes: a slot per probe that draws its own capture.
#[derive(Default)]
pub(crate) struct Probes {
    pub slots: Vec<ProbeSlot>,
    pub captures: u64,
    saved: Vec<SavedRoom>,
    /// Frame uniforms: six per due capture.
    pub uniforms: Option<(wgpu::Buffer, u64)>,
    /// The pass that writes the due faces' distances, the sample count of
    /// the depth it reads and the face cameras' planes.
    pub distance: Option<(distance::FaceDistance, u32, wgpu::Buffer)>,
    /// The due faces' depth and copy, by face size (`face_target_sizes`).
    pub targets: Vec<FaceTargets>,
    /// Shared across small captures: six cloud marches in one GPU pass.
    pub sky_tiles: Option<[wgpu::TextureView; 2]>,
    pub tile_key: std::sync::Mutex<Option<u64>>,
    pub sky_keys: Vec<u64>,
    pub sky_epoch: u64,
    pub sky_params: u64,
    pub light_keys: Vec<Option<u64>>,
    /// Reusable particle and line camera buffers/bind groups for due faces.
    pub face_cameras: std::sync::Mutex<Vec<FaceCameraCache>>,
    /// Per probe layer of the atlas (layer 1 first): the probe that holds
    /// it, and the map copied into it for a probe that brings its bake.
    owners: Vec<Option<u64>>,
    maps: Vec<Option<(usize, u64)>>,
    /// The probe whose last capture but one the atlas's spare layer holds
    /// while the last comes in.
    spare: Option<u64>,
    written: Option<(
        wgpu::Buffer,
        [[f32; 4]; crate::reflection_atlas::REFLECT_ROWS],
    )>,
}

impl Probes {
    /// The capture that stands for `p` under the scene's sky and the field's
    /// light on its room (`lit`).
    pub fn ready(
        &self,
        p: &ReflectionProbe,
        scene: &crate::RenderScene,
        lit: Option<RoomLight>,
    ) -> Option<Captured> {
        let view = p.capture_view(scene);
        let sky = ReflectionProbe::sky_light(scene);
        let saved = (self.saved.iter()).map(|s| (s.id, s.size, Some(s.captured)));
        let slots = (self.slots.iter()).map(|s| (s.id, s.size, s.captured));
        saved
            .chain(slots)
            .filter(|&(id, size, _)| id == p.id && size == p.face_size())
            .find_map(|(.., c)| c.filter(|c| c.view == view && c.shows(p, sky, lit)))
    }

    /// GPU bytes of the probes' faces and their capture targets.
    pub(crate) fn bytes(&self) -> u64 {
        use crate::gpu::texture::{texture_bytes, view_bytes};
        let slots: u64 = self
            .slots
            .iter()
            .map(|s| {
                texture_bytes(&s.capture)
                    + s.backgrounds
                        .lock()
                        .unwrap()
                        .iter()
                        .flatten()
                        .map(|b| view_bytes(&b.image) + view_bytes(&b.depth))
                        .sum::<u64>()
                    + texture_bytes(&s.filter.0)
                    + s.msaa.as_ref().map_or(0, view_bytes)
                    + view_bytes(&s.depth)
            })
            .sum();
        let targets: u64 = self
            .targets
            .iter()
            .map(|t| {
                let p = &t.prepass;
                [&p.gbuffer, &p.lindepth, &p.outline, &p.depth]
                    .into_iter()
                    .map(view_bytes)
                    .sum::<u64>()
                    + t.copy.as_ref().map_or(0, view_bytes)
            })
            .sum();
        slots
            + targets
            + self.sky_tiles.iter().flatten().map(view_bytes).sum::<u64>()
            + self
                .saved
                .iter()
                .map(|s| texture_bytes(&s.image.texture))
                .sum::<u64>()
    }

    /// Lets every slot and layer go: the atlas was made again, and each
    /// probe draws its capture again into it.
    pub fn forget_layers(&mut self) {
        self.slots.clear();
        self.saved.clear();
        self.owners.clear();
        self.maps.clear();
        self.spare = None;
    }

    /// The frame's probes: slots made for new ones (and remade for a new
    /// face size or sample count), dropped for those gone, each sampled
    /// probe's atlas layer, the captures due at `tick`, a baked map copied
    /// into its probe's layer (`baked`: a loaded map's cube), and the probe
    /// table written into `probe_buffer` (reflection_atlas.rs
    /// `probe_table`): the probes whose layer holds their light (a baked
    /// map, or a capture), so one not captured yet (or never, on a device
    /// without the probes' pass) leaves its box to the sky and the
    /// irradiance field rather than reflecting a black layer. `lit`: how much
    /// of a probe's room the field lights.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare<'m>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ibl: &crate::ibl::IblGenerator,
        (atlas, probe_buffer): (&crate::reflection_atlas::ReflectionAtlas, &wgpu::Buffer),
        scene: &crate::RenderScene,
        samples: u32,
        baked: impl Fn(EnvironmentMapHandle) -> Option<&'m wgpu::TextureView>,
        lit: impl Fn(&ReflectionProbe) -> Option<RoomLight>,
        Shown { paced, plays, cut }: Shown,
    ) -> ProbeFrame {
        let mut frame = ProbeFrame::default();
        let probes = &scene.lighting.reflection_probes;
        if !probes.is_empty() {
            frame.sky_light = crate::sky_clear::live_light(scene);
        }
        let active: Vec<ReflectionProbe> = probes
            .iter()
            .filter(|p| p.size.cmpgt(Vec3::ZERO).all())
            .take(atlas.probes as usize)
            .copied()
            .collect();
        // Each probe keeps its layer; a new one takes a layer no probe
        // holds.
        self.owners.resize(atlas.probes as usize, None);
        self.maps.resize(atlas.probes as usize, None);
        // Only keep displaced rooms still in the extracted set. The copies
        // precede any map upload into a reassigned layer, even on WebGPU.
        self.saved.retain(|s| {
            probes.iter().any(|p| {
                p.id == s.id
                    && p.mode == ProbeMode::Baked
                    && p.baked.is_none()
                    && p.face_size() == s.size
                    && p.capture_view(scene) == s.captured.view
                    && !s.captured.stale(p, frame.sky_light, lit(p))
            })
        });
        let mut copies = None;
        let encoder =
            || crate::Encoder::new(device.create_command_encoder(&Default::default()), None);
        for (index, owner) in self.owners.iter_mut().enumerate() {
            let Some(id) = *owner else { continue };
            if active.iter().any(|p| p.id == id) {
                continue;
            }
            *owner = None;
            if let Some(slot) = self.slots.iter().find(|s| s.id == id)
                && let Some(captured) = slot.captured
                && captured.view != CaptureView::Realtime
                && probes.iter().any(|p| {
                    p.id == id
                        && p.baked.is_none()
                        && p.capture_view(scene) == captured.view
                        && p.face_size() == slot.size
                        && !captured.stale(p, frame.sky_light, lit(p))
                })
            {
                let image = crate::reflection_atlas::AtlasLayers::new(
                    device,
                    "displaced room",
                    1,
                    atlas.layers.size,
                );
                atlas.layers.copy_layer(
                    copies.get_or_insert_with(encoder),
                    index as u32 + 1,
                    &image,
                    0,
                );
                self.saved.push(SavedRoom {
                    id,
                    size: slot.size,
                    captured,
                    image,
                });
            }
        }
        frame.layers = active
            .iter()
            .map(|p| {
                let i = match self.owners.iter().position(|o| *o == Some(p.id)) {
                    Some(i) => i,
                    None => {
                        let i = self
                            .owners
                            .iter()
                            .position(Option::is_none)
                            .expect("a layer for each sampled probe");
                        self.owners[i] = Some(p.id);
                        if let Some(s) = self.saved.iter().find(|s| s.id == p.id) {
                            s.image.copy_layer(
                                copies.get_or_insert_with(encoder),
                                0,
                                &atlas.layers,
                                i as u32 + 1,
                            );
                        }
                        i
                    }
                };
                i as u32 + 1
            })
            .collect();
        if let Some(copies) = copies {
            queue.submit(Some(copies.finish()));
        }
        let map = |p: &ReflectionProbe| {
            p.baked
                .filter(|_| p.mode == ProbeMode::Baked)
                .and_then(|h| baked(h).map(|v| (h, v)))
        };
        self.slots.retain(|s| {
            active.iter().any(|p| {
                p.id == s.id && map(p).is_none() && p.face_size() == s.size && samples == s.samples
            })
        });
        let dims = (atlas.layers.size, atlas.layers.levels());
        let mut table: Vec<(ReflectionProbe, f32)> = Vec::with_capacity(active.len() + 1);
        // What is still given to what showed before a capture, 1 to 0. (None
        // once the clock went back past it.)
        let (now, tick) = (
            scene.frame.render_time_s(),
            match scene.frame.tick_rate {
                rate if rate > 0.0 => 1.0 / f64::from(rate),
                _ => 1.0 / 60.0,
            },
        );
        let share = |c: &Captured| {
            let since = now - c.tick as f64 * tick;
            if since < -tick {
                0.0
            } else {
                (1.0 - since as f32 / EASE).clamp(0.0, 1.0)
            }
        };
        for s in &mut self.slots {
            s.eases &= !cut && s.captured.as_ref().is_some_and(|c| share(c) > 0.0);
        }
        let slots = &self.slots;
        (self.spare).take_if(|id| !slots.iter().any(|s| s.id == *id && s.eases));
        let mut refreshing = false;
        let mut paced_out = false;
        for (i, p) in active.iter().enumerate() {
            let layer = frame.layers[i];
            if let Some((h, view)) = map(p) {
                // A baked map: copied into its layer when the layer holds
                // anything else.
                let held = &mut self.maps[layer as usize - 1];
                let source = (h.index(), scene.environment_map_revisions()[h.index()]);
                if *held != Some(source) {
                    ibl.copy_map(device, queue, view, &atlas.layers, layer);
                    *held = Some(source);
                }
                frame.active.push((*p, None));
                table.push((*p, layer as f32));
                continue;
            }
            self.maps[layer as usize - 1] = None;
            if self.saved.iter().any(|s| s.id == p.id) {
                frame.active.push((*p, None));
                table.push((*p, layer as f32));
                continue;
            }
            let known = self.slots.len();
            let slot = match self.slots.iter().position(|s| s.id == p.id) {
                Some(s) => s,
                None if p.mode == ProbeMode::Baked && p.defer_capture => {
                    frame.active.push((*p, None));
                    continue;
                }
                None => {
                    self.slots.push(ProbeSlot::new(
                        device,
                        queue,
                        ibl,
                        (p.id, p.face_size(), samples),
                        dims,
                    ));
                    self.slots.len() - 1
                }
            };
            let s = &mut self.slots[slot];
            if !(p.mode == ProbeMode::Baked && p.defer_capture)
                && s.captured.is_some_and(|c| c.view != p.capture_view(scene))
            {
                s.captured = None;
            }
            // A daylight cube overwhelms night-adapted materials. Let the live
            // environment stand in while refreshing the nearest stale room first.
            let stale = s
                .captured
                .is_some_and(|c| c.stale(p, frame.sky_light, lit(p)));
            let shows = (s.captured).is_some_and(|c| c.shows(p, frame.sky_light, lit(p)));
            let shows = shows && s.layer == Some(layer);
            let mut before = match &s.captured {
                Some(c) if s.eases && plays => share(c),
                _ => 0.0,
            };
            let faces = match (p.mode, s.captured) {
                _ if s.layer != Some(layer) => {
                    // A deferred capture cannot reuse the old layer's validity.
                    s.captured = None;
                    0..6
                }
                (_, None) => 0..6,
                (ProbeMode::Baked, Some(_)) if stale && !refreshing => 0..6,
                (ProbeMode::Baked, Some(_)) => 0..0,
                (ProbeMode::Realtime, Some(c)) => s.refresh.faces(p, scene, c.tick),
            };
            let room = p.mode == ProbeMode::Baked;
            let waits = (s.captured).is_some_and(|c| c.waits(lit(p)));
            // One room at a time has its last capture kept to ease from, and
            // none begins another while that comes in.
            let taken = shows && plays && !cut && (s.eases || self.spare.is_some());
            let held = room && (p.defer_capture || paced_out || waits || taken);
            if !faces.is_empty() && !held {
                let faces = if room && paced {
                    paced_out = true;
                    s.refresh.next(p, scene)
                } else {
                    faces
                };
                if faces.start == 0 {
                    s.refresh.begun = (frame.sky_light, lit(p));
                }
                refreshing |= stale;
                s.layer = Some(layer);
                // Its last face, after which its layer is written: what that
                // holds shows from the spare one from this frame on.
                if room && faces.end == 6 {
                    // (A room met in this frame had nothing before it.)
                    s.eases = plays && !cut && slot < known;
                    if s.eases && shows {
                        let mut copy = encoder();
                        (atlas.layers).copy_layer(&mut copy, layer, &atlas.layers, atlas.spare());
                        queue.submit(Some(copy.finish()));
                        self.spare = Some(p.id);
                        before = 1.0;
                    } else {
                        // What the spare holds of it is out with the sky it saw.
                        self.spare.take_if(|id| *id == p.id);
                    }
                }
                frame.due.push((slot, i));
                frame.faces.push(faces);
            }
            if shows {
                // (reflect.wgsl `REFLECT_AT`: a quarter of what it leaves.)
                let row = layer as f32 + 0.25 * before;
                if before > 0.0 && self.spare == Some(p.id) {
                    table.push((*p, -row));
                    table.push((*p, atlas.spare() as f32 + 0.25 * (1.0 - before)));
                } else {
                    table.push((*p, row));
                }
            }
            frame.active.push((*p, Some(slot)));
        }
        let rows = crate::reflection_atlas::probe_table(&table);
        if self
            .written
            .as_ref()
            .is_none_or(|(buffer, old)| buffer != probe_buffer || old != &rows)
        {
            crate::traffic::write_buffer(
                queue,
                probe_buffer,
                (crate::reflection_atlas::REFLECT_AT * 16) as u64,
                bytemuck::cast_slice(&rows),
            );
            self.written = Some((probe_buffer.clone(), rows));
        }
        // Face targets only for the sizes a capture needs now or will again
        // soon: a baked probe's (up to 71 MB at 1024²) go after its capture.
        let sizes = face_target_sizes(&frame);
        self.targets.retain(|t| sizes.contains(&t.size));
        // Large faces already fill the GPU and benefit from early depth
        // rejection. MSAA faces cannot load a single-sample background.
        let side = sizes
            .iter()
            .copied()
            .filter(|&n| n <= crate::sky_capture::CAPTURE_SIZE)
            .max();
        if let Some(n) = side.filter(|_| {
            samples == 1
                && (scene.atmosphere.clouds.is_some()
                    || matches!(scene.lighting.background(), crate::Background::Procedural))
        }) {
            if self
                .sky_tiles
                .as_ref()
                .is_none_or(|t| t[0].texture().width() < n * 3)
            {
                self.tile_key = Default::default();
                self.sky_tiles = Some([HDR_FORMAT, DEPTH_FORMAT].map(|format| {
                    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
                    if format == HDR_FORMAT {
                        usage |= wgpu::TextureUsages::COPY_SRC;
                    }
                    device
                        .create_texture(&wgpu::TextureDescriptor {
                            label: Some("probe sky tiles"),
                            size: wgpu::Extent3d {
                                width: n * 3,
                                height: n * 2,
                                depth_or_array_layers: 1,
                            },
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format,
                            usage,
                            view_formats: &[],
                            texture_binding_view_dimension: None,
                        })
                        .create_view(&Default::default())
                }));
            }
        } else {
            self.sky_tiles = None;
        }
        let slots = 6 * frame.due.len();
        let stride = (std::mem::size_of::<FrameUniform>() as u64)
            .next_multiple_of(device.limits().min_uniform_buffer_offset_alignment as u64);
        if slots > 0
            && self
                .uniforms
                .as_ref()
                .is_none_or(|(b, _)| b.size() < stride * slots as u64)
        {
            self.uniforms = Some((
                crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some("probe frames"),
                        size: stride * (MAX_REFLECTION_PROBES * 6) as u64,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                ),
                stride,
            ));
        }
        if slots > 0 {
            if self.distance.as_ref().is_none_or(|(_, n, _)| *n != samples) {
                let range = crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some("probe face planes"),
                        size: 16,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                );
                self.distance =
                    Some((distance::FaceDistance::new(device, samples), samples, range));
            }
            let (.., range) = self.distance.as_ref().expect("just made");
            let planes = [1.0 / FACE_NEAR, 1.0 / scene.frame.camera.far, 0.0, 0.0];
            crate::traffic::write_buffer(queue, range, 0, bytemuck::cast_slice(&planes));
        }
        frame
    }

    /// Makes the depth prepass (with `copy`, the face copy) of every face
    /// size `frame` captures at. Only due captures pay: nothing is made or
    /// drawn in a frame without one.
    pub fn ensure_targets(&mut self, device: &wgpu::Device, frame: &ProbeFrame, copy: bool) {
        for &(slot, _) in &frame.due {
            let size = self.slots[slot].size;
            let at = match self.targets.iter().position(|t| t.size == size) {
                Some(at) => at,
                None => {
                    self.targets.push(FaceTargets {
                        size,
                        prepass: crate::views::DepthPrepass::new(
                            device,
                            (size, size),
                            "probe face",
                            wgpu::TextureUsages::COPY_DST,
                        ),
                        copy: None,
                    });
                    self.targets.len() - 1
                }
            };
            let t = &mut self.targets[at];
            if copy && t.copy.is_none() {
                let usage = wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::RENDER_ATTACHMENT;
                let copy = texture(device, "probe face copy", size, 1, 1, 1, HDR_FORMAT, usage);
                t.copy = Some(copy.create_view(&Default::default()));
            }
        }
    }

    /// The sizes of the faces that have targets.
    pub fn target_sizes(&self) -> Vec<u32> {
        self.targets.iter().map(|t| t.size).collect()
    }

    /// The targets of the faces of due capture `slot` (after
    /// [`Probes::ensure_targets`]).
    pub fn targets_of(&self, slot: usize) -> &FaceTargets {
        let size = self.slots[slot].size;
        self.targets
            .iter()
            .find(|t| t.size == size)
            .expect("made by ensure_targets")
    }

    /// The uniform binding of due face `k` (six per due capture).
    pub fn binding(&self, k: usize) -> wgpu::BindingResource<'_> {
        let (buffer, stride) = self.uniforms.as_ref().expect("made with the probes");
        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer,
            offset: stride * k as u64,
            size: wgpu::BufferSize::new(std::mem::size_of::<FrameUniform>() as u64),
        })
    }

    /// Writes the due captures' faces' frame uniforms from the frame's own
    /// `base` (`faces[i]`: the face cameras' view-projection, inverse,
    /// position and forward), drawn with their light lists (`lights`, the
    /// faces' in order: clusters.rs `FaceLights`) and without caustics or
    /// stylisation.
    #[allow(clippy::too_many_arguments)]
    pub fn write(
        &mut self,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
        lut_altitude: f32,
        base: &FrameUniform,
        faces: &[[crate::frame::CameraFrame; 6]],
        positions: &[Vec3],
        lights: &crate::clusters::FaceLights,
    ) {
        let Some((buffer, stride)) = &self.uniforms else {
            return;
        };
        let stride = *stride as usize;
        let count = 6 * faces.len();
        let mut bytes = vec![0u8; stride * count];
        self.sky_keys.clear();
        self.light_keys.clear();
        let size = std::mem::size_of::<FrameUniform>();
        for (d, cams) in faces.iter().enumerate() {
            for (face, f) in cams.iter().enumerate() {
                let mut u = face_uniform(base, f, positions[d]);
                if face == 0 {
                    // All six directions are fixed. The face uniform already includes
                    // the probe-relative cloud phases, flash and aurora motion.
                    let mut key = u;
                    key.atmosphere.time = [0.; 4];
                    key.drawn[0] = 0;
                    key.drawn[3] = 0;
                    key.shore_trains[2] = 0.;
                    let hash = |v: &FrameUniform| {
                        crate::shadow_cache::hash_words(
                            bytemuck::cast_slice::<_, u32>(std::slice::from_ref(v))
                                .iter()
                                .copied(),
                        )
                    };
                    // These resources can change independently of the face uniform.
                    let fixed_light = u.light_dir[3] == 0.
                        && u.far_shadow[2] == 0.
                        && scene.lighting.lights.is_empty()
                        && scene.lighting.live_regions.is_empty()
                        && scene.lighting.baked.volumes.is_empty()
                        && scene.lighting.baked.meshes.is_empty()
                        && scene.lighting.environment_map.is_none()
                        && scene.effects.decals.is_empty()
                        && scene.atmosphere.weather().is_none()
                        && scene.atmosphere.clouds.is_none()
                        && scene.atmosphere.aurora.is_none()
                        && scene.look.fog_of_war.is_none()
                        && scene.look.post.ao.is_none();
                    key.cascade_view_proj = bytemuck::Zeroable::zeroed();
                    key.cascade_bias = bytemuck::Zeroable::zeroed();
                    key.cascade_anchor = [0.; 4];
                    key.far_view_proj = [[0.; 4]; 4];
                    key.far_shadow = [0.; 4];
                    key.foliage_wind = bytemuck::Zeroable::zeroed();
                    if scene.atmosphere.clouds.is_none() {
                        key.shadow[3] = 0.;
                    }
                    let sky = og_core::hash::hash_words([
                        scene.id(),
                        hash(&key),
                        self.sky_epoch,
                        self.sky_params,
                        lut_altitude.to_bits() as u64,
                    ]);
                    self.sky_keys.push(sky);
                    self.light_keys.push(fixed_light.then_some(sky));
                }
                u.cluster = lights.cluster[6 * d + face];
                let k = 6 * d + face;
                bytes[k * stride..k * stride + size].copy_from_slice(bytemuck::bytes_of(&u));
            }
        }
        crate::traffic::write_buffer(queue, buffer, 0, &bytes);
    }
}

/// The face sizes whose [`FaceTargets`] a frame keeps: those of its due
/// captures and of every realtime probe drawing its own (it captures again
/// each interval, and remaking them each time would cost more than they
/// hold). A baked probe's are freed the frame after its capture and made
/// again if it is ever due again (a new size or sample count).
fn face_target_sizes(frame: &ProbeFrame) -> Vec<u32> {
    frame
        .active
        .iter()
        .enumerate()
        .filter(|&(i, (p, slot))| {
            slot.is_some() && (p.mode == ProbeMode::Realtime || frame.due.iter().any(|d| d.1 == i))
        })
        .map(|(_, (p, _))| p.face_size())
        .collect()
}

/// The frame uniform of a cube face drawn by camera `f` from `at`: the
/// frame's own `base` with the face camera's matrices, drawn without
/// clusters (every light; a probe's face then takes its light list:
/// [`Probes::write`]), caustics, stylisation, the reflection probes
/// (`drawn.z` 1: reflect.wgsl `reflection_at`) or screen-space
/// reflections.
pub(crate) fn face_uniform(
    base: &FrameUniform,
    f: &crate::frame::CameraFrame,
    at: Vec3,
) -> FrameUniform {
    let mut u = *base;
    // A diagnostic reads the light, never becomes light in the captured
    // environment (also used by the live sky capture).
    u.light_color[3] = 0.0;
    u.params[3] = 0.0;
    u.view_proj = f.view_proj.to_cols_array_2d();
    u.inv_view_proj = f.view_proj.inverse().to_cols_array_2d();
    u.view_rays = crate::frame::view_rays(f.view_proj);
    u.view_pos = at.extend(0.0).to_array();
    u.view_forward = f.forward.extend(base.view_forward[3]).to_array();
    (u.view_right, u.view_up) = f.axes();
    crate::clouds::shift_viewer_xz(
        &mut u.atmosphere.clouds,
        glam::DVec2::new(
            f64::from(at.x - base.view_pos[0]),
            f64::from(at.z - base.view_pos[2]),
        ),
    );
    // The capture holds the light as it reaches surfaces, as the frame
    // draws them: its sky by the environment's intensity, as a surface
    // outside the box takes the sky's light (the lit surfaces carry it
    // already). The shaders then take the capture as it is, at the probe's
    // intensity alone (reflect.wgsl).
    u.view_up[3] = 1.0 - base.params[0].max(0.0);
    // Its sky under the horizon is the light of the ground round the
    // point, which the fog 5 km out does not hide (sky.wgsl `land_fog`).
    u.drawn[2] = 1;
    u.cluster = [0.0; 4];
    u.caustics = [[0.0; 4]; 4];
    u.stylise = [0.0; 4];
    u.ssr = [0.0; 4];
    // No sun disc in probe or live-sky captures: the analytic directional
    // light already supplies shadowed sun diffuse and specular.
    u.atmosphere.sky[2][0] = 0.0;
    u.vol_froxel = [0.0; 4];
    u.vol_light = [0.0; 4];
    u
}

/// The face cameras of a capture at `at` (their matrices, unjittered).
pub(crate) fn face_frames(base: &Camera, at: Vec3, far: f32) -> [crate::frame::CameraFrame; 6] {
    std::array::from_fn(|face| {
        crate::frame::camera_frame(&face_camera(base, at, face as u32, far), 1.0, Vec2::ZERO)
    })
}

pub(crate) use og_core::half::f16_to_f32;

/// One level of a [`ProbeRead`]: its faces' size, a row's bytes, the buffer
/// and what mapping it answered.
type LevelRead = (
    u32,
    u32,
    wgpu::Buffer,
    std::sync::Arc<std::sync::Mutex<Option<Result<(), wgpu::BufferAsyncError>>>>,
);

/// A slot's capture on its way back from the GPU, prefiltered as a cooked map
/// is: its face size (at least [`crate::ENVIRONMENT_MAP_MIN_SIZE`]) and its
/// [`crate::ENVIRONMENT_MAP_LEVELS`] levels, each six faces of linear RGB
/// floats in `environment::bake::PrefilteredCube`'s layout (what `og bake
/// probes` turns into an environment map).
pub struct ProbeRead {
    size: u32,
    levels: Vec<LevelRead>,
}

impl ProbeRead {
    pub(crate) fn start(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ibl: &crate::ibl::IblGenerator,
        slot: &ProbeSlot,
    ) -> ProbeRead {
        let (radiance, _) = &slot.filter;
        let size = slot.size.max(crate::ENVIRONMENT_MAP_MIN_SIZE);
        let cube = ibl.prefilter_cube(device, queue, radiance, slot.size, size);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut levels: Vec<LevelRead> = Vec::new();
        for mip in 0..crate::ibl::PREFILTER_MIPS {
            let n = (size >> mip).max(1);
            let row = (n * 8).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
            let buffer = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("probe read back"),
                    size: (row * n * 6) as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                },
            );
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &cube,
                    mip_level: mip,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row),
                        rows_per_image: Some(n),
                    },
                },
                wgpu::Extent3d {
                    width: n,
                    height: n,
                    depth_or_array_layers: 6,
                },
            );
            levels.push((n, row, buffer, Default::default()));
        }
        queue.submit(Some(encoder.finish()));
        for (_, _, buffer, mapped) in &levels {
            let mapped = mapped.clone();
            crate::traffic::map_async(&buffer.slice(..), wgpu::MapMode::Read, move |res| {
                *mapped.lock().unwrap_or_else(|e| e.into_inner()) = Some(res);
            });
        }
        ProbeRead { size, levels }
    }

    /// The capture, once every level has come back; `None` until then.
    pub fn finish(&self) -> Option<Result<ProbeCapture, String>> {
        let failed = |e: String| Some(Err(format!("reading the probe back: {e}")));
        for (.., mapped) in &self.levels {
            match &*mapped.lock().unwrap_or_else(|e| e.into_inner()) {
                None => return None,
                Some(Err(e)) => return failed(e.to_string()),
                Some(Ok(())) => {}
            }
        }
        let mut levels = Vec::new();
        for (n, row, buffer, _) in &self.levels {
            let data = match buffer.slice(..).get_mapped_range() {
                Ok(d) => d,
                Err(e) => return failed(format!("{e:?}")),
            };
            let mut rgb = Vec::with_capacity((n * n * 18) as usize);
            for y in 0..n * 6 {
                let line = &data[(y * row) as usize..(y * row + n * 8) as usize];
                for px in line.as_chunks::<8>().0 {
                    for c in 0..3 {
                        let half = u16::from_le_bytes([px[2 * c], px[2 * c + 1]]);
                        rgb.push(f16_to_f32(half).max(0.0));
                    }
                }
            }
            levels.push(rgb);
        }
        Some(Ok((self.size, levels)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stationary_cube_catches_up_but_never_mixes_different_views() {
        let mut p = ReflectionProbe::new(1, Vec3::ZERO, Vec3::ONE);
        p.mode = ProbeMode::Realtime;
        let mut scene = crate::RenderScene::default();
        let mut refresh = Refresh::default();
        refresh.finish(&p, &scene);
        scene.frame.tick = 25;
        assert!(refresh.faces(&p, &scene, 1).is_empty());
        scene.frame.tick = 26;
        assert_eq!(refresh.faces(&p, &scene, 1), 0..1);
        refresh.drawn = 1;
        assert!(refresh.faces(&p, &scene, 1).is_empty());
        scene.frame.tick = 31;
        assert_eq!(refresh.faces(&p, &scene, 1), 1..6);
        p.position.x += 1.;
        assert_eq!(refresh.faces(&p, &scene, 1), 0..6);
    }

    #[test]
    fn cached_rooms_follow_two_stops_of_sky_change_in_either_direction() {
        let mut room = ReflectionProbe::new(1, Vec3::ZERO, Vec3::ONE);
        assert!(!room.stale(Some(0.25), Some(0.99)));
        assert!(room.stale(Some(0.25), Some(1.0)));
        assert!(room.stale(Some(1.0), Some(0.25)));
        assert!(!room.stale(None, None));
        assert!(room.stale(None, Some(1.0)));
        assert!(room.stale(Some(1.0), None));
        room.mode = ProbeMode::Realtime;
        assert!(!room.stale(Some(1.0), Some(0.001)));
    }
}
