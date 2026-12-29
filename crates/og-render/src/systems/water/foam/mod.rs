//! The foam field: one world-space history of the foam every body of
//! water lays down, about the camera, and the micro-structure the surface
//! draws it with (`shaders/water_foam.wgsl` reads both).
//!
//! - **The field** ([`field`]): `quality.foam_levels` levels of
//!   `quality.foam_size`² texels (rgba16float: cover, age, film, how far
//!   the windrows drew it in), the finest's texel 0.25 m and each next
//!   eight times coarser, or one level of 1 m texels (Low: 128 m about the
//!   camera, where a foam's history shows most), addressed toroidally over
//!   the absolute world so the camera's moves shift no texel. It steps at
//!   fixed steps of the tick's time ([`schedule`]): carried along the
//!   surface's drift and the windrows, decayed, and fed by its sources
//!   (`shaders/water_foam_step.wgsl`).
//! - **Its sources**: the sea's whitecaps where its waves' Jacobian (at
//!   the step's time) lies under the level Monahan and O'Muircheartaigh's
//!   (1980) cover gives ([`sea`]), its shore trains' surf and swash over
//!   the seabed, the rivers' white water and the falls' impacts (a raster
//!   from above, [`sources`]), the disturbance's foam and the rain's
//!   spots.
//! - **The micro-structure** ([`micro`]): two tiles drawn once into the
//!   field's texture after its levels and the fine river perturbation.
//!
//! Without compute (the GL tier) there is no field: the surface draws the
//! foam its sources lay at the moment, with the same micro-structure.
//! Picture only: the tick never reads it.

mod block;
mod field;
mod micro;
mod schedule;
mod sea;
mod sources;

pub(crate) use block::{FoamGpu, TEXELS};

use super::quality::WaterQuality;
use super::waves::WavesGpu;
use block::{Drift, MAX_LEVELS, Placement, StepInput, StepUniform};
use bytemuck::Zeroable;
use glam::{DVec2, Mat4, Vec2};

/// Every texture of the field's and its sources'.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

type Pipeline = crate::deferred::Deferred<wgpu::RenderPipeline>;

