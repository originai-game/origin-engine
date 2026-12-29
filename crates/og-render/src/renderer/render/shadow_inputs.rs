//! What the shadow passes draw from: the static shadow cache's split (the
//! batches that stood still long enough to stay in the cached layers) and
//! the weather occlusion map's and the grounded ground's height map's
//! views, each drawn again only when what it was drawn from changes.

use super::*;

pub(super) struct PrepareShadowInputsInputs<'a> {
    pub scene: &'a RenderScene,
    pub camera: &'a Camera,
    pub batches: &'a [Batch],
    pub sorted: u32,
    pub submission: &'a [u32],
    pub sorted_revisions: instances::InstanceRevisions,
    pub sorted_changed: Option<&'a [u32]>,
    pub transforms: &'a [instances::GpuTransform],
    pub spheres: &'a [(Vec3, f32)],
    pub debris_instances: &'a FxHashMap<u32, (usize, Mat4)>,
}

/// The foliage the wind moves this frame: a model that takes none of it
/// (og.Model.sway 0) stands as still as a rock.
#[derive(Default)]
pub(super) struct Sway {
    /// Per batch, whether an instance of it sways.
    pub batches: Vec<bool>,
    /// The tallest one's height at rest times its sway (m).
    pub height: f32,
    /// The most the wind leans anything.
    pub lean: f32,
}

pub(super) struct PrepareShadowInputsOutputs {
    pub shadow_split: shadow_cache::Split,
    pub sway: Sway,
    pub shelter: Option<(Mat4, Frustum, u64, bool)>,
    pub shelter_redraw: bool,
    pub shelter_layers: ShelterLayers,
    /// The map along the wind that blows dust (weather/shelter.rs `lee`).
    pub lee: Option<(Mat4, Frustum, u64, bool)>,
    pub lee_redraw: bool,
    /// The grounded ground's height map (ground_heights.rs): its view, frustum and
    /// key, and whether it is drawn again.
    pub ground: Option<(Mat4, Frustum, u64, bool)>,
    pub ground_redraw: bool,
}

/// How the shelter map's views lean, what they hold after the frame and what it draws
/// for that, with the batches that move in them, the key of all they show
/// and where in each view what moves lies (weather/shelter.rs `Held`).
#[derive(Default)]
pub(super) struct ShelterLayers {
    pub held: Option<weather::Held>,
    pub plans: [weather::LayerPlan; weather::SHELTERS],
    pub sway: Option<[Vec2; 2]>,
    pub moving: shadow_cache::DynamicFirsts,
    all: u64,
    reach: Option<weather::Reach>,
}

/// Whether the wind goes round what a batch draws (a tree lets it through).
pub(super) fn stops_wind(b: &Batch) -> bool {
    !b.foliage
}

