//! The cloud pass: the main camera's clouds, marched at half or a quarter
//! of the frame's size each way (RenderQuality::cloud_texel) into `clouds` (sky.wgsl `fs_clouds_low`). A frame that has
//! the frame before's marches one texel of each two by two into
//! `clouds.quarter` and resolves the history reprojected round it into
//! `clouds` (`fs_clouds_resolve`, clouds.rs `CloudsTemporal`), then copies
//! `clouds` into the history for the next. The main pass's
//! sky draws them from there over the sky at the frame's own size
//! (`fs_sky_look_low`, or over a grounded ground that takes shadows
//! sky_ground.wgsl `fs_sky_ground`): a march is the sky's whole cost, and a cloud has no
//! edge a pixel wide. No depth test spares the march a covered pixel as the
//! sky's own draw's did, so in a frame with a prepass it reads the frame's view depth
//! and skips the texels only covered pixels read (`clouds_covered`). Every tier draws it: a device that draws into one
//! colour target at a time draws each march and resolve twice, once into the colour and once into the depth
//! (clouds.rs `CloudsDraw`). A mirror marches its own the same way before it draws its sky (pass_reflection.rs). The
//! live sky's faces, the probes and the views march at their own pixels.

use super::*;

pub(super) struct CloudsPass;

impl CloudsPass {
    /// Clouds are a layer over any background, a grounded one's too
    /// (sky_ground.wgsl reads them as the sky does), except when no sky
    /// draws (camera plate, flat colour).
    pub(super) fn runs(scene: &RenderScene) -> bool {
        scene.atmosphere.clouds.is_some()
            && !scene.frame.plate.is_some_and(|p| p.active())
            && !scene
                .frame
                .plate_over
                .is_some_and(|p| p.active() && p.is_opaque_cover())
            && !matches!(scene.lighting.background(), Background::Color(_))
    }
}

impl Pass for CloudsPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Clouds,
        name: "clouds",
        needs: Caps::NONE,
    };
    type State = crate::clouds::CloudsLow;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    type BindIn<'f> = &'f RenderScene;
    type Plan<'f> = ();

    fn state(r: &Renderer) -> &Self::State {
        &r.sky.clouds_low
    }

    fn bind<'f>(_: &'f Renderer, _: &'f mut (), scene: &'f RenderScene) -> Option<()> {
        CloudsPass::runs(scene).then_some(())
    }

    fn encode<'f>(st: &Self::State, _: &(), _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        let r = cx.ctx.r;
        let t = &st.temporal;
        // The view depth's MIP chain when the frame builds it without a later
        // `WaterPrepass`, else the view depth itself, so clouds clip cleanly
        // against terrain, meshes and water (since `WaterPrepass` runs after
        // `DepthMips` and updates `LinDepth` with water surfaces).
        let depth = (!r.graph.order().contains(&FramePass::WaterPrepass))
            .then(|| r.graph.depth_mips_view())
            .flatten()
            .or_else(|| r.graph.try_view(GraphTarget::LinDepth));
        let mut depth_cache = t.depth_cache.borrow_mut();
        let march_group: &wgpu::BindGroup = match depth {
            Some(depth) => depth_cache.get_or_insert_with(depth.clone(), || {
                r.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("clouds low depth"),
                    layout: &t.depth,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(depth),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: t.uniform.as_entire_binding(),
                        },
                    ],
                })
            }),
            None => &t.march_group,
        };
        let target = r.graph.view(GraphTarget::Clouds);
        let target_depth = r.graph.view(GraphTarget::CloudsDepth);
        let quarter = r.graph.view(GraphTarget::CloudsQuarter);
        let quarter_depth = r.graph.view(GraphTarget::CloudsQuarterDepth);
        let (history, history_view) = t.history();
        let (history_depth, history_depth_view) = t.history_depth();
        let (Some(march), Some(resolve)) = (
            if depth.is_some() {
                &st.march_depth
            } else {
                &st.march
            }
            .get(),
            st.resolve.get(),
        ) else {
            crate::clouds::CloudsDraw::clear(cx.encoder, [target, target_depth]);
            return;
        };
        if t.reproject {
            // One texel of each two by two marched, then the history reprojected round it.
            cx.stats.draw_calls += crate::clouds::CloudsDraw::draw(
                &march,
                cx.encoder,
                [quarter, quarter_depth],
                [
                    Some(cx.frame_bind_group),
                    Some(cx.sky_group),
                    Some(march_group),
                ],
                "clouds",
            );
            let mut resolve_cache = t.resolve_cache.borrow_mut();
            let resolve_group = resolve_cache.get_or_insert_with(
                (
                    quarter.clone(),
                    quarter_depth.clone(),
                    history_view.clone(),
                    history_depth_view.clone(),
                ),
                || {
                    r.device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("clouds low resolve"),
                        layout: &t.resolve,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: t.uniform.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: wgpu::BindingResource::TextureView(quarter),
                            },
                            wgpu::BindGroupEntry {
                                binding: 4,
                                resource: wgpu::BindingResource::TextureView(history_view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 5,
                                resource: wgpu::BindingResource::TextureView(quarter_depth),
                            },
                            wgpu::BindGroupEntry {
                                binding: 6,
                                resource: wgpu::BindingResource::TextureView(history_depth_view),
                            },
                        ],
                    })
                },
            );
            cx.stats.draw_calls += crate::clouds::CloudsDraw::draw(
                &resolve,
                cx.encoder,
                [target, target_depth],
                [Some(cx.frame_bind_group), None, Some(resolve_group)],
                "clouds resolve",
            );
        } else {
            cx.stats.draw_calls += crate::clouds::CloudsDraw::draw(
                &march,
                cx.encoder,
                [target, target_depth],
                [
                    Some(cx.frame_bind_group),
                    Some(cx.sky_group),
                    Some(march_group),
                ],
                "clouds",
            );
        }
        // The next frame's color and depth history.
        cx.encoder.copy_texture_to_texture(
            target.texture().as_image_copy(),
            history.as_image_copy(),
            history.size(),
        );
        cx.encoder.copy_texture_to_texture(
            target_depth.texture().as_image_copy(),
            history_depth.as_image_copy(),
            history_depth.size(),
        );
        t.commit();
    }
}
