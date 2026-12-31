//! How one shadow view is encoded: a cascade's, the far static view's,
//! the weather shelter map's, the ground's height map's or a local light's
//! tile, each drawing its casters as its cache plan says.

use super::*;

/// Which casters a shadow view draws besides its lists' batches.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Casting {
    /// Every caster: a cascade's or a local light's view.
    Every,
    /// What stands still for its map's key (shadow_inputs.rs):
    /// no skinned casters or scattered copies in the ground height map.
    Still,
    /// Static surfaces and tree crowns, excluding grass and characters.
    Shelter,
    /// The static casters past the cascades (shadow_fit.rs `fit_far`): the
    /// clustered ones beside the lists', not the terrain (its horizon map
    /// shades it there) nor the scattered copies (listed only within the
    /// cascades' reach).
    Far,
}

/// Where a shadow pass draws: a layer's view (an atlas layer, the ground's
/// height map) and, for a local light's tile or a view the rain sways to
/// (weather/shelter.rs `quarter`), its square in it; a pass
/// without one clears its whole layer.
pub(super) struct ShadowView<'a> {
    pub layer: &'a wgpu::TextureView,
    pub square: Option<[u32; 4]>,
    /// For a view that keeps a part of itself alone (weather/shelter.rs
    /// `Held`), the squares put back and drawn over; what lies round them
    /// stays as it is.
    pub parts: Option<[[u32; 4]; 2]>,
}

