//! The shadow passes: the sun's cascades, the weather's shelter map in the
//! cascade array's last layer, and the shadowed local lights' faces, each
//! drawing its casters into its layer of the shadow arrays.
//!
//! Their plan steps: the sun's cascades and their static cache plans, the
//! weather's shelter map, and the shadowed local lights' faces, each with
//! its casters' lists ([`Casters`]), registered with the visibility stage
//! in that order (cascades, shelter, local faces) and culled on the CPU
//! where the GPU cull does not take them; their upload steps make the
//! cache textures the plans copy through, at their layer's side on first
//! need.

use super::shadow_encode::{Casting, ShadowView};
use super::*;
use crate::shadow_cache::Swaying;
use og_render_data::clusters::SHADOW_TILES;

/// What every shadow pass's plan reads of its casters: the frame's
/// culling inputs, the clustered casters, which batches the static cache
/// keeps apart, and what a layer draws every frame whatever it does.
pub(super) struct Casters<'a> {
    pub seen: CullFrame<'a>,
    pub meshlet_casters: &'a [u32],
    pub shadow_split: &'a shadow_cache::Split,
    /// The batches drawn over every kept layer, and those with the swaying
    /// foliage ([`Casters::kept_in`]).
    moving: shadow_cache::DynamicFirsts,
    dynamic: shadow_cache::DynamicFirsts,
    /// The swaying foliage's batches, and how much ([`shadow_inputs::Sway`]).
    swaying: Vec<u32>,
    sway: &'a shadow_inputs::Sway,
    /// True when an overlay caster has no world bounds (GPU crowd, crowd cards,
    /// or more casting skinned instances than `MAX_TESTED_DYNAMIC`), forcing
    /// every cached layer to take a dynamic overlay pass.
    unbounded_overlay: bool,
    /// World AABBs of casting skinned instances (bounded overlay check).
    skinned_boxes: Vec<(Vec3, Vec3)>,
    /// World spheres of casting scatter chunks and model impostor batches.
    scatter_spheres: Vec<(Vec3, f32)>,
    /// The sun's cascades the frame's grass casts into.
    grass_cascades: usize,
    terrain_casters: bool,
    terrain_draws: &'a [terrain::TerrainDraw],
}