fn raster<'a>(
    device: &'a wgpu::Device,
    layout: &'a wgpu::PipelineLayout,
    module: &'a wgpu::ShaderModule,
) -> impl Fn(
    &'static str,
    &'static str,
    &'static str,
    &[Option<wgpu::VertexBufferLayout<'_>>],
    wgpu::TextureFormat,
    Option<wgpu::BlendState>,
) -> Pipeline
+ 'a {
    move |label, vs, fs, buffers, format, blend| {
        Pipeline::from_render_desc(
            device,
            crate::deferred::OwnedRenderPipelineDesc {
                label: label.into(),
                layout: Some(layout.clone()),
                vertex_module: module.clone(),
                vertex_entry: vs.into(),
                vertex_buffers: buffers.iter().cloned().map(|v| v.map(Into::into)).collect(),
                vertex_overrides: Vec::new(),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                fragment: Some(crate::deferred::OwnedFragmentState {
                    module: module.clone(),
                    entry_point: fs.into(),
                    overrides: Vec::new(),
                    targets: vec![Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
            },
        )
    }
}

/// How long the frame's wave field stands for the waves of a step before
/// it (s): a step further back reads the sea's Gerstner waves alone (the
/// field is the frame's, and its crests have moved on).
const FIELD_HOLD: f64 = 0.5;

/// What [`FoamSystem::prepare`] reads of a frame.
pub(crate) struct FoamFrame<'a> {
    /// Its surfaces are drawn under a toon style, whose white is the moment's
    /// alone (`water_drawn`): the field takes no step.
    pub drawn: bool,
    pub quality: WaterQuality,
    /// The tick's time (s): the field's clock.
    pub seconds: f64,
    /// Where the frame's origin lies in the absolute world.
    pub origin: glam::DVec3,
    /// The eye (frame coordinates).
    pub eye: glam::Vec3,
    /// The world's wind (m/s, frame xz).
    pub wind: Vec2,
    /// How hard it rains (0..1).
    pub rain: f32,
    /// The sea the field steps (its whitecaps and its shore), if any.
    pub sea: Option<FoamSea<'a>>,
    /// The rivers' ribbons and the lakes' outlines.
    pub meshes: &'a [FoamMesh<'a>],
    /// The falls' impacts.
    pub impacts: &'a [FoamImpact],
    /// The disturbance: its texture (its foam in w), its square's centre
    /// (frame xz) and side (m).
    pub disturbance: Option<(&'a wgpu::TextureView, Vec2, f32)>,
}

/// The sea the field steps: its wave field and block as its surface reads
/// them (`WaveSystem::field`), and its seabed (as its form map holds it:
/// rgba32float depth, distance to the waterline, its gradient) with its
/// texel (0, 0)'s centre (frame xz) and texel (m) in `seabed_at`
/// (`FormGpu::map`) and its texels.
pub(crate) struct FoamSea<'a> {
    pub waves: &'a wgpu::TextureView,
    pub gpu: WavesGpu,
    /// The variance of the Jacobian its field gives over each of [`TEXELS`].
    pub held: [f32; TEXELS.len()],
    pub level: f32,
    pub stirred: bool,
    pub seabed: Option<&'a wgpu::TextureView>,
    pub seabed_at: [f32; 4],
    pub seabed_size: [u32; 2],
}

/// A river's ribbon or a lake's outline: its mesh (`POSITION_NORMAL_UV`,
/// u32 indices from `base_vertex`), its world from the mesh (frame
/// coordinates), and a river's flow map over the ribbon's uv
/// (water_surface.wgsl `river_at`'s), fastest current (m/s) and deepest
/// (m).
pub(crate) struct FoamMesh<'a> {
    pub vertices: &'a wgpu::Buffer,
    pub indices: &'a wgpu::Buffer,
    pub first_index: u32,
    pub count: u32,
    pub base_vertex: i32,
    pub model: Mat4,
    pub flow: Option<&'a wgpu::TextureView>,
    pub top_speed: f32,
    pub deepest: f32,
}

/// Where a fall's water lands: its centre (frame xyz), its radius (m), how
/// white its plunge is (0..1), the speed of the outflow it drives across
/// the pool (m/s) and how far over or under its centre the pool may stand
/// (m).
#[derive(Clone, Copy, Debug)]
pub(crate) struct FoamImpact {
    pub centre: glam::Vec3,
    pub radius: f32,
    pub strength: f32,
    pub outflow: f32,
    pub within: f32,
    /// The line it lands along: from its centre to an end (m, frame xz).
    pub line: Vec2,
}

/// The foam a frame's bodies read: the field (`water_foam`, group 1
/// binding 2: its levels, river perturbation, then micro-structure, every mip) and its
/// block ([`FoamGpu::for_body`] makes each body's), and the steps taken
/// this frame.
pub(crate) struct FoamBinding {
    pub view: wgpu::TextureView,
    pub gpu: FoamGpu,
    pub steps: usize,
}

/// A texture of one texel, for a binding with nothing to read.
fn placeholder(device: &wgpu::Device, dimension: wgpu::TextureViewDimension) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("water foam placeholder"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: Some(dimension),
        })
        .create_view(&wgpu::TextureViewDescriptor {
            label: Some("water foam placeholder"),
            dimension: Some(dimension),
            ..Default::default()
        })
}

/// The steps a frame planned, committed when they are recorded: the last
/// step and the camera's texels it was taken about, and the state it
/// leaves the field in.
struct Pending {
    last: (i64, [[i32; 2]; MAX_LEVELS]),
    state: usize,
}

