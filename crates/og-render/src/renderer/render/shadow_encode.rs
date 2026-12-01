//! How one shadow layer is encoded: a cascade's, the weather shelter
//! map's or a local light's face, each drawing its casters as its cache
//! plan says.

use super::*;

impl DrawCtx<'_> {
    /// One shadow layer: a cascade or a local light's face, as its plan
    /// (shadow_cache.rs) says: its static casters, their copy into the
    /// layer's kept texture (shadow_keep.rs), then that put back with
    /// its dynamic casters over it. `target`: the live array, the
    /// layer's index in it and the depth buffer, which are saved. `all_casters`: false for the weather occlusion
    /// map, which takes only what stands still for its key
    /// (weather::shelter_key): no skinned casters, no scattered copies
    /// (grass must not keep the ground under it dry). `shadow_kind`: whether
    /// this layer holds cascade clip depth or local radial distance
    /// (shadow_target.rs).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn shadow_pass(
        &self,
        encoder: &mut crate::Encoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        target: (&wgpu::Texture, u32, &wgpu::Texture),
        slot: usize,
        lists: &[DrawList; 2],
        plan: crate::shadow_cache::Plan,
        frustum: &Frustum,
        view: u32,
        stats: &mut FrameStats,
        all_casters: bool,
        shadow_kind: ShadowTarget,
        // How far from the camera the pass's receivers lie (a cascade's
        // `reach`): grass farther than its shadow reaches stays out.
        reach: f32,
    ) {
        let &DrawCtx {
            r,
            batches,
            culled_gpu,
            skinned_gpu,
            terrain_indices,
            terrain_draws,
            scatter_batches,
            grass_frame,
            shadow_skinned,
            skinned_batches,
            terrain_casters,
            ..
        } = self;
        stats.shadow_passes += 1;
        stats.shadow_cached += plan.cached() as u32;
        // Static geometry cached in `KeptLayer`: clustered meshlets and
        // terrain levels (drawn during `plan.draw_static` and NOT redrawn in
        // dynamic overlay passes).
        let draw_static_rest = |pass: &mut crate::gpu::bundle::Draws, stats: &mut FrameStats| {
            if view > 0
                && let Some(m) = r.visibility.meshlet.as_ref()
            {
                stats.draw_calls += m.draw_shadow(pass, batches, view, |b| {
                    &r.cache.materials[b.material].bind_group
                });
            }
            if let Some(indices) = terrain_indices
                && terrain_casters
            {
                let (n, _) = terrain::draw_levels(
                    pass,
                    terrain_draws,
                    indices,
                    terrain::TerrainPass::Shadow,
                    frustum,
                    None,
                );
                stats.draw_calls += n;
                stats.terrain_shadow_draws += n;
            }
        };
        // Dynamic casters drawn over `KeptLayer` (or alongside static in a
        // single uncached pass): skinned characters, scattered foliage/props,
        // and grass blades.
        let draw_dynamic_rest = |pass: &mut crate::gpu::bundle::Draws, stats: &mut FrameStats| {
            if !all_casters {
                return;
            }
            let g = lists[0].indirect.or(lists[1].indirect);
            let n = self.draw_skinned(
                pass,
                skinned_batches,
                false,
                1,
                2,
                shadow_skinned,
                None,
                None,
                g,
            );
            stats.draw_calls += n;
            if !(skinned_gpu && g.is_some()) {
                stats.shadow_casters += skinned_batches
                    .iter()
                    .filter(|b| !b.transparent && b.cast)
                    .map(|b| b.count)
                    .sum::<u32>();
            }
            let (n, _) = r.world.scatter.get().map_or(Default::default(), |x| {
                x.draw(
                    pass,
                    scatter::ScatterPass::Shadow,
                    scatter_batches,
                    |m| self.scatter_material(m),
                    |m| self.scatter_mesh(m),
                    |c, r| frustum.intersects_sphere(c, r),
                    None,
                    None,
                    false,
                    false,
                    None,
                    self.card_source(g),
                )
            });
            stats.draw_calls += n;
            if slot < grass::SHADOW_CASCADES {
                stats.draw_calls += r.world.grass.get().map_or(Default::default(), |x| {
                    x.draw(pass, grass::GrassPass::Shadow, grass_frame, None, reach)
                });
            }
        };
        let kept = || {
            let layer = r.shadows.shadow_cache_maps[slot].as_ref();
            r.shadows
                .shadow_keep
                .as_ref()
                .zip(layer)
                .expect("made for its plan")
        };
        // One pass into the cleared layer: the kept static casters put
        // back first (`over_kept`), then `list`, static rest (`draw_static_rest`)
        // and/or dynamic rest (`draw_dynamic_rest`).
        let draw = |encoder: &mut crate::Encoder,
                    list: Option<&DrawList>,
                    static_rest: bool,
                    dynamic_rest: bool,
                    over_kept: bool,
                    keep_depth: bool,
                    stats: &mut FrameStats| {
            let mut pass = shadow_target(encoder, color, depth, keep_depth);
            let part = (
                if all_casters {
                    "shadow"
                } else {
                    "shadow (shelter)"
                },
                (slot as u32) << 3
                    | (over_kept as u32) << 2
                    | (static_rest as u32) << 1
                    | dynamic_rest as u32,
            );
            let target = Target::of(&[Some(color)], Some((depth, false)));
            let (_, played) =
                r.bundles
                    .play(&r.device, &mut pass, part, &target, r.frame_index, |d| {
                        if over_kept {
                            let (keep, layer) = kept();
                            keep.put_back(d, layer, shadow_kind);
                        }
                        let Some(list) = list else { return };
                        d.set_bind_group(
                            0,
                            &r.shadows.shadow_bind_group,
                            &[(slot as u64 * SHADOW_SLOT_STRIDE) as u32],
                        );
                        r.frame_draw_list(DrawListInputs {
                            pass: d,
                            list,
                            lit: false,
                            current: &mut None,
                            physical_fx: None,
                            probes: None,
                            fx: None,
                            batches,
                            culled_gpu,
                            fx_lean_of: &|fx: &wgpu::BindGroup| self.fx_lean_of(fx),
                            oit: None,
                        });
                        stats.draw_calls += list.ranges.len() as u32;
                        if static_rest {
                            draw_static_rest(d, stats);
                        }
                        if dynamic_rest {
                            draw_dynamic_rest(d, stats);
                        }
                        stats.shadow_casters += list.instances;
                    });
            played.count(stats);
        };
        if plan.draw_static {
            // Static pass: includes static instances, static meshlets, and
            // terrain (plus dynamic casters when uncached `plan.single()`).
            let keep_depth = plan.save && kept().1.keeps_depth();
            draw(
                encoder,
                Some(&lists[0]),
                true,
                plan.single(),
                false,
                keep_depth,
                stats,
            );
        }
        if plan.save {
            kept().1.save(encoder, target);
        }
        // Dynamic overlay pass: restores kept static shadow (which already
        // contains static meshlets & terrain) and draws ONLY dynamic casters.
        if plan.over_kept() {
            draw(encoder, Some(&lists[1]), false, true, true, false, stats);
        } else if plan.restore {
            draw(encoder, None, false, false, true, false, stats);
        }
    }
}