impl<'a> Casters<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        seen: CullFrame<'a>,
        meshlet_casters: &'a [u32],
        shadow_split: &'a shadow_cache::Split,
        skinned_batches: &[Batch],
        all_skinned_boxes: &[(Vec3, Vec3)],
        scatter_batches: &scatter::ScatterBatches,
        scatter_renderer: Option<&scatter::ScatterRenderer>,
        grass_frame: &blades::GrassFrame,
        terrain_casters: bool,
        terrain_draws: &'a [terrain::TerrainDraw],
        sway: &'a shadow_inputs::Sway,
    ) -> Casters<'a> {
        // The static shadow cache (shadow_cache.rs): what each cascade and
        // local face draws this frame. A layer needs its dynamic casters
        // drawn over the cached static ones when one reaches its frustum:
        // moving static batches, skinned instances, scattered copies,
        // clustered casters that sway, and grass (the first cascades).
        // Terrains are static casters (`ShadowCache::terrain`).
        let split = |swaying: bool| {
            shadow_cache::DynamicFirsts::new(
                (seen
                    .batches
                    .iter()
                    .zip(&shadow_split.dynamic)
                    .zip(&sway.batches))
                .map(move |((b, d), s)| (b.first, b.count, *d || (swaying && *s))),
            )
        };
        let (moving, dynamic) = (split(false), split(true));
        let swaying = (0u32..)
            .zip(sway.batches.iter().zip(&shadow_split.dynamic))
            .filter(|(i, (s, d))| **s && !**d && seen.batches[*i as usize].cast)
            .map(|(i, _)| i)
            .collect();
        let (scatter_spheres, cards_cast) = scatter_renderer.map_or_else(
            || (Vec::new(), scatter_batches.casts()),
            |s| s.shadow_bounds(scatter_batches),
        );
        let mut unbounded_overlay = cards_cast;
        let mut skinned_boxes = Vec::new();
        for b in skinned_batches {
            if !b.cast {
                continue;
            }
            // A GPU crowd's count lives on the GPU (`count` is 0): it has
            // no boxes to test, so it reaches every layer.
            if b.crowd.is_none() && b.count == 0 {
                continue;
            }
            if b.crowd.is_some()
                || skinned_boxes.len() + b.count as usize > shadow_cache::MAX_TESTED_DYNAMIC
            {
                unbounded_overlay = true;
                skinned_boxes.clear();
                break;
            }
            let first = b.first as usize;
            let end = first + b.count as usize;
            if let Some(slice) = all_skinned_boxes.get(first..end) {
                skinned_boxes.extend_from_slice(slice);
            } else {
                unbounded_overlay = true;
                skinned_boxes.clear();
                break;
            }
        }
        Casters {
            seen,
            meshlet_casters,
            shadow_split,
            moving,
            dynamic,
            swaying,
            sway,
            unbounded_overlay,
            skinned_boxes,
            scatter_spheres,
            grass_cascades: grass_frame.cascades(),
            terrain_casters,
            terrain_draws,
        }
    }

    /// The casters of GPU pass `g`, which sees `frustum`, that `keep`
    /// keeps; with a meshlet `view`, less its clustered casters.
    fn caster_list(
        &self,
        g: u32,
        frustum: &Frustum,
        view: u32,
        keep: &dyn Fn(&Batch) -> bool,
    ) -> DrawList {
        let mut list = indirect_list(self.seen.batches, self.seen.cull_n, g, frustum, |b| {
            b.cast && keep(b)
        });
        if view > 0 {
            list.ranges
                .retain(|r| self.meshlet_casters.binary_search(&r.0).is_err());
        }
        list
    }

    /// Only position-only casters share bindings. Plan each list separately:
    /// the cached layer and its overlay share a cull pass but never a draw.
    fn pool_casters(&self, r: &Renderer, vis: &mut FrameVisibility, list: &mut DrawList) {
        if !r.mdi_slabs_enabled() {
            return;
        }
        let Some(g) = list.indirect else {
            return;
        };
        let batches = self.seen.batches;
        let slot = |b: &Batch| {
            if b.compact
                || b.foliage
                || b.simulated
                || b.array
                || b.shader.is_some()
                || b.shadow_cut()
            {
                return None;
            }
            r.rw.cache.meshes[b.mesh].mdi_slot()
        };
        list.ranges.sort_by_key(|&(id, _, _)| {
            let b = &batches[id as usize];
            slot(b).map(|(slab, _, _)| (slab, b.faces))
        });
        for &(id, _, _) in &list.ranges {
            if let Some((_, first, base)) = slot(&batches[id as usize]) {
                vis.scene_draws.push((g, id, first, base));
            }
        }
    }

    /// The batches a layer seeing `f` draws over what it keeps, and what it
    /// does with the swaying foliage; one of `texel` metres may keep that
    /// (shadow_cache.rs `sway_hold`).
    pub(super) fn kept_in(
        &self,
        f: &Frustum,
        texel: Option<f32>,
    ) -> (&shadow_cache::DynamicFirsts, Swaying) {
        if !self.swaying.iter().any(|&b| self.reaches(b, f)) {
            return (&self.dynamic, Swaying::None);
        }
        let shadow_inputs::Sway { height, lean, .. } = *self.sway;
        match texel.and_then(|t| shadow_cache::sway_hold(t, height, lean)) {
            Some(hold) => (&self.moving, Swaying::Kept(hold)),
            None => (&self.dynamic, Swaying::Over),
        }
    }

    /// Whether an instance of batch `b` reaches `f`, by their spheres while
    /// they are few.
    fn reaches(&self, b: u32, f: &Frustum) -> bool {
        let b = &self.seen.batches[b as usize];
        b.reach.is_none_or(|(lo, hi)| {
            f.intersects_box(lo, hi)
                && (b.count as usize > shadow_cache::MAX_TESTED_DYNAMIC
                    || self.seen.spheres[b.first as usize..(b.first + b.count) as usize]
                        .iter()
                        .any(|&(c, r)| f.intersects_sphere(c, r)))
        })
    }

    fn posed_in(&self, f: &Frustum) -> bool {
        self.unbounded_overlay
            || self
                .skinned_boxes
                .iter()
                .any(|&(lo, hi)| f.intersects_box(lo, hi))
    }

    /// Whether the layer at shadow slot `slot` draws dynamic casters over
    /// its cached static ones: static meshlets and terrain now live in the
    /// static cache, so only genuinely dynamic casters (skinned, scatter,
    /// grass, moving instances, foliage where it is `Swaying::Over`)
    /// trigger a dynamic overlay.
    fn overlay_in(&self, slot: usize, f: &Frustum, swaying: Swaying) -> bool {
        self.posed_in(f)
            || self
                .scatter_spheres
                .iter()
                .any(|&(c, r)| f.intersects_sphere(c, r))
            || self.meshlet_casters.iter().any(|&bi| {
                let b = &self.seen.batches[bi as usize];
                self.moving.contains(b.first, b.count) && self.reaches(bi, f)
            })
            || (swaying == Swaying::Over && self.swaying.iter().any(|&b| self.reaches(b, f)))
            || slot < self.grass_cascades
            || crate::shadow_cache::ShadowCache::moving_in(self.shadow_split, f)
    }

    /// Estimated static triangle count of cached terrain and static clustered
    /// meshlets intersecting `f`, so `ShadowCache::worth_keeping` activates
    /// caching even when static geometry consists mainly of terrain/meshlets.
    /// `dynamic`: what the layer draws over them ([`Casters::kept_in`]).
    fn static_rest_triangles(
        &self,
        r: &Renderer,
        f: &Frustum,
        dynamic: &shadow_cache::DynamicFirsts,
    ) -> u64 {
        let mut tris = 0u64;
        for &bi in self.meshlet_casters {
            let b = &self.seen.batches[bi as usize];
            if b.count == 0 || dynamic.contains(b.first, b.count) {
                continue;
            }
            if b.reach.is_none_or(|(lo, hi)| f.intersects_box(lo, hi)) {
                let per = u64::from(r.rw.cache.meshes[b.mesh].index_count / 3);
                tris = tris.saturating_add(per.saturating_mul(u64::from(b.count)));
            }
        }
        if self.terrain_casters {
            for d in self.terrain_draws.iter().filter(|d| d.cast_shadows) {
                for l in &d.levels {
                    if f.intersects_sphere(l.center, l.radius) {
                        // Each clipmap level contributes ~4k-16k triangles.
                        tris = tris.saturating_add(8192);
                    }
                }
            }
        }
        tris
    }

    /// A layer's two lists: its static casters (every caster when it is
    /// drawn in one pass) and the dynamic ones drawn over them.
    fn static_keep(plan: &crate::shadow_cache::Plan, dynamic: bool) -> bool {
        plan.draw_static && (plan.single() || !dynamic)
    }

    fn dynamic_keep(plan: &crate::shadow_cache::Plan, dynamic: bool) -> bool {
        plan.overlay && !plan.single() && dynamic
    }

    /// What a layer's GPU pass counts (`CullPass::counted`): what its
    /// two lists draw, every caster when it is drawn in one pass.
    fn counted(
        &self,
        plan: &crate::shadow_cache::Plan,
        dynamic: &shadow_cache::DynamicFirsts,
    ) -> Option<Vec<u32>> {
        (!plan.single()).then(|| {
            self.seen
                .batches
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    let dynamic = dynamic.contains(b.first, b.count);
                    b.cast
                        && (Self::static_keep(plan, dynamic) || Self::dynamic_keep(plan, dynamic))
                })
                .map(|(i, _)| i as u32)
                .collect()
        })
    }

    /// The two lists of a cascade, local face, the shelter map or the far
    /// static view seeing `frustum` under its cache `plan`, `dynamic` the
    /// batches drawn over what it keeps, and each one's meshlet view
    /// (0: none, its clustered casters are in the list): registered as a GPU
    /// shadow pass under GPU culling, else culled here.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn layer_lists(
        &self,
        r: &Renderer,
        cull: &mut FrameCulling,
        frustum: &Frustum,
        view_proj: Mat4,
        shadow_size: u32,
        plan: &crate::shadow_cache::Plan,
        dynamic: &shadow_cache::DynamicFirsts,
    ) -> ([DrawList; 2], [u32; 2]) {
        if !plan.draw_static && !plan.overlay {
            return Default::default();
        }
        let batches = self.seen.batches;
        let is_dynamic = |b: &Batch| dynamic.contains(b.first, b.count);
        if self.seen.gpu_cull {
            let meshlet_gpu = r.rw.visibility.meshlet.as_ref();
            let g = cull.vis.gpu_pass(
                cull_gpu::PassKind::Shadow,
                frustum,
                self.counted(plan, dynamic),
                None,
            );
            // The clustered casters split as the lists do: one that sways is
            // drawn over the kept layer each frame, never into it.
            let mut view = |wanted: bool, keep: &dyn Fn(&Batch) -> bool| {
                if !wanted {
                    return 0;
                }
                let casters: Vec<u32> = (self.meshlet_casters.iter().copied())
                    .filter(|&b| keep(&batches[b as usize]))
                    .collect();
                cull.vis.shadow_view(
                    meshlet_gpu,
                    batches,
                    &casters,
                    frustum,
                    view_proj,
                    shadow_size,
                )
            };
            let views = [
                view(plan.draw_static, &|b| {
                    Self::static_keep(plan, is_dynamic(b))
                }),
                view(plan.over_kept(), &|b| {
                    Self::dynamic_keep(plan, is_dynamic(b))
                }),
            ];
            let want_static = plan.draw_static;
            let want_dynamic = plan.overlay && !plan.single();
            let (static_list, dynamic_list) = match (want_static, want_dynamic) {
                (true, true) => {
                    // Single pass over batches to populate both static and dynamic caster lists.
                    let mut st = DrawList {
                        indirect: Some(g),
                        ..DrawList::default()
                    };
                    let mut dy = DrawList {
                        indirect: Some(g),
                        ..DrawList::default()
                    };
                    for (bi, b) in batches.iter().enumerate() {
                        if !b.cast || b.count == 0 || b.first >= self.seen.cull_n {
                            continue;
                        }
                        if b.reach
                            .is_some_and(|(lo, hi)| !frustum.intersects_box(lo, hi))
                        {
                            continue;
                        }
                        let idx = bi as u32;
                        let dynamic = is_dynamic(b);
                        if views[usize::from(dynamic)] > 0
                            && self.meshlet_casters.binary_search(&idx).is_ok()
                        {
                            continue;
                        }
                        let entry = (idx, b.first, b.count);
                        if dynamic {
                            dy.ranges.push(entry);
                        } else {
                            st.ranges.push(entry);
                        }
                    }
                    (st, dy)
                }
                (true, false) => (
                    self.caster_list(g, frustum, views[0], &|b| {
                        Self::static_keep(plan, is_dynamic(b))
                    }),
                    DrawList::default(),
                ),
                (false, true) => (
                    DrawList::default(),
                    self.caster_list(g, frustum, views[1], &|b| {
                        Self::dynamic_keep(plan, is_dynamic(b))
                    }),
                ),
                (false, false) => (DrawList::default(), DrawList::default()),
            };
            let mut lists = [static_list, dynamic_list];
            for list in &mut lists {
                self.pool_casters(r, &mut cull.vis, list);
            }
            (lists, views)
        } else {
            let mut list = |keep: &dyn Fn(&Batch) -> bool, wanted: bool| {
                if !wanted {
                    return DrawList::default();
                }
                r.cull(
                    batches,
                    self.seen.spheres,
                    &mut cull.transforms,
                    &mut cull.origins,
                    &mut cull.cull_inside,
                    frustum,
                    true,
                    |b| b.cast && keep(b),
                )
                .0
            };
            (
                [
                    list(
                        &|b| Self::static_keep(plan, is_dynamic(b)),
                        plan.draw_static,
                    ),
                    list(
                        &|b| Self::dynamic_keep(plan, is_dynamic(b)),
                        plan.overlay && !plan.single(),
                    ),
                ],
                [0; 2],
            )
        }
    }
}