/// See the module documentation.
pub(crate) struct FoamSystem {
    compute: bool,
    micro: micro::Micro,
    /// With compute: the field and its sources' raster.
    kernels: Option<field::Kernels>,
    field: Option<field::Field>,
    sources: Option<sources::Sources>,
    /// Without compute: the micro-structure alone.
    still: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// The field's last step and the camera's texels it was taken about,
    /// and the state that holds it.
    last: Option<(i64, [[i32; 2]; MAX_LEVELS])>,
    state: usize,
    /// The sea the history was stepped with (its waves' statistics and
    /// whether it has a seabed): another restarts it.
    sea: Option<([f32; 4], bool)>,
    pending: Option<Pending>,
    /// A wave field, a seabed and a disturbance of none.
    none_array: wgpu::TextureView,
    none: wgpu::TextureView,
}

impl FoamSystem {
    /// The foam of a device with compute (the field) or without (the
    /// foam of the moment).
    pub fn new(device: &wgpu::Device, compute: bool) -> Self {
        FoamSystem {
            compute,
            micro: micro::Micro::new(device),
            kernels: compute.then(|| field::Kernels::new(device)),
            field: None,
            sources: compute.then(|| sources::Sources::new(device)),
            still: None,
            last: None,
            state: 0,
            sea: None,
            pending: None,
            none_array: placeholder(device, wgpu::TextureViewDimension::D2Array),
            none: placeholder(device, wgpu::TextureViewDimension::D2),
        }
    }

    pub fn ahead(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        quality: &WaterQuality,
    ) -> bool {
        let micro = self.micro.draw.ahead() & self.micro.halve.ahead();
        let sources = self.sources.as_ref().is_none_or(|s| s.ahead());
        let kernels = (self.kernels.as_ref()).is_none_or(|k| k.step.ahead() & k.mips.ahead());
        if micro && self.compute {
            self.field_for(device, queue, quality);
        }
        micro & sources & kernels
    }

