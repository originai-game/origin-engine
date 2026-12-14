//! Cohesive per-frame blackboard structs decomposing the 1,788-line
//! `draw_frame.rs` orchestrator across modular render node stages.

use super::*;
use std::collections::HashMap;

/// Stage 1 outputs: batches, crowds, skinned culling, camera, reflections,
/// and secondary view/probe culling plans.
pub(super) struct ScenePrepBoard {
    pub pixel: Option<crate::PixelFit>,
    pub probe_frame: probes::ProbeFrame,
    pub active_probes: Vec<ReflectionProbe>,
    pub batches: Vec<Batch>,
    pub ahead: Vec<Batch>,
    pub transforms: Vec<instances::GpuTransform>,
    pub spheres: Vec<(Vec3, f32)>,
    pub submission: Vec<u32>,
    pub origins: Vec<u32>,
    pub sphere_box: Option<(Vec3, Vec3)>,
    pub sorted_serial: u64,
    pub sorted_changed: Option<Vec<u32>>,
    pub sorted_still: bool,
    pub objects_moved: bool,
    pub sorted_content: u64,
    pub debris_instances: HashMap<u32, (usize, Mat4)>,
    pub crowd_frame: crate::crowd::CrowdFrame,
    pub crowd_previous: Option<u32>,
    pub crowd_gpu: bool,
    pub cpu_cards: (Vec<(u32, u32, u32)>, Vec<crate::skin::SkinnedInstanceGpu>),
    pub skinned: SkinnedFrame,
    pub skinned_batches: Vec<Batch>,
    pub skinned_plain: usize,
    pub skinned_visible: Vec<Batch>,
    pub skinned_culled: u32,
    pub skinned_data: Vec<crate::skin::SkinnedInstanceGpu>,
    pub joint_matrices: Vec<[[f32; 4]; 4]>,
    pub prev_joint_matrices: Vec<[[f32; 4]; 4]>,
    pub skinned_motion: Option<bool>,
    pub skinned_section: u32,
    pub joints_drawn: u32,
    pub palette_slots: usize,
    pub aspect: f32,
    pub temporal: bool,
    pub camera: Camera,
    pub cam: frame::CameraFrame,
    pub view_frustum: Frustum,
    pub taa: bool,
    pub smaa_t2x: bool,
    pub volumetric_fog: Option<crate::volumetric::Medium>,
    pub underwater: Option<water::Underwater>,
    pub reflections: Vec<camera::PlanarReflection>,
    pub view_plans: Vec<views::ViewPlan>,
    pub view_skinned: Vec<Vec<Batch>>,
    pub probe_faces: Vec<[frame::CameraFrame; 6]>,
    pub probe_skinned: Vec<Vec<Batch>>,
}

/// Stage 2 outputs: particles, frame effects, pipeline warming, overlay,
/// lines, sprite/strip arenas, and OIT planning.
pub(super) struct EffectsBoard {
    pub particle_frame: particles_gpu::ParticleFrame,
    pub effects: FrameEffects,
    pub face_fluid: bool,
    pub face_depth: bool,
    pub object_space: bool,
    pub kept_key: Option<overlay::KeptOverlay>,
    pub overlay_frame: Option<overlay::OverlayFrame>,
    pub overlay_fresh: bool,
    pub color_filter: Option<og_draw::ColorFilter>,
    pub routed: bool,
    pub line_frame: lines::LineFrame,
    pub arenas: sprite_arenas::SpriteArenas,
    pub oit: oit_frame::PlanOitFrameOutputs,
    pub lut_index: Option<usize>,
    pub glow: bool,
}

/// Stage 3 outputs: shadow inputs, GPU/CPU culling plans, camera draw lists,
/// transmission, world (terrain/scatter/grass), and local lights.
pub(super) struct CullWorldBoard {
    pub previous_valid: bool,
    pub sorted: u32,
    pub shadow_inputs: shadow_inputs::PrepareShadowInputsOutputs,
    pub cull: culling_plan::PlanCullingOutputs,
    pub main_list: DrawList,
    pub blended_list: DrawList,
    pub culled: u32,
    pub oit_mode: Option<oit::Oit>,
    pub water_blur: bool,
    pub transmission: bool,
    pub frame_cull: FrameCulling,
    pub world_frame: world_prepare::PrepareWorldOutputs,
    pub to_light: Vec3,
    pub sun_contact: bool,
    pub lights_frame: lights_stage::PrepareLightsOutputs,
}

/// Stage 4 outputs: instance/skinned/sprite/UI uploads, frame/fx/view/post
/// uniforms, compiled render graph, surface frame, and water/fluids prep.
pub(super) struct UploadGraphBoard {
    pub instance_uploads: instances_stage::UploadInstancesOutputs,
    pub frame_uniforms: frame_uniform::WriteFrameUniformsOutputs,
    pub fx_frame: fx_uniform::WriteFxUniformsOutputs,
    pub hdr_curve: [f32; 4],
    pub viewport_format: wgpu::TextureFormat,
    pub gi_copy: bool,
    pub taa_blend: bool,
    pub slot: usize,
    pub gtao: bool,
    pub written_2d: crate::light2d::Written2d,
    pub lights_2d: u32,
    pub fsr: bool,
    pub surface_frame: Option<(
        wgpu::SurfaceTexture,
        wgpu::TextureView,
        Option<wgpu::TextureView>,
    )>,
    pub water_fluids: water_fluids::PrepareWaterAndFluidsOutputs,
}