/// Makes the textures the plans of `kept` keep their views in
/// (`shadow_keep.rs`) on first need, at their view's side, and tells each
/// where in the atlas it saves from and puts back (`(slot, plan, side,
/// (layer, corners))`).
fn cache_maps<'p>(
    r: &mut Renderer,
    kept: impl Iterator<
        Item = (
            usize,
            &'p crate::shadow_cache::Plan,
            u32,
            (u32, [[u32; 2]; 2]),
        ),
    >,
) {
    for (slot, _, side, (layer, corners)) in kept.filter(|(_, p, _, _)| p.keeps()) {
        if r.shadows.shadow_cache_maps.len() <= slot {
            r.shadows.shadow_cache_maps.resize_with(slot + 1, || None);
        }
        let map = &mut r.shadows.shadow_cache_maps[slot];
        if map.as_ref().is_none_or(|c| c.size != side) {
            *map = Some(
                r.shadows
                    .shadow_keep
                    .layer(&r.device, side, &r.shadows.atlas),
            );
        }
        map.as_ref()
            .expect("made above")
            .place(&r.queue, layer, corners);
    }
}

/// A frame's cascades: the point they are nested round and what they were
/// fitted to (the casters' bounds: center, radius), then each one's view,
/// casters, cache plan and lists' meshlet views (0: none), by cascade.
#[derive(Default)]
pub(super) struct CascadeFrame {
    pub anchor: Vec3,
    pub bounds: (Vec3, f32),
    pub cascades: Vec<Cascade>,
    pub lists: Vec<[DrawList; 2]>,
    pub plans: Vec<crate::shadow_cache::Plan>,
    pub views: Vec<[u32; 2]>,
}

