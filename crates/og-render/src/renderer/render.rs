//! Frame rendering.

use super::*;
use crate::gpu::bundle::{Encode, Target};
use crate::graph::{GraphTarget, PreGraphPredicates, PreGraphRuntimeFlags};

mod overlay_setup;

mod prepare_pipelines;
use prepare_pipelines::PrepareFramePipelinesInputs;

mod crowd_cards;
mod draw_skinned;
use draw_skinned::DrawSkinnedInputs;

mod draw_list;
use draw_list::{Bound, BoundIndex, BoundVertex, DrawListInputs};

mod draw_sprites;

mod draw_strips;
use draw_strips::StripPart;

mod draw_glow;

mod draw_reactive;

mod stylise_uniforms;

mod post_uniforms;
use post_uniforms::{FramePostHistory, WriteFramePostUniformsInputs};

mod pass_probes;
use pass_probes::{ProbesBindIn, ProbesIn, ProbesPass};

mod pass_view;
use pass_view::{ViewBindIn, ViewIn, ViewPass};

mod pass_prepass;
use pass_prepass::{PrepassPass, PrepassPlan};

mod pass_water;
use pass_water::{WaterPrepassPass, WaterPrepassPlan};

mod pass_reflection;
use pass_reflection::{ReflectionBindIn, ReflectionIn, ReflectionPass};

mod main_coalesce;
pub use main_coalesce::{MainSplitInputs, MainSplitPlan, MainTargetConfig};
mod pass_oit;
use pass_oit::BlendedPart;
mod pass_main;
use pass_main::{MainPass, MainPlan};
mod pass_diffusion;
mod pass_transmission;

mod view_culling;

mod camera;

mod draw_ctx;
mod schedule;
mod shadow_encode;
use schedule::{PassDesc, Timed};
mod pass;
use pass::{CullFrame, EncodeCx, FrameCulling, FramePlans, ListsMoved, Pass, PassFrames};
mod pass_coat_light;
mod pass_gi_probes;
mod pass_grass_light;
use draw_ctx::DrawCtx;
use pass_coat_light::CoatLightPass;
use pass_gi_probes::GiProbesPass;
use pass_grass_light::GrassLightPass;
mod pass_live_sky;
use pass_live_sky::LiveSkyPass;
mod pass_clouds;
use pass_clouds::CloudsPass;
mod pass_volumetric;
use pass_volumetric::VolumetricPass;
mod pass_aerial;
use pass_aerial::AerialPass;
mod pass_seams;
use pass_seams::SeamTilesPass;
mod pass_ssr;
use pass_ssr::SsrPass;
mod pass_light_2d;
use pass_light_2d::{Light2dFrame, Light2dPass};
mod pass_metaballs;
use pass_metaballs::MetaballsPass;
mod pass_fluid_3d;
use pass_fluid_3d::Fluid3dPass;
mod pass_particles;
pub(crate) use pass_particles::Particles;
use pass_particles::{ParticlesPass, ParticlesPlan};
mod pass_puff_depth;
use pass_puff_depth::{PuffDepthInputs, PuffDepthPass};
mod pass_far_shadow;
mod pass_shadows;
mod pre_graph;
use pass_far_shadow::{FarIn, FarShadowPass};
use pass_shadows::{
    CascadeIn, CascadePass, Casters, GroundHeightsPass, LeePass, LocalFacePass, ShelterPass,
};
mod pass_glow;
use pass_glow::GlowPass;
mod pass_custom_post;
use pass_custom_post::{CustomPostPass, CustomPostPlan};
mod frame_visibility;
use frame_visibility::FrameVisibility;
mod instance_uploads;
use instance_uploads::InstanceUploadInputs;
mod gpu_cull_stage;
use gpu_cull_stage::GpuCullInputs;
mod sprite_arenas;
use sprite_arenas::SpriteArenaInputs;
mod world_prepare;
use world_prepare::PrepareWorldInputs;
mod lights_stage;
use lights_stage::PrepareLightsInputs;
mod instances_stage;
use instances_stage::UploadInstancesInputs;
mod uploads_stage;
use uploads_stage::UploadFrameInputs;
mod frame_uniform;
use frame_uniform::WriteFrameUniformsInputs;
mod sun_and_post;
use sun_and_post::WriteSunAndPostInputs;
mod fx_uniform;
use fx_uniform::WriteFxUniformsInputs;
mod view_uniforms;
use view_uniforms::{WriteViewUniformsInputs, WriteViewUniformsOutputs};
mod effects;
use effects::{DecideEffectsInputs, FrameEffects};
mod water_fluids;
use water_fluids::PrepareWaterAndFluidsInputs;
mod oit_frame;
use oit_frame::PlanOitFrameInputs;
mod sprite_groups;
use sprite_groups::PrepareSpriteGroupsInputs;
mod shadow_inputs;
use shadow_inputs::PrepareShadowInputsInputs;
mod culling_plan;
use culling_plan::PlanCullingInputs;
mod camera_lists;
use camera_lists::PlanCameraListsInputs;
mod pass_list;
use pass_list::PassListInputs;
mod stylise_frame;
use stylise_frame::PrepareFrameStyliseInputs;
mod fsr_frame;
mod post_resources;
use fsr_frame::PrepareFsrInputs;
mod graph_prepare;
use graph_prepare::PrepareGraphInputs;
mod frame_stats;
use frame_stats::{FrameStatsInputs, FrameStatsOutputs};
mod fx_groups;
mod pre_graph_stage;
use pre_graph_stage::PreGraphInputs;
mod frame_binds;
use frame_binds::BindFrameInputs;
mod after_graph;
use after_graph::{
    FinishedFrame, HdrOutputPass, OverlayPass, OverlayPlan, ViewportViewsPass, ViewportViewsPlan,
};
mod submit_frame;
use submit_frame::SubmitFrameInputs;
mod skinned_pipelines;
use skinned_pipelines::SkinnedPipelines;
mod execute;
use execute::GraphRun;
#[path = "../graph/blackboard.rs"]
mod blackboard;
use blackboard::{CullWorldBoard, EffectsBoard, ScenePrepBoard, UploadGraphBoard};
mod draw_frame;
mod frame_stages;
#[path = "../graph/nodes/mod.rs"]
mod graph_nodes;
use frame_stages::Stages;
mod setup;