impl Renderer {
    /// Splits the static shadow cache and places the weather's shelter map.
    #[allow(clippy::too_many_lines)]
    pub(super) fn prepare_shadow_inputs(
        &mut self,
        PrepareShadowInputsInputs {
            scene,
            camera,
            batches,
            sorted,
            submission,
            sorted_revisions,
            sorted_changed,
            transforms,
            spheres,
            debris_instances,
        }: PrepareShadowInputsInputs<'_>,
    ) -> PrepareShadowInputsOutputs {
        // The static shadow cache's split (shadow_cache.rs): which batches
        // stood still long enough to stay in the cached shadow layers.
        let (shadow_split, sway, moving, loose_batches) = {
            let wind = |w: Option<&crate::Wind>| w.is_some_and(|w| w.strength != 0.0);
            let swaying = self.world.wind_field.lean_cap() > 0.0
                || wind(scene.atmosphere.wind.as_ref())
                || wind(
                    self.temporal
                        .history
                        .previous_wind
                        .as_ref()
                        .map(|w| &w.wind),
                );
            let (meshes, materials) = (&self.rw.cache.meshes, &self.rw.cache.materials);
            // Hashed again only where an instance or its mesh's or
            // material's revision changed (shadow_cache.rs `InstanceHashes`).
            let hashes_serial = sorted_revisions.update;
            let (hashes_rev, hashes_full_rebuilt) = {
                let _ = self.shadows.shadow_hashes.update(
                    (sorted as usize).min(submission.len()),
                    (hashes_serial, sorted_changed),
                    meshes.iter().map(|m| m.revision),
                    materials.iter().map(|m| m.cast_revision()),
                    |k| {
                        let sub = submission[k];
                        if sub == u32::MAX {
                            return ([0; 2], (0, 0));
                        }
                        let inst = &scene.objects.instances[sub as usize];
                        let hash = |inst: &Instance| {
                            let (mesh, material) = (inst.mesh.index(), inst.material.index());
                            let revisions =
                                [meshes[mesh].revision, materials[material].cast_revision()];
                            shadow_cache::instance_hash(&transforms[k], inst, revisions)
                        };
                        let own = hash(inst);
                        let (mesh, material) = scene.traced(inst.mesh, inst.material);
                        let surface = if (mesh, material) == (inst.mesh, inst.material) {
                            own
                        } else {
                            hash(&Instance {
                                mesh,
                                material,
                                ..*inst
                            })
                        };
                        let read = (inst.mesh.index() as u32, inst.material.index() as u32);
                        ([own, surface], read)
                    },
                );
                (
                    self.shadows.shadow_hashes.revision(),
                    self.shadows.shadow_hashes.full_rebuilt(),
                )
            };
            let hashes = &self.shadows.shadow_hashes;
            // A batch drawing debris that may still move is redrawn each
            // frame: the GPU moves it where the CPU cannot see.
            let debris_moving = crate::debris::moving(scene);
            let moves = |b: &Batch| {
                debris_moving
                    && submission[b.first as usize..(b.first + b.count) as usize]
                        .iter()
                        .any(|i| debris_instances.contains_key(i))
            };
            // What moves whatever the wind, out of its instances' bounds
            // too. A blended or transmissive caster stays in them: its hashed
            // texels turn every frame (`Batch::shadow_cut`).
            let loose: Vec<bool> = batches
                .iter()
                .map(|b| b.simulated || b.shader.is_some() || moves(b))
                .collect();
            let moving: Vec<bool> = batches
                .iter()
                .zip(&loose)
                .map(|(b, &loose)| loose || b.transparent)
                .collect();
            let mut sway = Sway {
                batches: vec![false; batches.len()],
                ..Sway::default()
            };
            if swaying {
                // (A device without the field leans it by the wind alone.)
                let own = crate::wind_field::lean_cap(scene.atmosphere.wind, false);
                sway.lean = own.max(self.world.wind_field.lean_cap());
                for (b, sways) in batches.iter().zip(&mut sway.batches) {
                    if !b.foliage || !b.cast {
                        continue;
                    }
                    // Not from the spheres: the wind's margin widens them.
                    let rest = meshes[b.mesh].foliage.as_ref().and_then(|f| f.rest);
                    let top = rest.map_or(0.0, |(center, half)| center.y + half.y);
                    for t in &transforms[b.first as usize..(b.first + b.count) as usize] {
                        let s = instances::sway(t.meta_bits);
                        *sways |= s > 0.0;
                        let height = top * Vec3::from(t.columns[1]).length();
                        sway.height = sway.height.max(s * height);
                    }
                }
            }
            let info: Vec<shadow_cache::BatchInfo> = batches
                .iter()
                .zip(&moving)
                .zip(&sway.batches)
                .map(|((b, &moving), &sways)| shadow_cache::BatchInfo {
                    first: b.first,
                    count: b.count,
                    cast: b.cast,
                    triangles: meshes[b.mesh].index_count / 3,
                    always_dynamic: moving,
                    sways,
                })
                .collect();
            let split_key: shadow_cache::ShadowSplitKey = (
                scene.id(),
                sorted_revisions.structure,
                sorted_revisions.transform,
                sorted_revisions.sway,
                sorted_revisions.bounds,
                hashes_rev,
                debris_moving,
            );
            self.shadows.shadow_cache.at_once = self.capturing;
            self.shadows.shadow_cache.clock = scene.frame.render_time_s();
            let split = self.shadows.shadow_cache.split(
                split_key,
                sorted_revisions.update,
                hashes_full_rebuilt,
                sorted_changed,
                (scene.objects.instances.len(), &scene.objects.instance_keys),
                &info,
                &submission[..sorted as usize],
                (hashes.hashes(), hashes.surfaces()),
                spheres,
            );
            (split, sway, moving, loose)
        };
        // The depth maps draw the same kinds of casters, `kept` of them.
        // Spheres cull them, but cannot identify a rotation or a mesh
        // replaced in place. The wind moves nothing in them: they draw
        // foliage at rest (shadow_pass.wgsl `shadow_at_rest`). Its leaves
        // come and go by the day. With `still`, what moves counts where it
        // last stood: the map is drawn again once it comes to rest.
        let mut leaves = crate::foliage::LeafCalendar::gpu(scene.atmosphere.leaves);
        leaves[1][2] = leaves[1][2].floor();
        let unquiet = self.shadows.shadow_cache.unquiet();
        let map_key = |view: Mat4,
                       frustum: &Frustum,
                       kept: &dyn Fn(&Batch) -> bool,
                       still: bool| {
            let mut inside = vec![false; spheres.len()];
            for b in batches.iter().filter(|b| b.cast && kept(b)) {
                inside[b.first as usize..(b.first + b.count) as usize].fill(true);
            }
            frustum.test_spheres(&mut inside, spheres);
            let moves = |(b, &moving): (&Batch, &bool)| {
                moving
                    && b.cast
                    && kept(b)
                    && inside[b.first as usize..(b.first + b.count) as usize].contains(&true)
            };
            let moving = !still && batches.iter().zip(&moving).any(moves);
            // Whatever their order: a fade moves its instances to runs of
            // their own and back. And whatever their levels of detail, which
            // the camera switches as it moves: each covers the same ground.
            let surfaces = self.shadows.shadow_hashes.surfaces();
            let mut casters = inside
                .iter()
                .zip(surfaces)
                .filter(|&(&visible, _)| visible)
                .fold(0u64, |sum, (_, &h)| sum.wrapping_add(h));
            // One held counts as there, wherever: gone, it leaves the map.
            if still {
                for &k in unquiet.iter().filter(|&&k| inside[k as usize]) {
                    let h = surfaces[k as usize];
                    let there = u64::from(h != shadow_cache::NO_SHADOW);
                    casters = casters.wrapping_sub(h).wrapping_add(there);
                }
            }
            let terrains = scene
                .world
                .terrains
                .iter()
                .filter(|t| t.cast_shadows)
                .flat_map(|t| {
                    let i = t.terrain.index();
                    [i as u64, scene.terrain_revision(i)]
                        .into_iter()
                        .chain(t.transform.to_cols_array().map(|x| u64::from(x.to_bits())))
                });
            let projection =
                shadow_cache::view_key(&view.to_cols_array_2d(), [0.0; 4], scene.frame.origin, 0);
            og_core::hash::hash_words(
                [
                    scene.id(),
                    projection,
                    scene.world.terrains.len() as u64,
                    if moving {
                        scene.frame.render_time_s().to_bits()
                    } else {
                        0
                    },
                ]
                .into_iter()
                .chain(terrains)
                .chain(leaves.as_flattened().iter().map(|x| u64::from(x.to_bits())))
                .chain([casters]),
            )
        };
        // The weather occlusion map (weather.rs `shelter_view`), in its
        // layer of the shadow atlas (`fit_shadow_atlas` gave it one): drawn
        // again only when what it was drawn from changes.
        let last = self.shadows.shelter_at;
        let shelter = scene
            .atmosphere
            .shelter()
            .filter(|_| self.shadows.atlas.shelter > 0)
            .map(|s| {
                let s = s.held(last.map(|l| l.0));
                let centre = last.map(|l| l.1);
                let (view_proj, centre) =
                    weather::shelter_view(&s, camera.position, scene.frame.origin, centre);
                // Cull once against the union; keep the near map's meshlet detail.
                let frustum = Frustum::from_view_proj(weather::outer_shelter(view_proj));
                // Placement and streaming move crowns outside the instance
                // list: `plan_shelter` settles it once this frame's are placed.
                let crowns = scene
                    .world
                    .scatters
                    .iter()
                    .any(|s| scene.mesh_foliage(s.mesh).is_some_and(|f| f.leaves));
                // What moves is drawn over the rest, unless it is held.
                let mut layers = ShelterLayers {
                    reach: Some([None; weather::SHELTERS]),
                    sway: weather::sway(&s, view_proj, self.info.shadow_map_size as f32),
                    ..Default::default()
                };
                if !s.still {
                    let mut stirs = vec![false; spheres.len()];
                    for &k in unquiet {
                        stirs[k as usize] = true;
                    }
                    let range = |b: &Batch| b.first as usize..(b.first + b.count) as usize;
                    let moves =
                        |b: &Batch, moving| b.cast && (moving || stirs[range(b)].contains(&true));
                    layers.moving = shadow_cache::DynamicFirsts::new(
                        (batches.iter().zip(&moving))
                            .map(|(b, &m)| (b.first, b.count, moves(b, m))),
                    );
                    let over = |loose: bool| {
                        (batches.iter().zip(&loose_batches))
                            .filter(move |&(_, &l)| l == loose)
                            .filter(|(b, _)| layers.moving.contains(b.first, b.count))
                            .flat_map(|(b, _)| spheres[range(b)].iter().copied())
                            .filter(|&(c, r)| frustum.intersects_sphere(c, r))
                    };
                    layers.reach = over(true).next().is_none().then(|| {
                        let views = weather::shelter_views(view_proj, layers.sway);
                        let moving: Vec<_> = over(false).collect();
                        weather::shelter_reach(&views, self.info.shadow_map_size, &moving)
                    });
                }
                let rests = |b: &Batch| !layers.moving.contains(b.first, b.count);
                let key = map_key(view_proj, &frustum, &rests, s.still);
                layers.all = map_key(view_proj, &frustum, &|_| true, s.still);
                let held = self.shadows.shelter_held.map(|h| h.all);
                let redraw = crowns || held != Some(layers.all);
                (
                    ((s.fall, centre), layers),
                    (view_proj, frustum, key, redraw),
                )
            });
        let (placed, shelter) = shelter.unzip();
        let (at, shelter_layers) = placed.unzip();
        self.shadows.shelter_at = at;
        let shelter_redraw = shelter.as_ref().is_some_and(|s| s.3);
        // The map along the wind, of what the wind does not pass through.
        let last = self.shadows.lee_at;
        let lee = scene
            .atmosphere
            .lee(last.map(|l| l.0))
            .filter(|_| self.shadows.atlas.lee)
            .map(|s| {
                let centre = last.map(|l| l.1);
                let (view_proj, centre) =
                    weather::shelter_view(&s, camera.position, scene.frame.origin, centre);
                let frustum = Frustum::from_view_proj(view_proj);
                let key = map_key(view_proj, &frustum, &stops_wind, s.still);
                let redraw = self.shadows.lee_key != Some(key);
                ((s.fall, centre), (view_proj, frustum, key, redraw))
            });
        let (at, lee) = lee.unzip();
        self.shadows.lee_at = at;
        let lee_redraw = lee.as_ref().is_some_and(|s| s.3);
        // The grounded ground's height map (ground_heights.rs
        // `ground_view`), while the sky pass reads it: drawn again only
        // when what it was drawn from changes.
        let ground = scene
            .lighting
            .environment
            .ground
            .filter(|_| ground_heights::wanted(scene))
            .zip(self.sky.ground.maps.as_ref())
            .map(|(g, maps)| {
                let view_proj = ground_heights::ground_view(&g);
                let frustum = Frustum::from_view_proj(view_proj);
                let key = map_key(view_proj, &frustum, &|_| true, false);
                (view_proj, frustum, key, maps.key != Some(key))
            });
        let ground_redraw = ground.as_ref().is_some_and(|s| s.3);
        PrepareShadowInputsOutputs {
            shadow_split,
            sway,
            shelter,
            shelter_redraw,
            shelter_layers: shelter_layers.unwrap_or_default(),
            lee,
            lee_redraw,
            ground,
            ground_redraw,
        }
    }