/// What the cascades' plan reads: the frame's culling and casters, the
/// scene, its camera and sun, and what the cascades are fitted to.
pub(super) struct CascadeIn<'a> {
    pub cull: &'a mut FrameCulling,
    pub casters: &'a Casters<'a>,
    pub scene: &'a RenderScene,
    pub camera: &'a Camera,
    pub cam: &'a frame::CameraFrame,
    pub light: &'a crate::DirectionalLight,
    /// Whether anything casts (meshes, terrain, grass, scattered copies).
    pub has_casters: bool,
    /// The sorted instances' box (debris widened).
    pub sphere_box: Option<(Vec3, Vec3)>,
    pub to_light: Vec3,
    pub shadow_size: u32,
    pub aspect: f32,
}

pub(super) struct CascadePass;

impl Pass for CascadePass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Cascade(0),
        name: "cascade",
        needs: Caps::NONE,
    };
    type State = ShadowAtlas;
    type Frame = CascadeFrame;
    type PlanIn<'a> = CascadeIn<'a>;
    /// The cascades' side.
    type UploadIn<'a> = u32;
    type BindIn<'f> = ();
    type Plan<'f> = &'f CascadeFrame;

    fn state(r: &Renderer) -> &Self::State {
        &r.shadows.atlas
    }

    /// The cascades fitted to the view (or the shadow box), each one's
    /// cache plan, then each one's lists.
    fn plan(
        r: &mut Renderer,
        CascadeIn {
            cull,
            casters,
            scene,
            camera,
            cam,
            light,
            has_casters,
            sphere_box,
            to_light,
            shadow_size,
            aspect,
        }: CascadeIn<'_>,
    ) -> CascadeFrame {
        let mut fitted = (Vec3::ZERO, 0.0);
        let count = r.frame_cascades(scene).clamp(1, crate::MAX_CASCADES) as usize;
        let sliced = scene.frame.quality.shadow_cascades_sliced && count > 1;
        let refresh = r.temporal.frame_index as usize % count;
        let (anchor, mut cascades) = if light.cast_shadows && has_casters {
            let bounds = match light.shadow_bounds {
                ShadowBounds::Sphere { center, radius } => (center, radius.max(1e-3)),
                ShadowBounds::Auto => {
                    // The instances' box, plus skinned, scatter (trees/rocks),
                    // and terrain bounds so tall canopies never clip the near plane.
                    let skinned = scene.objects.skinned_instances.iter().map(|s| {
                        let r = r.rw.cache.meshes[s.mesh.index()]
                            .bounds
                            .map_or(1.0, |(_, e)| e.length() * 2.0);
                        (s.transform.w_axis.truncate(), r)
                    });
                    let all = instances::fold_box(sphere_box, skinned);
                    let all = instances::fold_box(all, casters.scatter_spheres.iter().copied());
                    Renderer::instance_bounds(instances::fold_box(
                        all,
                        r.world
                            .terrain
                            .get()
                            .map(|x| x.bounds(scene))
                            .unwrap_or_default(),
                    ))
                }
            };
            fitted = bounds;
            let directions = &mut r.shadows.cascade_directions[..count];
            for (i, dir) in directions.iter_mut().enumerate() {
                // A slow day/night cycle can share the previous direction
                // until this layer's turn. A light cut refreshes immediately.
                if !sliced
                    || r.capturing
                    || i == refresh
                    || dir.dot(to_light) < 0.5_f32.to_radians().cos()
                {
                    *dir = to_light;
                }
            }
            shadow_fit::fit_cascades(
                camera,
                cam,
                aspect,
                directions,
                bounds,
                light.max_shadow_distance,
                shadow_size,
                scene.frame.origin,
            )
        } else {
            (camera.position, Vec::new())
        };
        let plans: Vec<crate::shadow_cache::Plan> = cascades
            .iter_mut()
            .enumerate()
            .map(|(i, c)| {
                let (dynamic, swaying) = casters.kept_in(&c.frustum, Some(c.normal_offset));
                let key = crate::shadow_cache::view_key(
                    &c.view_proj.to_cols_array_2d(),
                    [f32::from(sliced), 0.0, 0.0, 0.0],
                    scene.frame.origin,
                    shadow_size,
                );
                let extra_static = casters.static_rest_triangles(r, &c.frustum, dynamic);
                let guard = &mut r.shadows.cascade_guards[i];
                let retain_overlay = sliced && c.guard_overlay(anchor, guard);
                // Composite maps contain depth, not separable silhouettes. Restore or
                // redraw even on the frame the last character leaves this cascade.
                let posed = casters.posed_in(&c.seen) || r.world.mesh_snow.casts(&c.seen);
                let was_posed = std::mem::replace(&mut r.shadows.cascade_posed[i], posed);
                let plan = r.shadows.shadow_cache.plan(
                    i,
                    key,
                    &c.frustum,
                    posed || casters.overlay_in(i, &c.seen, swaying),
                    retain_overlay && !posed && !was_posed && !r.capturing && i != refresh,
                    true,
                    u64::from(shadow_size).pow(2),
                    extra_static,
                    swaying,
                );
                if sliced && plan != crate::shadow_cache::Plan::default() {
                    guard.clear();
                    guard.extend_from_slice(&c.seen.0[c.frustum.0.len()..]);
                }
                plan
            })
            .collect();
        let mut views = Vec::new();
        let lists = cascades
            .iter()
            .zip(&plans)
            .map(|(c, plan)| {
                // A layer drawn to be kept holds everything in its box; a
                // frame's own casters are culled to what the camera sees.
                let (dynamic, _) = casters.kept_in(&c.frustum, Some(c.normal_offset));
                let kept = plan.draw_static && !plan.single();
                let f = if kept { &c.frustum } else { &c.seen };
                let (lists, view) =
                    casters.layer_lists(r, cull, f, c.view_proj, shadow_size, plan, dynamic);
                views.push(view);
                lists
            })
            .collect();
        CascadeFrame {
            anchor,
            bounds: fitted,
            cascades,
            lists,
            plans,
            views,
        }
    }

    fn upload(r: &mut Renderer, frame: &mut CascadeFrame, shadow_size: u32) {
        cache_maps(
            r,
            frame
                .plans
                .iter()
                .enumerate()
                .map(|(i, p)| (i, p, shadow_size, (i as u32, [[0; 2]; 2]))),
        );
    }

    fn bind<'f>(_: &'f Renderer, frame: &'f mut CascadeFrame, _: ()) -> Option<&'f CascadeFrame> {
        Some(frame)
    }

    fn encode<'f>(
        st: &Self::State,
        plan: &&'f CascadeFrame,
        pass: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        let FramePass::Cascade(i) = pass else {
            unreachable!("a cascade pass")
        };
        cx.ctx.shadow_pass(
            cx.encoder,
            ShadowView {
                layer: &st.layers[i as usize],
                square: None,
                parts: None,
            },
            i as usize,
            &plan.lists[i as usize],
            plan.plans[i as usize],
            &plan.cascades[i as usize].seen,
            plan.views.get(i as usize).copied().unwrap_or_default(),
            cx.stats,
            Casting::Every,
            plan.cascades[i as usize].reach,
        );
    }
}