/// A shadow pass's target: one layer of the shadow atlas (or the ground's
/// height map), depth alone. A whole view (a cascade's, a map's) clears
/// its layer; a local light's tile loads it (other lights' tiles share
/// it) and clears its own square first (shadow_keep.rs `clear`).
fn shadow_target<'e>(
    encoder: &'e mut crate::Encoder,
    layer: &wgpu::TextureView,
    whole: bool,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("shadow"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: layer,
            depth_ops: Some(wgpu::Operations {
                load: if whole {
                    wgpu::LoadOp::Clear(1.0)
                } else {
                    wgpu::LoadOp::Load
                },
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// Contact shadows (contact.wgsl, `FxPost::contact` row 3):
/// Bend Studio's recommended defaults (third_party/bend-sss): every pixel a
/// slab 0.5 % of its depth to the far plane thick, an edge where two
/// neighbours' depths differ by 2 %, a contrast of 4, 60 samples (the
/// shadow's reach in pixels).
const CONTACT_PARAMS: [f32; 4] = [0.005, 0.02, 4.0, 60.0];

/// A paint canvas's mean height and spread (standard deviation), its red
/// channel in linear light, so the watercolour wash reads any canvas's
/// relief in units of its own grain (stylise.wgsl `paper_relief`).
fn canvas_stats(t: &TextureData) -> [f32; 2] {
    let decode = |v: u8| {
        let c = f64::from(v) / 255.0;
        match t.color_space {
            ColorSpace::Srgb => og_core::color::srgb_to_linear_f64(c),
            ColorSpace::Linear => c,
        }
    };
    let n = (t.rgba.len() / 4).max(1) as f64;
    let (sum, sum2) = t
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .fold((0.0, 0.0), |(s, s2), p| {
            let v = decode(p[0]);
            (s + v, s2 + v * v)
        });
    let mean = sum / n;
    [mean as f32, (sum2 / n - mean * mean).max(0.0).sqrt() as f32]
}

impl Renderer {
    /// Whether the frame's instances are culled on the GPU as far as the
    /// device goes (the frame may still cull on the CPU: an empty frame,
    /// buffers over the device's limits).
    pub(crate) fn gpu_culls(&self) -> bool {
        self.rw.visibility.indirect
    }

    /// Whether `scene`'s clustered meshes draw on the meshlet path: culled
    /// on the GPU, with the storage its vertex stage pulls clusters from
    /// (the tiers without it draw them as other meshes).
    pub(crate) fn meshlets(&self, scene: &RenderScene) -> bool {
        self.gpu_culls() && self.info.caps.contains(Caps::VERTEX_STORAGE) && scene.objects.meshlets
    }
}