    /// Brings the field to the frame's tick (planning its steps, recorded
    /// by [`FoamSystem::encode`]) and gives what the bodies read.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &FoamFrame<'_>,
    ) -> FoamBinding {
        let size = frame.quality.foam_size.clamp(64, 1024).next_power_of_two();
        let origin = DVec2::new(frame.origin.x, frame.origin.z);
        let winds = Winds::of(frame);
        let drift = Drift {
            velocity: winds.sea.unwrap_or(winds.inland),
            along: winds.wind.try_normalize().unwrap_or(Vec2::X),
        };
        if !self.compute || frame.drawn {
            return self.still(device, queue, size, origin, frame.seconds, drift);
        }
        let levels = frame.quality.foam_levels.clamp(1, MAX_LEVELS as u32);
        self.field_for(device, queue, &frame.quality);
        let key = frame
            .sea
            .as_ref()
            .map(|s| (s.gpu.stats, s.seabed.is_some()));
        if key != self.sea {
            self.sea = key;
            self.last = None;
        }
        let eye = origin + DVec2::new(f64::from(frame.eye.x), f64::from(frame.eye.z));
        let now = (frame.seconds / schedule::STEP).floor() as i64;
        let (steps, restart) = schedule::schedule(self.last.map(|(k, _)| k), now);
        debug_assert!(steps.len() <= schedule::MAX_STEPS);
        let snaps = block::snaps(levels, eye);
        let at = Placement {
            levels,
            size,
            // The content's: this frame's after its steps, the last's
            // without them.
            snaps: match (&self.last, steps.is_empty()) {
                (Some((_, s)), true) => *s,
                _ => snaps,
            },
            origin,
            seconds: frame.seconds,
        };
        let foam = block::foam_block(&at, levels + 1, drift);
        self.pending = None;
        if steps.is_empty() {
            let field = self.field.as_ref().expect("made above");
            return FoamBinding {
                view: field.view(self.state).clone(),
                gpu: foam,
                steps: 0,
            };
        }
        let sources = self.sources.as_mut().expect("made with compute");
        let (atlas, heights, contacts) = sources.atlas(device, levels, size);
        let sea = frame.sea.as_ref().map(|s| s.level);
        sources.prepare(device, queue, &at, frame.meshes, frame.impacts, sea);
        let from = if restart {
            None
        } else {
            self.last.map(|(_, s)| s)
        };
        let blocks = step_uniforms(frame, &at, foam, &winds, &steps, from);
        let views = field::StepViews {
            waves: frame.sea.as_ref().map_or(&self.none_array, |s| s.waves),
            seabed: frame
                .sea
                .as_ref()
                .and_then(|s| s.seabed)
                .unwrap_or(&self.none),
            sources: &atlas,
            heights: &heights,
            contacts: &contacts,
            stir: frame.disturbance.map_or(&self.none, |(v, _, _)| v),
        };
        let field = self.field.as_mut().expect("made above");
        field.prepare(device, queue, &blocks, self.state, &views);
        let state = (self.state + blocks.len()) % 2;
        self.pending = Some(Pending {
            last: (now, snaps),
            state,
        });
        FoamBinding {
            view: field.view(state).clone(),
            gpu: foam,
            steps: blocks.len(),
        }
    }

    /// Records the frame's raster and steps, before any pass that reads
    /// the field. Nothing without compute or without steps.
    pub fn encode(
        &mut self,
        encoder: &mut crate::Encoder,
        fluids: Option<&impl crate::fluid::FluidWater>,
    ) {
        let Some(p) = self.pending.take() else {
            return;
        };
        if let Some(s) = self.sources.as_mut() {
            s.encode(encoder, fluids);
        }
        if let (Some(f), Some(k)) = (self.field.as_mut(), &self.kernels) {
            f.encode(encoder, k);
        }
        self.last = Some(p.last);
        self.state = p.state;
    }

    /// The field of `levels` levels of `size`² texels, made (its
    /// micro-structure drawn, its history empty) if it is not.
    fn field_for(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        quality: &WaterQuality,
    ) -> &field::Field {
        let levels = quality.foam_levels.clamp(1, MAX_LEVELS as u32);
        let size = quality.foam_size.clamp(64, 1024).next_power_of_two();
        if !self
            .field
            .as_ref()
            .is_some_and(|f| (f.levels, f.size) == (levels, size))
        {
            let kernels = self.kernels.as_ref().expect("made with compute");
            let made = field::Field::new(device, kernels, levels, size);
            let [a, b] = made.textures();
            self.micro.make(device, queue, a, levels + 1, &[b]);
            self.field = Some(made);
            self.last = None;
            self.state = 0;
        }
        self.field.as_ref().expect("field allocated above")
    }

    /// Without compute: the micro-structure alone, the foam of the moment.
    fn still(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        size: u32,
        origin: DVec2,
        seconds: f64,
        drift: Drift,
    ) -> FoamBinding {
        if self.still.as_ref().is_none_or(|(t, _)| t.width() != size) {
            let texture = field::field_texture(device, size, micro::LAYERS, false);
            self.micro.make(device, queue, &texture, 0, &[]);
            let view = field::whole(&texture);
            self.still = Some((texture, view));
        }
        let at = Placement {
            levels: 0,
            size,
            snaps: [[0; 2]; MAX_LEVELS],
            origin,
            seconds,
        };
        FoamBinding {
            view: self.still.as_ref().expect("made above").1.clone(),
            gpu: block::foam_block(&at, 0, drift),
            steps: 0,
        }
    }
}

/// A frame's winds as the foam feels them (m/s, frame xz): the wind the
/// windrows and the old foam's streaks lie along (the sea's, else the
/// world's), the inland waters' drift and the sea's.
struct Winds {
    wind: Vec2,
    inland: Vec2,
    sea: Option<Vec2>,
}

impl Winds {
    fn of(frame: &FoamFrame<'_>) -> Winds {
        Winds {
            wind: frame.sea.as_ref().map_or(frame.wind, |s| sea::wind(&s.gpu)),
            inland: frame.wind * sea::WIND_DRIFT,
            sea: frame.sea.as_ref().map(|s| sea::drift(&s.gpu)),
        }
    }
}