/// A frame's map along the wind or ground height map: its casters when it is
/// drawn again, and their meshlet views (0: none).
#[derive(Default)]
pub(super) struct ShelterFrame {
    pub list: Option<[DrawList; 2]>,
    pub view: [u32; 2],
}

/// The shelter map's (or the ground height map's) view, frustum and key,
/// and whether it is drawn again (shadow_inputs.rs).
type Shelter = Option<(Mat4, Frustum, u64, bool)>;

/// What the lee map's (or the ground height map's) encode reads: its
/// frustum and casters, when redrawn.
pub(super) struct ShelterPlan<'f> {
    pub frustum: &'f Frustum,
    pub list: &'f [DrawList; 2],
    pub view: [u32; 2],
}

pub(super) struct ShelterPass;

impl ShelterPass {
    /// A drawn map's plan: its frustum, casters and meshlet view.
    fn bind_map<'f>(frame: &'f mut ShelterFrame, map: &'f Shelter) -> Option<ShelterPlan<'f>> {
        map.as_ref()
            .zip(frame.list.as_ref())
            .map(|(s, list)| ShelterPlan {
                frustum: &s.1,
                list,
                view: frame.view,
            })
    }
}

/// A frame's shelter map: each view's plan, and its lists of what stands
/// still and what moves with their meshlet views (0: none).
#[derive(Default)]
pub(super) struct ShelterMapFrame {
    pub layers: [weather::LayerPlan; weather::SHELTERS],
    pub lists: [DrawList; 2],
    pub views: [u32; 2],
}

