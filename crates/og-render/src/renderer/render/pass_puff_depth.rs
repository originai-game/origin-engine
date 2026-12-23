//! The puffs' optical depth towards the sun (particles/puff_depth.rs): the
//! frame's medium billboards drawn from the sun where the particles' pass
//! left them, before every pass that takes the sun's light. A frame whose
//! puffs cast nothing has no such pass, and its uniform says so.

use super::*;
use crate::particles::puff_depth::{self, Fit};
use particles_gpu::{ParticleFrame, ParticlePart};

pub(super) struct PuffDepthPass;

#[derive(Clone, Copy)]
pub(super) struct PuffDepthInputs<'a> {
    pub scene: &'a RenderScene,
    pub particles: &'a ParticleFrame,
    pub to_light: Vec3,
    /// Whether the sun casts shadows this frame.
    pub shadows: bool,
}

/// Where this frame's map lies; none when no puff casts.
#[derive(Default)]
pub(super) struct PuffDepthFrame {
    pub fit: Option<Fit>,
}

impl PuffDepthFrame {
    /// The frame uniform's rows.
    pub fn rows(&self) -> [[f32; 4]; 4] {
        self.fit.as_ref().map_or([[0.0; 4]; 4], |f| f.rows)
    }
}

pub(super) struct PuffDepthPlan<'f> {
    particles: &'f ParticleFrame,
    fit: &'f Fit,
    mask: u32,
}

impl Pass for PuffDepthPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::PuffDepth,
        name: "puff-depth",
        needs: Caps::COMPUTE.union(Caps::MRT),
    };
    type State = Particles;
    type Frame = PuffDepthFrame;
    type PlanIn<'a> = PuffDepthInputs<'a>;
    type UploadIn<'a> = ();
    type BindIn<'f> = (&'f RenderScene, &'f ParticleFrame);
    type Plan<'f> = PuffDepthPlan<'f>;

    fn state(r: &Renderer) -> &Self::State {
        &r.particles
    }

    fn plan(r: &mut Renderer, input: PuffDepthInputs<'_>) -> PuffDepthFrame {
        let PuffDepthInputs {
            scene,
            particles,
            to_light,
            shadows,
        } = input;
        if !shadows || !r.runs(FramePass::PuffDepth) || !puff_depth::wanted(scene) {
            return PuffDepthFrame::default();
        }
        let gpu = &mut r.particles.gpu;
        let fit = puff_depth::fit(
            gpu.puff_boxes(particles, scene.frame.camera_layers),
            to_light,
            scene.frame.camera.position,
            scene.frame.origin,
        );
        if let Some(fit) = &fit {
            let map = &r.sky.cloud_shadow.view;
            gpu.ensure_puffs(&r.device, particles, scene.shaders(), map);
            gpu.puffs.as_ref().expect("made above").write(&r.queue, fit);
        }
        PuffDepthFrame { fit }
    }

    fn bind<'f>(
        _: &'f Renderer,
        frame: &'f mut PuffDepthFrame,
        (scene, particles): (&'f RenderScene, &'f ParticleFrame),
    ) -> Option<PuffDepthPlan<'f>> {
        frame.fit.as_ref().map(|fit| PuffDepthPlan {
            particles,
            fit,
            mask: scene.frame.camera_layers,
        })
    }

    fn encode<'f>(
        st: &Self::State,
        plan: &PuffDepthPlan<'f>,
        _: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        let r = cx.ctx.r;
        let puffs = st.gpu.puffs.as_ref().expect("made with the frame's fit");
        if !puffs.ready() {
            return;
        }
        let groups = &r.rw.cache.sprite_groups;
        let white = &r.post.white;
        let clear = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        // The planes' draw reads the span the first left.
        let steps = [
            (false, white, vec![clear(&puffs.span)]),
            (true, &puffs.span, puffs.planes.iter().map(clear).collect()),
        ];
        for (planes, span, targets) in steps {
            let group = st.gpu.draw_group_of(&r.device, &puffs.view, span, white);
            let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("puff depth"),
                color_attachments: &targets,
                ..Default::default()
            });
            pass.set_bind_group(0, cx.frame_bind_group, &[]);
            cx.stats.draw_calls += st.gpu.draw(
                &mut pass,
                plan.particles,
                1,
                &group,
                plan.mask,
                false,
                Some(&plan.fit.frustum),
                ParticlePart::Sun { planes },
                |_| None,
                |t: Option<TextureHandle>| match t {
                    None => &r.sprite.white_sprite_group,
                    Some(t) => groups[t.index()].as_ref().expect("made before the pass"),
                },
                |_| None,
            );
        }
        puffs.pack(cx.encoder);
    }
}
