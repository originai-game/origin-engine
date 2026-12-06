//! The 2D lighting's pass (light2d.rs): the frame's 2D lights and their
//! shadows into the light map's strips, and their directions where the
//! sprites are shaded by normal maps.

use super::*;

pub(super) struct Light2dPass;

/// The 2D light map of a frame.
#[derive(Default)]
pub(super) struct Light2dFrame {
    /// Its size, its strips side by side; the graph's `lightmap`.
    pub size: (u32, u32),
    /// The light directions' target beside it (`lightdir`).
    pub lightdir: bool,
    /// The lights and occluders written for it.
    pub written: crate::light2d::Written2d,
}

/// A frame's 2D lighting.
pub(super) struct Light2dPlan {
    pub ambient: Vec3,
    /// The lights drawn into the map.
    pub lights: u32,
    /// The light map's size, its strips side by side.
    pub size: (u32, u32),
    /// The light directions' target beside the map (sprite_normals.rs).
    pub lightdir: bool,
}

impl Pass for Light2dPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Light2d,
        name: "light-2d",
        needs: Caps::NONE,
    };
    type State = light2d::Light2dRenderer;
    type Frame = Light2dFrame;
    /// The scene and the light map's strips (sprite_arenas.rs).
    type PlanIn<'a> = (&'a RenderScene, &'a crate::light2d::LightSlots);
    /// The scene, the camera, the views (which take the same lights) and
    /// the light map's strips.
    type UploadIn<'a> = (
        &'a RenderScene,
        &'a frame::CameraFrame,
        &'a [views::ViewPlan],
        &'a crate::light2d::LightSlots,
    );
    type BindIn<'f> = &'f RenderScene;
    type Plan<'f> = Light2dPlan;

    fn state(r: &Renderer) -> &Self::State {
        &r.lights_2d
    }

    /// The 2D light map's frame: its strips' size (made even without 2D
    /// lighting, at half the frame), and whether the lights' directions
    /// get a second target beside it (never without MRT: normal-mapped
    /// receivers are lit as flat ones).
    fn plan(r: &mut Renderer, (scene, light_slots): Self::PlanIn<'_>) -> Light2dFrame {
        let lightmap_scale = scene
            .sprite
            .lighting_2d
            .map_or(0.5, |l| l.resolution.clamp(0.25, 1.0));
        // The lights' directions beside the light map, for normal-mapped
        // receivers (sprite_normals.rs).
        // A second target beside the light map, blended its own way
        // (without MRT or independent blending, normal-mapped receivers
        // are lit as flat ones).
        let lightdir_on = scene.sprite.lighting_2d.is_some()
            && scene.has_texture_normals()
            && r.info.caps.contains(Caps::MRT | Caps::INDEPENDENT_BLEND);
        // The light map: its strips side by side (light2d.rs).
        let lightmap_size = light2d::strips_size(
            (
                ((r.width as f32 * lightmap_scale) as u32).max(1),
                ((r.height as f32 * lightmap_scale) as u32).max(1),
            ),
            light_slots.count(),
            r.device.limits().max_texture_dimension_2d,
        );
        Light2dFrame {
            size: lightmap_size,
            lightdir: lightdir_on,
            written: Default::default(),
        }
    }

    /// The 2D lights and occluders, as the camera sees them, those the
    /// cameras see within the budget (light2d.rs `select`).
    fn upload(
        r: &mut Renderer,
        frame: &mut Light2dFrame,
        (scene, cam, view_plans, light_slots): Self::UploadIn<'_>,
    ) {
        let views: Vec<Mat4> = view_plans.iter().map(|p| p.frame.view_proj).collect();
        frame.written = match scene.sprite.lighting_2d {
            Some(l) => r.lights_2d.write(
                &r.device,
                &r.queue,
                cam.view_proj,
                &views,
                &scene.sprite.lights_2d,
                &scene.sprite.occluders_2d,
                light_slots,
                l.shadow_angles,
            ),
            None => Default::default(),
        };
    }

    /// The light pass runs with the scene's 2D lighting.
    fn bind<'f>(
        _: &'f Renderer,
        frame: &'f mut Light2dFrame,
        scene: &'f RenderScene,
    ) -> Option<Light2dPlan> {
        scene.sprite.lighting_2d.map(|l| Light2dPlan {
            ambient: l.ambient,
            lights: frame.written.lights,
            size: frame.size,
            lightdir: frame.lightdir,
        })
    }

    /// The light directions are a second colour target, blended its own way.
    fn needs(plan: &Light2dPlan) -> Caps {
        if plan.lightdir {
            Caps::MRT | Caps::INDEPENDENT_BLEND
        } else {
            Caps::NONE
        }
    }

    fn encode<'f>(st: &Self::State, plan: &Light2dPlan, _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        let r = cx.ctx.r;
        st.encode(
            cx.encoder,
            r.graph.view(GraphTarget::Lightmap),
            r.graph.try_view(GraphTarget::Lightdir),
            plan.size,
            plan.ambient,
        );
        cx.stats.draw_calls += (plan.lights > 0) as u32;
    }
}