impl Pass for ShelterPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Shelter,
        name: "shelter",
        needs: Caps::NONE,
    };
    type State = ShadowAtlas;
    type Frame = ShelterMapFrame;
    /// The frame's culling, its casters, the shelter map and its layers'
    /// plans, with the batches that move.
    type PlanIn<'a> = (
        &'a mut FrameCulling,
        &'a Casters<'a>,
        &'a Shelter,
        &'a shadow_inputs::ShelterLayers,
    );
    type UploadIn<'a> = ();
    type BindIn<'f> = &'f Shelter;
    // Snow still reads the cached map, or open sky without a map.
    type Plan<'f> = (Option<(&'f ShelterMapFrame, &'f Frustum)>, bool);

    fn state(r: &Renderer) -> &Self::State {
        &r.shadows.atlas
    }

    /// The weather occlusion map's casters when it is drawn again: all its
    /// views draw the same lists.
    fn plan(
        r: &mut Renderer,
        (cull, casters, shelter, layers): Self::PlanIn<'_>,
    ) -> ShelterMapFrame {
        let Some(s) = shelter.as_ref().filter(|s| s.3) else {
            return ShelterMapFrame::default();
        };
        let any =
            |f: fn(&crate::shadow_cache::Plan) -> bool| layers.plans.iter().any(|l| f(&l.plan));
        let plan = crate::shadow_cache::Plan {
            draw_static: any(|p| p.draw_static),
            save: any(|p| p.save),
            restore: false,
            overlay: any(|p| p.overlay),
        };
        let side = r.info.shadow_map_size;
        let (lists, views) = casters.layer_lists(r, cull, &s.1, s.0, side, &plan, &layers.moving);
        ShelterMapFrame {
            layers: layers.plans,
            lists,
            views,
        }
    }

    fn upload(r: &mut Renderer, frame: &mut ShelterMapFrame, _: ()) {
        let Some(first) = r.shadows.atlas.shelter_layer() else {
            return;
        };
        let map = r.info.shadow_map_size;
        let kept = frame.layers.iter().enumerate().filter_map(|(i, l)| {
            let from = l.over.or(l.back)?;
            let back = l.back.unwrap_or(from);
            let (layer, corner, _) = weather::quarter(i, map);
            let at = (first + layer, [from, back].map(|s| s.within(corner).corner));
            Some((SHELTER_SLOT + i, &l.plan, from.side, at))
        });
        cache_maps(r, kept);
    }

    fn bind<'f>(
        r: &'f Renderer,
        frame: &'f mut ShelterMapFrame,
        shelter: &'f Shelter,
    ) -> Option<Self::Plan<'f>> {
        let map = shelter.as_ref().filter(|s| s.3).map(|s| (&*frame, &s.1));
        let snow = r.world.mesh_snow.active();
        (map.is_some() || snow).then_some((map, snow))
    }

    fn needs(plan: &Self::Plan<'_>) -> Caps {
        if plan.1 { Caps::COMPUTE } else { Caps::NONE }
    }

    fn encode<'f>(
        st: &Self::State,
        plan: &Self::Plan<'f>,
        _: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        if let Some((map, frustum)) = &plan.0 {
            let first = st.shelter_layer().expect("fit_shadow_atlas gave it one") as usize;
            for (i, l) in map.layers.iter().enumerate() {
                if l.plan == crate::shadow_cache::Plan::default() {
                    continue;
                }
                let (layer, corner, side) = weather::quarter(i, st.side);
                let parts = l.over.or(l.back).map(|over| {
                    let back = l.back.unwrap_or(over);
                    [back, over].map(|s| s.within(corner).rect())
                });
                cx.ctx.shadow_pass(
                    cx.encoder,
                    ShadowView {
                        layer: &st.layers[first + layer as usize],
                        square: (side < st.side).then_some([corner[0], corner[1], side, side]),
                        parts,
                    },
                    SHELTER_SLOT + i,
                    &map.lists,
                    l.plan,
                    frustum,
                    map.views,
                    cx.stats,
                    Casting::Shelter,
                    f32::INFINITY,
                );
            }
        }
        cx.ctx.r.fill_mesh_snow(cx.encoder);
    }
}

/// The map along the wind that blows dust (weather/shelter.rs `lee`), when it
/// is drawn again.
pub(super) struct LeePass;

