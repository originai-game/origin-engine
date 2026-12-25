//! The volumetric fog's froxel pass (volumetric.rs): the fog's in-scattered
//! light, in compute, into the frustum's grid the main pass applies, and
//! the light grid the effects' lit media read (froxel_light.rs).

use super::*;

pub(super) struct VolumetricPass;

impl Pass for VolumetricPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Volumetric,
        name: "volumetric",
        needs: Caps::COMPUTE,
    };
    type State = crate::volumetric::Volumetric;
    /// Whether the froxel pass runs.
    type Frame = bool;
    /// The frame's medium, whether its effects read the light grid (above
    /// water: `FrameEffects::froxel_light`), the scene, the previous
    /// view-projection, perspective flag and apply target samples.
    type PlanIn<'a> = (
        Option<&'a crate::volumetric::Medium>,
        bool,
        &'a RenderScene,
        Mat4,
        bool,
        u32,
    );
    type UploadIn<'a> = ();
    type BindIn<'f> = ();
    type Plan<'f> = ();

    fn state(r: &Renderer) -> &Self::State {
        &r.volumetric
    }

    /// The frame's medium (both methods: the main pass applies the
    /// raymarched one itself) and the light grid (the froxel grid's alone,
    /// for a perspective view, where the effects' quality is above low),
    /// and whether the froxel pass runs.
    fn plan(
        r: &mut Renderer,
        (medium, light, scene, prev_view_proj, perspective, samples): Self::PlanIn<'_>,
    ) -> bool {
        let light = light
            && perspective
            && scene.frame.quality.effects > crate::QualityPreset::Low
            && r.volumetric.method == VolumetricMethod::Froxel;
        if medium.is_none() && !light {
            return false;
        }
        let spot_list: Vec<u8> = r
            .lights
            .clusters
            .kept
            .iter()
            .enumerate()
            .filter_map(|(gpu_idx, &scene_idx)| {
                matches!(
                    scene.lighting.lights[scene_idx].kind,
                    LightKind::Spot { .. }
                )
                .then_some(gpu_idx as u8)
            })
            .collect();
        let air = r.volumetric.air(
            scene,
            r.temporal.history.previous_wind,
            r.world.wind_field.grids()[0],
        );
        r.volumetric.prepare(
            &r.device,
            &r.queue,
            &r.shared.frame_layout,
            (medium, light),
            (
                &scene.atmosphere.fog_volumes,
                scene.frame.camera.position,
                air,
            ),
            (r.width, r.height),
            samples,
            (r.temporal.frame_index, r.phase()),
            &scene.frame.quality,
            prev_view_proj,
            perspective && !scene.frame.camera_cut,
            &spot_list,
        );
        r.volumetric.method == VolumetricMethod::Froxel
    }

    fn bind<'f>(_: &'f Renderer, froxels: &'f mut bool, _: ()) -> Option<()> {
        froxels.then_some(())
    }

    fn encode<'f>(st: &Self::State, _: &(), _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        let r = cx.ctx.r;
        st.encode_froxels(
            &r.device,
            cx.encoder,
            &r.lights.frame_buffer,
            (
                &r.shadows.atlas.array_view,
                &r.shadows.compare,
                &r.shadows.cookies.view,
                &r.shadows.atlas.pages.table,
            ),
            &r.lights.light_tables,
            &crate::volumetric::FroxelAmbient {
                sampler: &r.lights.ibl.views().sampler,
                probes: &r.lights.field.buffer,
                moments: &r.lights.field.moments.view,
            },
            (&r.lights.caustic_grid, &r.sky.cloud_shadow.view),
        );
    }
}
