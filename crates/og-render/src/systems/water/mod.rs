//! Water. A scene's bodies of water ([`WaterBody`]) are an open sea, a
//! lake or a river ([`WaterForm`]); the form decides the geometry and the
//! sources of waves and foam, and every body is shaded by one surface
//! shader (`shaders/water_surface.wgsl`) from one wave composer
//! ([`waves`]), one foam field ([`foam`]) and one disturbance
//! ([`disturbance`]):
//!
//! - a sea and a rectangular lake are the clipmap about the camera
//!   (`waves/clipmap.rs`), a lake over an outline mesh is that mesh, a
//!   river is a ribbon along its course with its flow map ([`river`]);
//!   a river's falls draw their curtain, mist and spray ([`fall`]);
//! - each frame the composer's wave fields, the disturbance, the foam
//!   field and the caustics' grid ([`caustics`]) are brought to the
//!   tick's time in the `water fields` pass before the graph;
//! - after the depth prepass the surfaces are drawn into it (their normal,
//!   velocity, view depth and roughness: the screen's reflections trace
//!   them, the AO and the fog end at them), over a copy of the view depth
//!   of what lies under them (`under-depth`; without a prepass the main
//!   pass draws it from its own depth, [`under_depth`]), then shaded in the
//!   main pass over a copy of the frame drawn so far, which they refract;
//! - a body mirrors the scene by the screen's reflections over the
//!   reflection probes and the sky, or by the scene drawn again mirrored
//!   in it ([`reflection`]); the eye under a body sees its fog, the sun's
//!   shafts and Snell's window, and the waterline where the near plane
//!   crosses it ([`underwater`]).
//!
//! What a frame spends on it is a row of [`quality::WaterQuality`]
//! (`RenderQuality::water`). [`Water2d`]: a side-on body drawn in the
//! sprite order ([`two_d`]).

mod bind;
mod bodies;
mod body;
pub(crate) mod caustics;
mod disturbance;
mod draw;
mod extent;
pub(crate) mod fall;
mod fields;
pub(crate) mod foam;
mod medium;
mod mirror_depth;
mod mirror_tiles;
mod parted;
mod pipelines;
mod plunge;
mod prepare;
mod quality;
mod reflection;
mod river;
mod shore;
mod splash;
mod two_d;
mod under_depth;
mod underwater;
mod uniform;
pub(crate) mod waves;

pub use body::{
    LakeForm, LakeOutline, RiverForm, SeaForm, WAKE_TICKS, WaterBody, WaterCut, WaterForm,
    WaterHeights, WaterReflection, WaterShore, WaterWakes,
};
pub use medium::{WaterMedium, WaterOptics};
pub use two_d::Water2d;

pub(crate) use caustics::{caustic_buffer, caustic_layout_entry, caustics};
pub(crate) use draw::WaterDraw;
pub(crate) use extent::{in_view, seconds, surface, surface_height};
pub(crate) use mirror_depth::MirrorDepth;
pub(crate) use mirror_tiles::{MirrorTiles, MirrorTilesInputs};
pub(crate) use prepare::{Face, WaterFrame, WaterRenderer};
pub(crate) use quality::WaterQuality;
pub(crate) use reflection::{asks_planar, may_mirror, mirrored_camera, oblique, planar_auto};
pub(crate) use shore::{river_shores, shore_mask, shore_trains, shores};
pub(crate) use two_d::water_2d_strips;
pub(crate) use under_depth::UnderDepth;
pub(crate) use underwater::{Underwater, underwater, waterline};

type Compute = crate::deferred::Deferred<wgpu::ComputePipeline>;

fn compute_pipeline(
    device: &wgpu::Device,
    label: &'static str,
    layout: &wgpu::BindGroupLayout,
    module: wgpu::ShaderModule,
    entry: &'static str,
) -> Compute {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    Compute::from_compute_desc(
        device,
        crate::deferred::OwnedComputePipelineDesc {
            label: label.into(),
            layout: Some(layout),
            module,
            entry_point: entry.into(),
            overrides: Vec::new(),
        },
    )
}

/// The lit features the scene's water asks for (`pipeline_features.rs`):
/// the wetness of the shores and banks it laps and the caustics under a
/// body.
pub(crate) fn features(scene: &crate::RenderScene) -> crate::pipeline_features::Features {
    use crate::pipeline_features::Features;
    let water = &scene.world.water;
    Features::NONE
        .with(Features::WEATHER, !water.is_empty())
        .with(Features::CAUSTICS, water.iter().any(|w| w.caustics > 0.0))
}

/// The system's modules for [`crate::shader_sources`]: a label and its WGSL.
pub(crate) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add(
        "water surface",
        pipelines::surface_source(crate::pipeline_features::Features::NONE, false),
    );
    waves::shader_sources(add);
    foam::shader_sources(add);
    fall::shader_sources(add);
    disturbance::shader_sources(add);
    caustics::shader_sources(add);
    under_depth::shader_sources(add);
    mirror_depth::shader_sources(add);
    mirror_tiles::shader_sources(add);
}