    /// Adds the crowns placed this frame to the shelter map's key (it is
    /// drawn again when those over it change, not in every frame with some)
    /// and settles what its layers draw.
    pub(super) fn plan_shelter(
        &self,
        scene: &RenderScene,
        scatters: &crate::scatter::ScatterBatches,
        inputs: &mut PrepareShadowInputsOutputs,
    ) {
        let Some((_, frustum, key, redraw)) = &mut inputs.shelter else {
            return;
        };
        if let Some(x) = self.world.scatter.get() {
            let cache = &self.rw.cache;
            let crowns = x.crowns_key(
                scene,
                scatters,
                |c, r| frustum.intersects_sphere(c, r),
                |mesh| cache.meshes[mesh].revision,
                |material| cache.materials[material].revision,
            );
            *key ^= crowns;
            inputs.shelter_layers.all ^= crowns;
        }
        let layers = &mut inputs.shelter_layers;
        let (held, plans) = weather::Held::next(
            self.shadows.shelter_held,
            [layers.all, *key],
            layers.reach,
            self.info.shadow_map_size,
            if layers.sway.is_some() {
                weather::SHELTERS
            } else {
                2
            },
        );
        (layers.held, layers.plans) = (Some(held), plans);
        *redraw = plans != [weather::LayerPlan::default(); weather::SHELTERS];
        inputs.shelter_redraw = *redraw;
    }
}