/// The blocks of `steps` (each its index and the steps it spans) of field
/// `at` whose surface block is `foam`, the first taken from the camera's
/// texels `from` (`None`: a restart): each with the sea's waves at its
/// time, the frame's wave field weighed by how far back it is.
fn step_uniforms(
    frame: &FoamFrame<'_>,
    at: &Placement,
    foam: FoamGpu,
    winds: &Winds,
    steps: &[(i64, i64)],
    from: Option<[[i32; 2]; MAX_LEVELS]>,
) -> Vec<StepUniform> {
    let mut last = from;
    let seabed = frame
        .sea
        .as_ref()
        .and_then(|s| s.seabed.map(|_| (s.seabed_at, s.seabed_size)));
    steps
        .iter()
        .enumerate()
        .map(|(i, &(k, span))| {
            let ago = (frame.seconds - k as f64 * schedule::STEP).max(0.0);
            let weight = (-ago / FIELD_HOLD).exp() as f32;
            let waves = frame
                .sea
                .as_ref()
                .map_or_else(WavesGpu::zeroed, |s| sea::rephased(&s.gpu, ago));
            let sigma = std::array::from_fn(|l| {
                frame.sea.as_ref().map_or(0.0, |s| {
                    sea::resolved_sigma(&s.gpu, block::size(at.levels, l), &s.held, weight)
                })
            });
            let input = StepInput {
                index: k,
                dt: (span as f64 * schedule::STEP) as f32,
                field: weight,
                wind: winds.wind,
                sea: winds.sea,
                sea_level: frame.sea.as_ref().map_or(0.0, |s| s.level),
                sea_stirred: frame.sea.as_ref().is_some_and(|s| s.stirred),
                river: frame.meshes.iter().any(|m| m.flow.is_some()),
                river_history: from.is_some(),
                contacts: i + 1 == steps.len(),
                inland: winds.inland,
                rain: frame.rain,
                sigma,
                seabed,
                stir: frame.disturbance.map(|(_, c, side)| (c, side)),
            };
            let step = block::step_block(at, last, &input);
            last = Some(at.snaps);
            StepUniform { waves, foam, step }
        })
        .collect()
}

#[test]
fn only_the_last_foam_step_reads_the_contact_raster() {
    let frame = FoamFrame {
        drawn: false,
        quality: WaterQuality::default(),
        seconds: 1.0,
        origin: glam::DVec3::ZERO,
        eye: glam::Vec3::ZERO,
        wind: Vec2::ZERO,
        rain: 0.0,
        sea: None,
        meshes: &[],
        impacts: &[],
        disturbance: None,
    };
    let at = Placement {
        levels: 1,
        size: 64,
        snaps: [[0; 2]; MAX_LEVELS],
        origin: DVec2::ZERO,
        seconds: frame.seconds,
    };
    // Warmup, catch-up, one step, repeated and interpolated frames.
    for last in [None, Some(25), Some(29), Some(30), Some(31)] {
        let (steps, restart) = schedule::schedule(last, 30);
        let blocks = step_uniforms(
            &frame,
            &at,
            FoamGpu::default(),
            &Winds::of(&frame),
            &steps,
            (!restart).then_some(at.snaps),
        );
        let reads: Vec<_> = blocks
            .iter()
            .filter(|b| b.step.index[3] != 0)
            .map(|b| b.step.index[0])
            .collect();
        let expected: &[u32] = if last >= Some(30) { &[] } else { &[30] };
        assert_eq!(reads, expected);
    }
}

/// The foam field's own modules for [`crate::shader_sources`] (its compute
/// and raster passes; its part of the surface's module is in
/// `super::pipelines`).
pub(crate) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("water foam step", field::STEP_WGSL.to_string());
    add("water foam sources", sources::SOURCES_WGSL.to_string());
    add("water foam micro", micro::MICRO_WGSL.to_string());
}