impl DrawCtx<'_> {
    /// One shadow view: its static casters, their save into the view's kept
    /// texture (shadow_keep.rs), then that put back with its dynamic
    /// casters over it, as its plan (shadow_cache.rs) says, of the casters
    /// `casting` names.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn shadow_pass(
        &self,
        encoder: &mut crate::Encoder,
        target: ShadowView<'_>,
        slot: usize,
        lists: &[DrawList; 2],
        plan: crate::shadow_cache::Plan,
        frustum: &Frustum,
        // Each list's meshlet view (0: none).
        views: [u32; 2],
        stats: &mut FrameStats,
        casting: Casting,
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
        // The sun's cascade this pass draws (`None`: a local light's face).
        let cascade = (slot < crate::frame::CASCADES).then_some(slot as u32);
        // A list's clustered casters.
        let draw_clusters =
            |pass: &mut crate::gpu::bundle::Draws, view: u32, stats: &mut FrameStats| {
                if view > 0
                    && let Some(m) = r.rw.visibility.meshlet.as_ref()
                {
                    stats.draw_calls += m.draw_shadow(pass, batches, view, |b| {
                        &r.rw.cache.materials[b.material].bind_group
                    });
                }
            };
        // Static geometry cached in `KeptLayer`: still covers and terrain
        // levels (drawn during `plan.draw_static` and NOT redrawn in dynamic
        // overlay passes).
        let draw_static_rest = |pass: &mut crate::gpu::bundle::Draws, stats: &mut FrameStats| {
            // The still covers' copies: static casters, kept with the terrain.
            if matches!(casting, Casting::Every | Casting::Shelter) {
                let (n, _) = r.world.scatter.get().map_or(Default::default(), |x| {
                    x.draw_shadow(
                        pass,
                        scatter_batches,
                        |m| self.scatter_material(m),
                        |m| self.scatter_mesh(m),
                        |c, r| frustum.intersects_sphere(c, r),
                        self.card_source(None),
                        (cascade, (casting == Casting::Every).then_some(true)),
                    )
                });
                stats.draw_calls += n;
            }
            if let Some(indices) = terrain_indices
                && let Some(t) = self.r.world.terrain.get()
                && terrain_casters
                && casting != Casting::Far
            {
                let (n, _) = terrain::draw_levels(
                    pass,
                    terrain_draws,
                    t.passes(),
                    indices,
                    terrain::TerrainPass::Shadow,
                    frustum,
                );
                stats.draw_calls += n;
                stats.terrain_shadow_draws += n;
            }
        };
        // Dynamic casters drawn over `KeptLayer` (or alongside static in a
        // single uncached pass): skinned characters, scattered foliage/props,
        // and grass blades.
        let draw_dynamic_rest = |pass: &mut crate::gpu::bundle::Draws, stats: &mut FrameStats| {
            if casting != Casting::Every {
                return;
            }
            let g = lists[0].indirect.or(lists[1].indirect);
            let n = self.draw_skinned(pass, skinned_batches, false, 1, 2, shadow_skinned, None, g);
            stats.draw_calls += n;
            if !(skinned_gpu && g.is_some()) {
                stats.shadow_casters += skinned_batches
                    .iter()
                    .filter(|b| b.cast)
                    .map(|b| b.count)
                    .sum::<u32>();
            }
            let (n, _) = r.world.scatter.get().map_or(Default::default(), |x| {
                x.draw_shadow(
                    pass,
                    scatter_batches,
                    |m| self.scatter_material(m),
                    |m| self.scatter_mesh(m),
                    |c, r| frustum.intersects_sphere(c, r),
                    self.card_source(g),
                    (cascade, Some(false)),
                )
            });
            stats.draw_calls += n;
            if slot < grass_frame.cascades() {
                stats.draw_calls += r.world.grass.get().map_or(Default::default(), |x| {
                    x.draw(pass, blades::GrassPass::Shadow, grass_frame, None, reach)
                });
            }
            if r.world.mesh_snow.casts(frustum) {
                r.world.mesh_snow.draw(pass, mesh_snow::Draw::Shadow);
                stats.draw_calls += 1;
            }
        };
        let keep = &r.shadows.shadow_keep;
        let kept = || {
            r.shadows.shadow_cache_maps[slot]
                .as_ref()
                .expect("made for its plan")
        };
        // One pass into the view: its square cleared (or its kept static
        // casters put back, `over_kept`), then `list`, static rest
        // (`draw_static_rest`) and/or dynamic rest (`draw_dynamic_rest`).
        let draw = |encoder: &mut crate::Encoder,
                    list: Option<(&DrawList, u32)>,
                    static_rest: bool,
                    dynamic_rest: bool,
                    over_kept: bool,
                    stats: &mut FrameStats| {
            // A part's pass draws no static casters: those stay round it.
            let part = target.parts.filter(|_| !static_rest);
            let whole = target.square.is_none() && part.is_none();
            let mut pass = shadow_target(encoder, target.layer, whole);
            if let Some([x, y, w, h]) = target.square {
                pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
                pass.set_scissor_rect(x, y, w, h);
            }
            if let Some([back, over]) = part {
                let [x, y, w, h] = if dynamic_rest { over } else { back };
                pass.set_scissor_rect(x, y, w, h);
            }
            let clears = target.square.is_some() && part.is_none();
            let part = (
                match casting {
                    Casting::Every => "shadow",
                    Casting::Still => "shadow (ground)",
                    Casting::Shelter => "shadow (shelter)",
                    Casting::Far => "shadow (far)",
                },
                (slot as u32) << 3
                    | (over_kept as u32) << 2
                    | (static_rest as u32) << 1
                    | dynamic_rest as u32,
            );
            let bundle_target = Target::of(&[], Some((target.layer, false)));
            let (_, played) = r.rw.bundles.play(
                &r.device,
                &mut pass,
                part,
                &bundle_target,
                r.temporal.frame_index,
                |d| {
                    if over_kept {
                        keep.put_back(d, kept());
                    } else if clears {
                        keep.clear(d);
                    }
                    let Some((list, view)) = list else { return };
                    d.set_bind_group(
                        0,
                        &r.shadows.shadow_bind_group,
                        &[(slot as u64 * SHADOW_SLOT_STRIDE) as u32],
                    );
                    stats.draw_calls += r.frame_draw_list(DrawListInputs {
                        pass: d,
                        list,
                        lit: false,
                        over_prepass: false,
                        camera: false,
                        current: &mut None,
                        physical_fx: None,
                        fx: None,
                        batches,
                        culled_gpu,
                        fx_lean_of: &|fx: &wgpu::BindGroup| self.fx_lean_of(fx),
                        oit: None,
                        diffused: false,
                    });
                    draw_clusters(d, view, stats);
                    if static_rest {
                        draw_static_rest(d, stats);
                    }
                    if dynamic_rest {
                        draw_dynamic_rest(d, stats);
                    }
                    stats.shadow_casters += list.instances;
                },
            );
            played.count(stats);
        };
        if plan.draw_static {
            // Static pass: includes static instances, static meshlets, and
            // terrain (plus dynamic casters when uncached `plan.single()`).
            draw(
                encoder,
                Some((&lists[0], views[0])),
                true,
                plan.single(),
                false,
                stats,
            );
        }
        // The kept square moves: what it hid comes back before another part
        // is saved.
        let moved = plan.restore && plan.save;
        if moved {
            draw(encoder, None, false, false, true, stats);
        }
        if plan.save {
            keep.save(encoder, kept());
        }
        // Dynamic overlay pass: restores kept static shadow (which already
        // contains static meshlets & terrain) and draws ONLY dynamic casters.
        if plan.over_kept() {
            draw(
                encoder,
                Some((&lists[1], views[1])),
                false,
                true,
                !moved,
                stats,
            );
        } else if plan.restore && !moved {
            draw(encoder, None, false, false, true, stats);
        }
    }
}