impl Pass for LeePass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Lee,
        name: "lee",
        needs: Caps::NONE,
    };
    type State = ShadowAtlas;
    type Frame = ShelterFrame;
    /// The frame's culling, its casters and the map.
    type PlanIn<'a> = (&'a mut FrameCulling, &'a Casters<'a>, &'a Shelter);
    type UploadIn<'a> = ();
    type BindIn<'f> = &'f Shelter;
    type Plan<'f> = ShelterPlan<'f>;

    fn state(r: &Renderer) -> &Self::State {
        &r.shadows.atlas
    }

    fn plan(r: &mut Renderer, (cull, casters, lee): Self::PlanIn<'_>) -> ShelterFrame {
        map_casters(r, cull, casters, lee, shadow_inputs::stops_wind)
    }

    fn bind<'f>(
        _: &'f Renderer,
        frame: &'f mut ShelterFrame,
        lee: &'f Shelter,
    ) -> Option<ShelterPlan<'f>> {
        ShelterPass::bind_map(frame, lee)
    }

    fn encode<'f>(
        st: &Self::State,
        plan: &ShelterPlan<'f>,
        _: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        let layer = st.lee_layer().expect("fit_shadow_atlas gave it one");
        cx.ctx.shadow_pass(
            cx.encoder,
            ShadowView {
                layer: &st.layers[layer as usize],
                square: None,
                parts: None,
            },
            LEE_SLOT,
            plan.list,
            crate::shadow_cache::Plan::ALL,
            plan.frustum,
            plan.view,
            cx.stats,
            Casting::Still,
            f32::INFINITY,
        );
    }
}

/// A map's casters (the lee map's, the ground's height map's; not the
/// skinned or the scattered copies: see `shadow_pass`), when it is drawn
/// again: its clustered casters through a shadow view of the meshlet
/// dispatch, as a cascade's (its own planes, no cone or occlusion, the
/// camera's level per model), and its meshlet view (0: none).
fn map_casters(
    r: &mut Renderer,
    cull: &mut FrameCulling,
    casters: &Casters<'_>,
    map: &Shelter,
    kept: fn(&Batch) -> bool,
) -> ShelterFrame {
    let mut view = [0; 2];
    let list = map.as_ref().filter(|s| s.3).map(|s| {
        let list = if casters.seen.gpu_cull {
            let meshlet_gpu = r.rw.visibility.meshlet.as_ref();
            let batches = casters.seen.batches;
            let g = cull
                .vis
                .gpu_pass(cull_gpu::PassKind::Shadow, &s.1, None, None);
            let clustered: Vec<u32> = casters
                .meshlet_casters
                .iter()
                .copied()
                .filter(|&b| kept(&batches[b as usize]))
                .collect();
            view[0] = cull.vis.shadow_view(
                meshlet_gpu,
                batches,
                &clustered,
                &s.1,
                s.0,
                r.info.shadow_map_size,
            );
            let mut list = casters.caster_list(g, &s.1, view[0], &kept);
            casters.pool_casters(r, &mut cull.vis, &mut list);
            list
        } else {
            r.cull(
                casters.seen.batches,
                casters.seen.spheres,
                &mut cull.transforms,
                &mut cull.origins,
                &mut cull.cull_inside,
                &s.1,
                true,
                |b| b.cast && kept(b),
            )
            .0
        };
        [list, DrawList::default()]
    });
    ShelterFrame { list, view }
}

/// The grounded ground's height map's pass (ground_heights.rs): its casters into
/// its layer of the cascade array, when it is drawn again.
pub(super) struct GroundHeightsPass;

impl Pass for GroundHeightsPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::GroundHeights,
        name: "ground-heights",
        needs: Caps::NONE,
    };
    type State = ground_heights::GroundCatcher;
    type Frame = ShelterFrame;
    /// The frame's culling, its casters and the ground's map.
    type PlanIn<'a> = (&'a mut FrameCulling, &'a Casters<'a>, &'a Shelter);
    type UploadIn<'a> = ();
    type BindIn<'f> = &'f Shelter;
    type Plan<'f> = ShelterPlan<'f>;

    fn state(r: &Renderer) -> &Self::State {
        &r.sky.ground
    }

    fn plan(r: &mut Renderer, (cull, casters, ground): Self::PlanIn<'_>) -> ShelterFrame {
        map_casters(r, cull, casters, ground, |_| true)
    }

    fn bind<'f>(
        _: &'f Renderer,
        frame: &'f mut ShelterFrame,
        ground: &'f Shelter,
    ) -> Option<ShelterPlan<'f>> {
        ShelterPass::bind_map(frame, ground)
    }

    fn encode<'f>(
        st: &Self::State,
        plan: &ShelterPlan<'f>,
        _: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        let Some(maps) = &st.maps else { return };
        cx.ctx.shadow_pass(
            cx.encoder,
            ShadowView {
                layer: &maps.heights,
                square: None,
                parts: None,
            },
            GROUND_SLOT,
            plan.list,
            crate::shadow_cache::Plan::ALL,
            plan.frustum,
            plan.view,
            cx.stats,
            Casting::Still,
            f32::INFINITY,
        );
        // The openness, from the heights just drawn (ground_open.wgsl).
        st.bake(cx.encoder);
    }
}

