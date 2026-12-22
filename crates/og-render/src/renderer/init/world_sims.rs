//! The 3D world's simulations and fluids made with the renderer: the
//! visual surfaces, garments, bodies and fluids where the device can
//! simulate them, the water, the vegetation's wind field and trample map
//! (where compute runs), the metaballs and the 3D fluids.

use super::*;

pub(super) struct WorldSimsInputs<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub flags: wgpu::DownlevelFlags,
    pub frame_layout: &'a wgpu::BindGroupLayout,
    pub off: pipeline_features::Features,
    pub samples: u32,
    pub pcss: bool,
}

pub(super) struct WorldSimsOutputs {
    pub surfaces: Option<surface::SurfacePipelines>,
    pub strands: Option<strands::StrandPipelines>,
    pub garments: Option<garment_gpu::Pipelines>,
    pub pre_skin: Option<crate::mesh::pre_skin::PreSkinPipelines>,
    pub visual: Option<visual_sim::VisualPipelines>,
    pub visual_fluids: Option<visual_fluid::VisualFluids>,
    pub water: OnDemand<water::WaterRenderer>,
    pub vegetation_compute: bool,
    pub wind_field: wind_field::WindFieldSim,
    pub trample: trample::Trample,
    pub metaballs: metaballs::MetaballRenderer,
    pub fluid3d: OnDemand<fluid3d::Fluid3dRenderer>,
}

impl Renderer {
    /// Makes the world's simulations, water and fluids.
    #[allow(clippy::too_many_lines)]
    pub(super) fn world_sims(
        WorldSimsInputs {
            device,
            queue,
            flags,
            frame_layout,
            off,
            samples,
            pcss,
        }: WorldSimsInputs<'_>,
    ) -> WorldSimsOutputs {
        let surfaces = flags
            .contains(wgpu::DownlevelFlags::COMPUTE_SHADERS)
            .then(|| surface::SurfacePipelines::new(device));
        let strands = surfaces
            .as_ref()
            .map(|_| strands::StrandPipelines::new(device, queue));
        let garments = surfaces
            .as_ref()
            .map(|_| crate::garment_gpu::Pipelines::new(device));
        let pre_skin = surfaces
            .as_ref()
            .map(|_| crate::mesh::pre_skin::PreSkinPipelines::new(device));
        let visual = surfaces
            .as_ref()
            .map(|_| crate::visual_sim::VisualPipelines::new(device));
        let visual_fluids = surfaces
            .as_ref()
            .map(|_| crate::visual_fluid::VisualFluids::new(device));
        // The water and the 3D fluids: made by the first frame with one
        // (OnDemand, the 3D world's engine module).
        let water = {
            let (device, queue, frame_layout) =
                (device.clone(), queue.clone(), frame_layout.clone());
            let compute = flags.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS);
            OnDemand::new(Box::new(move || {
                water::WaterRenderer::new(
                    &device,
                    &queue,
                    &frame_layout,
                    off,
                    samples,
                    compute,
                    pcss,
                )
            }))
        };
        // The vegetation's wind field (G2), simulated where compute runs.
        let vegetation_compute = flags.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS);
        let wind_field = crate::wind_field::WindFieldSim::new(device, vegetation_compute);
        // The grass trample map (G3), pressed where compute runs.
        let trample = crate::trample::Trample::new(device, vegetation_compute);
        let metaballs = metaballs::MetaballRenderer::new(
            device,
            frame_layout,
            &off.leave_out(FRAME_WGSL.to_string()),
            samples,
        );
        let fluid3d = {
            let (device, frame_layout) = (device.clone(), frame_layout.clone());
            OnDemand::new(Box::new(move || {
                fluid3d::Fluid3dRenderer::new(
                    &device,
                    &frame_layout,
                    &off.leave_out(fluid_shared_source()),
                    samples,
                )
            }))
        };
        WorldSimsOutputs {
            surfaces,
            strands,
            garments,
            pre_skin,
            visual,
            visual_fluids,
            water,
            vegetation_compute,
            wind_field,
            trample,
            metaballs,
            fluid3d,
        }
    }
}