/// A frame's shadowed local lights' drawn views: each tile's casters,
/// cache plan, frustum and lists' meshlet views (0: none), by tile.
pub(super) struct LocalFaceFrame {
    pub lists: Vec<Option<[DrawList; 2]>>,
    pub plans: Vec<crate::shadow_cache::Plan>,
    pub frustums: Vec<Option<Frustum>>,
    pub views: Vec<[u32; 2]>,
}

impl Default for LocalFaceFrame {
    fn default() -> LocalFaceFrame {
        LocalFaceFrame {
            lists: (0..SHADOW_TILES).map(|_| None).collect(),
            plans: vec![crate::shadow_cache::Plan::default(); SHADOW_TILES],
            frustums: (0..SHADOW_TILES).map(|_| None).collect(),
            views: vec![[0; 2]; SHADOW_TILES],
        }
    }
}

pub(super) struct LocalFacePass;

impl Pass for LocalFacePass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::LocalFace(0),
        name: "local-shadows",
        needs: Caps::NONE,
    };
    type State = ShadowAtlas;
    type Frame = LocalFaceFrame;
    /// The frame's culling, its casters, the scene and its shadowed
    /// local lights (lights_stage.rs).
    type PlanIn<'a> = (
        &'a mut FrameCulling,
        &'a Casters<'a>,
        &'a RenderScene,
        &'a [frame::LocalShadow],
    );
    type UploadIn<'a> = ();
    type BindIn<'f> = ();
    type Plan<'f> = &'f LocalFaceFrame;

    fn state(r: &Renderer) -> &Self::State {
        &r.shadows.atlas
    }

    /// Each shadowed light's drawn views: its cache plan, then its lists.
    fn plan(
        r: &mut Renderer,
        (cull, casters, scene, local_shadows): Self::PlanIn<'_>,
    ) -> LocalFaceFrame {
        let mut frame = LocalFaceFrame::default();
        let side = r.shadows.atlas.tile_side();
        for ls in local_shadows {
            for face in &ls.faces {
                let Some(tile) = face.slot.filter(|&t| t < SHADOW_TILES) else {
                    continue;
                };
                frame.frustums[tile] = Some(face.frustum.clone());
                let key = crate::shadow_cache::view_key(
                    &face.view_proj.to_cols_array_2d(),
                    ls.position.extend(ls.range).to_array(),
                    scene.frame.origin,
                    side,
                );
                let slot = CASCADES + tile;
                if let Some(prev_slot) =
                    r.shadows.shadow_cache.adopt_local_slot(slot, CASCADES, key)
                    && prev_slot < r.shadows.shadow_cache_maps.len()
                {
                    if r.shadows.shadow_cache_maps.len() <= slot {
                        r.shadows.shadow_cache_maps.resize_with(slot + 1, || None);
                    }
                    r.shadows.shadow_cache_maps.swap(slot, prev_slot);
                }
                let (dynamic, swaying) = casters.kept_in(&face.frustum, None);
                let extra_static = casters.static_rest_triangles(r, &face.frustum, dynamic);
                let plan = r.shadows.shadow_cache.plan(
                    slot,
                    key,
                    &face.frustum,
                    r.world.mesh_snow.casts(&face.frustum)
                        || casters.overlay_in(slot, &face.frustum, swaying),
                    false,
                    true,
                    u64::from(side).pow(2),
                    extra_static,
                    swaying,
                );
                frame.plans[tile] = plan;
                let (lists, view) = casters.layer_lists(
                    r,
                    cull,
                    &face.frustum,
                    face.view_proj,
                    side,
                    &plan,
                    dynamic,
                );
                frame.views[tile] = view;
                frame.lists[tile] = Some(lists);
            }
        }
        frame
    }

    fn upload(r: &mut Renderer, frame: &mut LocalFaceFrame, _: ()) {
        let side = r.shadows.atlas.tile_side();
        let places: Vec<(u32, [u32; 2])> = (0..frame.plans.len())
            .map(|t| r.shadows.atlas.tile_at(t))
            .collect();
        cache_maps(
            r,
            frame
                .plans
                .iter()
                .zip(places)
                .enumerate()
                .map(|(t, (p, (layer, corner)))| (CASCADES + t, p, side, (layer, [corner; 2]))),
        );
    }

    fn bind<'f>(
        _: &'f Renderer,
        frame: &'f mut LocalFaceFrame,
        _: (),
    ) -> Option<&'f LocalFaceFrame> {
        Some(frame)
    }

    fn encode<'f>(
        st: &Self::State,
        plan: &&'f LocalFaceFrame,
        pass: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        let FramePass::LocalFace(tile) = pass else {
            unreachable!("a local face pass")
        };
        let t = tile as usize;
        let (layer, square) = crate::shadow_atlas::tile_viewport(st, t);
        cx.ctx.shadow_pass(
            cx.encoder,
            ShadowView {
                layer,
                square: Some(square),
                parts: None,
            },
            CASCADES + t,
            plan.lists[t].as_ref().expect("a list per drawn view"),
            plan.plans[t],
            plan.frustums[t].as_ref().expect("a frustum per drawn view"),
            plan.views[t],
            cx.stats,
            Casting::Every,
            f32::INFINITY,
        );
    }
}
