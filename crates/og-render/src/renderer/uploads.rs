//! Mesh uploads; textures, materials and a frame's shadow layers and
//! environment in the modules below.

use super::*;

mod frame_resources;
mod materials;
mod textures;

pub(super) use materials::MaterialBindOutput;

impl Renderer {
    /// Tightly-packed 12-byte `[f32; 3]` position buffer for lean shadow and
    /// occluder depth passes on meshlet-pooled fallback meshes.
    fn upload_positions(&self, mesh: &MeshData) -> wgpu::Buffer {
        let pos: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| v.position).collect();
        let bytes: &[u8] = bytemuck::cast_slice(&pos);
        crate::buffer_init(
            &self.device,
            &self.queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("positions"),
                contents: if bytes.is_empty() { &[0u8; 16] } else { bytes },
                usage: wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
            },
        )
    }

    /// `mesh` on the GPU via [`MeshAllocator`]; `compact`: as
    /// [`VertexEncoding::Compact`], whose f32 vertices wait for a pipeline
    /// that reads them; `pooled`: the meshlet vertex pool holds its f32
    /// vertices, written there from the CPU ([`Renderer::pools_vertices`]),
    /// so it gets no vertex allocation in the geometry slabs.
    pub(crate) fn upload_mesh(
        &mut self,
        mesh_idx: usize,
        mesh: &MeshData,
        compact: bool,
        lazy: bool,
    ) -> GpuMesh {
        let compact = compact
            .then(|| compact::encode(mesh))
            .flatten()
            .map(|(v, dq)| {
                let buffer = crate::buffer_init(
                    &self.device,
                    &self.queue,
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("compact vertices"),
                        contents: bytemuck::cast_slice(&v),
                        usage: wgpu::BufferUsages::VERTEX,
                    },
                );
                (buffer, dq)
            });
        let bounds = mesh
            .bounds()
            .map(|(lo, hi)| ((lo + hi) * 0.5, (hi - lo) * 0.5));
        let full = compact.is_none() && !lazy;
        let cache = &mut self.rw.cache;
        let alloc = cache
            .mesh_allocator
            .get_or_insert_with(|| crate::MeshAllocator::new(&self.device));
        if full {
            let verts = crate::vertices_with_tangents(mesh);
            let a = alloc.alloc_full(
                &self.device,
                &self.queue,
                &mut cache.meshes,
                mesh_idx,
                &verts,
                &mesh.indices,
            );
            GpuMesh {
                vertices: a.vertices,
                positions: a.positions,
                pooled: a.pooled,
                pooled_positions: a.pooled_positions,
                pooled_indices: a.pooled_indices,
                slab: a.slab,
                full: a.full,
                has_positions: a.has_positions,
                compact: None,
                scattered: None,
                indices: a.indices,
                index_count: a.index_count,
                bounds,
                revision: 0,
                foliage: None,
                simulated: false,
            }
        } else {
            let (indices, pooled_indices) = alloc.alloc_indices_only(
                &self.device,
                &self.queue,
                &mut cache.meshes,
                mesh_idx,
                &mesh.indices,
            );
            GpuMesh {
                vertices: alloc.empty_vertices(),
                positions: alloc.empty_positions(),
                pooled: None,
                pooled_positions: None,
                pooled_indices,
                slab: None,
                full: false,
                has_positions: false,
                compact,
                scattered: None,
                indices,
                index_count: if mesh.vertices.is_empty() {
                    0
                } else {
                    mesh.indices.len() as u32
                },
                bounds,
                revision: 0,
                foliage: None,
                simulated: false,
            }
        }
    }

    pub(crate) fn upload_surface(
        &mut self,
        mesh_idx: usize,
        mesh: &MeshData,
        kind: SimulationSurface,
        level: u32,
    ) -> (GpuMesh, Option<crate::surface::SurfaceMesh>) {
        let count = mesh.indices.len() as u64 * u64::from(level * level);
        if self.world.surfaces.is_none() || !self.holds_vertices(count) {
            return (
                self.upload_mesh(mesh_idx, &surface::fallback(mesh, kind), false, false),
                None,
            );
        }
        let indices: Vec<u32> = (0..count as u32).collect();
        let gpu = self.written_mesh(count, &indices, surface::bounds(mesh));
        let pipelines = self.world.surfaces.as_ref().expect("checked above");
        let surface = pipelines.mesh(&self.device, &self.queue, mesh, &gpu.vertices, level);
        (gpu, Some(surface))
    }

    /// Whether one storage binding holds `count` vertices, and there are any.
    fn holds_vertices(&self, count: u64) -> bool {
        let bytes = count * std::mem::size_of::<Vertex>() as u64;
        bytes > 0 && bytes <= self.device.limits().max_storage_buffer_binding_size
    }

    /// A mesh of `vertices` vertices that a compute pass writes.
    fn written_mesh(
        &mut self,
        vertices: u64,
        indices: &[u32],
        bounds: Option<(Vec3, Vec3)>,
    ) -> GpuMesh {
        let positions = self
            .rw
            .cache
            .mesh_allocator
            .get_or_insert_with(|| crate::MeshAllocator::new(&self.device))
            .empty_positions();
        GpuMesh {
            vertices: crate::traffic::create_buffer(
                &self.device,
                &wgpu::BufferDescriptor {
                    label: Some("simulation surface vertices"),
                    size: vertices * std::mem::size_of::<Vertex>() as u64,
                    usage: wgpu::BufferUsages::VERTEX
                        | wgpu::BufferUsages::STORAGE
                        | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                },
            ),
            positions,
            pooled: None,
            pooled_positions: None,
            pooled_indices: None,
            slab: None,
            indices: crate::buffer_init(
                &self.device,
                &self.queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("simulation surface indices"),
                    contents: bytemuck::cast_slice(indices),
                    usage: wgpu::BufferUsages::INDEX,
                },
            ),
            index_count: indices.len() as u32,
            full: true,
            has_positions: false,
            compact: None,
            scattered: None,
            bounds,
            revision: 0,
            foliage: None,
            simulated: true,
        }
    }

    /// Uploads a coat's strands once; its guides move in
    /// [`Self::refresh_strands`]. A device without compute gets the ribbons
    /// expanded here, every frame. True if a slab allocation was freed.
    fn upload_strands(
        &mut self,
        scene: &RenderScene,
        i: usize,
        draw: &crate::strands::StrandDraw,
        revision: u64,
    ) -> bool {
        let points = &scene.meshes()[i];
        let bounds = crate::strands::bounds(&draw.coat, points);
        let cache = &mut self.rw.cache;
        if cache.strands[i].as_ref().is_some_and(|s| s.of(draw)) {
            cache.meshes[i].bounds = bounds;
            cache.meshes[i].revision = revision;
            return false;
        }
        let freed = cache
            .mesh_allocator
            .as_mut()
            .is_some_and(|alloc| alloc.free(i));
        cache.surfaces[i] = None;
        let count = draw.coat.vertices();
        let (mut fresh, strands) = if self.world.strands.is_some() && self.holds_vertices(count) {
            let gpu = self.written_mesh(count, &draw.coat.indices(), bounds);
            let pipelines = self.world.strands.as_ref().expect("checked above");
            let strands = pipelines.mesh(&self.device, &self.queue, draw, points, &gpu.vertices);
            (gpu, Some(strands))
        } else {
            let eye = crate::strands::eye(&scene.frame.camera, &strands_transform(scene, i));
            let ribbons = crate::strands::ribbons(draw, points, eye);
            (self.upload_mesh(i, &ribbons, false, false), None)
        };
        fresh.revision = revision;
        self.rw.cache.meshes[i] = fresh;
        self.rw.cache.strands[i] = strands;
        freed
    }

    /// Uploads where every coat's guides, scalp and contacts are this
    /// frame, and the eye its strands turn to.
    pub(crate) fn refresh_strands(&mut self, scene: &RenderScene) {
        let Some(pipelines) = &self.world.strands else {
            return;
        };
        let cache = &mut self.rw.cache;
        // Each coat's first instance.
        let mut at = vec![None; cache.strands.len()];
        for i in &scene.objects.instances {
            if let Some(Some(_)) = cache.strands.get(i.mesh.index()) {
                at[i.mesh.index()].get_or_insert(i.transform);
            }
        }
        for (i, slot) in cache.strands.iter_mut().enumerate() {
            let (Some(strands), Some(Some(draw))) = (slot, scene.mesh_strands.get(i)) else {
                continue;
            };
            let transform = at[i].unwrap_or(Mat4::IDENTITY);
            pipelines.prepare(
                &self.device,
                &self.queue,
                strands,
                draw,
                &scene.meshes()[i],
                scene.mesh_revisions()[i],
                crate::strands::eye(&scene.frame.camera, &transform),
            );
        }
    }

    /// Lays the hair of every coat the scene draws out in the field's buffer
    /// from its vec4 `at`, `room` of them, for the frame's compute to fill.
    pub(crate) fn prepare_coats(&mut self, scene: &RenderScene, at: usize, room: usize) {
        let Some(pipelines) = &mut self.world.strands else {
            return;
        };
        let mut transforms = vec![Vec::new(); self.rw.cache.strands.len()];
        for i in &scene.objects.instances {
            if let Some(Some(_)) = self.rw.cache.strands.get(i.mesh.index()) {
                transforms[i.mesh.index()].push(i.transform);
            }
        }
        let mut coats: Vec<_> = (self.rw.cache.strands.iter().zip(transforms).enumerate())
            .filter_map(|(i, (s, transforms))| {
                let draw = scene.mesh_strands[i].as_ref()?;
                Some(crate::systems::groom::CoatAt {
                    slot: i,
                    mesh: s.as_ref()?,
                    capsules: &draw.capsules,
                    bounds: self.rw.cache.meshes[i].bounds?,
                    transforms: Some(transforms).filter(|t| !t.is_empty())?,
                })
            })
            .collect();
        let lamps: Vec<_> = (self.lights.on_hair.iter())
            .map(|&i| &scene.lighting.lights[i])
            .map(|l| l.position.extend(l.range))
            .collect();
        let most_lamps = self.lights.on_hair_most;
        let eye = scene.frame.camera.position;
        crate::systems::groom::keep_largest(&mut coats, most_lamps, eye, room);
        pipelines.prepare_volumes(
            &self.device,
            &self.queue,
            (&self.lights.field, at..at + room),
            (
                scene
                    .lighting
                    .light
                    .direction_to_light
                    .normalize_or(glam::Vec3::Y),
                &lamps,
                most_lamps,
            ),
            (&scene.frame.camera, self.height as f32),
            &coats,
        );
    }

    /// The lamps of the scene that reach a coat it draws.
    pub(crate) fn lamps_on_hair(&self, scene: &RenderScene) -> Vec<usize> {
        let boxes: Vec<_> = (scene.objects.instances.iter())
            .filter(|i| matches!(self.rw.cache.strands.get(i.mesh.index()), Some(Some(_))))
            .filter_map(|i| {
                let bounds = self.rw.cache.meshes[i.mesh.index()].bounds?;
                Some(crate::systems::groom::boxed(bounds, i.transform))
            })
            .collect();
        (scene.lighting.lights.iter().enumerate())
            .filter(|(_, l)| {
                l.intensity > 0.0
                    && boxes.iter().any(|(centre, half)| {
                        let past = (l.position - centre).abs() - half;
                        past.max(glam::Vec3::ZERO).length() < l.range
                    })
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// How many coats the scene draws, how often in all and their contacts.
    pub(crate) fn count_coats(&self, scene: &RenderScene) -> [usize; 3] {
        let strands = &self.rw.cache.strands;
        if strands.iter().all(Option::is_none) {
            return [0; 3];
        }
        let mut drawn = vec![0; strands.len()];
        for i in &scene.objects.instances {
            if let Some(Some(_)) = strands.get(i.mesh.index()) {
                drawn[i.mesh.index()] += 1;
            }
        }
        let contacts = (drawn.iter().zip(&scene.mesh_strands))
            .filter(|(n, _)| **n > 0)
            .filter_map(|(_, draw)| Some(draw.as_ref()?.capsules.len()));
        [
            drawn.iter().filter(|n| **n > 0).count(),
            drawn.iter().sum(),
            contacts.sum(),
        ]
    }

    /// Use the same conservative box for CPU sorting and every GPU cull pass.
    /// A shared mesh takes the largest current/previous sway of its instances;
    /// this avoids adding a per-instance cull stream just for the margin.
    pub(crate) fn refresh_foliage_bounds(&mut self, scene: &RenderScene) {
        let scene_has_foliage = scene.mesh_foliage_all().iter().any(Option::is_some);
        if !scene_has_foliage && self.rw.cache.meshes.iter().all(|m| m.foliage.is_none()) {
            return;
        }
        let winds = crate::foliage::foliage_winds(
            scene,
            self.temporal.history.previous_wind,
            [crate::wind_field::NO_GRID; 2],
        )
        .0;
        let mut bounds_changed = false;
        if scene_has_foliage {
            let n = scene.objects.instances.len();
            let kept = scene.objects.kept;
            let meshes_len = self.rw.cache.meshes.len();
            let foliage_serial = scene.foliage_serial();
            let asset_rev = self.rw.cache.asset_rev;
            let can_reuse = kept.list != 0
                && scene.objects.dirty_instances.is_empty()
                && kept.count >= n
                && self.rw.instances.previous_sway.len() == n
                && self.rw.phases.foliage_sway.len() == meshes_len
                && self.rw.instances.sway_rev.is_some_and(|sway_rev| {
                    self.rw.phases.foliage_sway_key.is_some_and(|k| {
                        k.0 == scene.id()
                            && (k.1 == kept.list || (kept.from != 0 && k.1 == kept.from))
                            && k.2 == scene.meshlet_serial()
                            && k.3 == foliage_serial
                            && k.4 == asset_rev
                            && k.5 == self.rw.cache.meshes_ready
                            && k.6 == meshes_len
                            && k.7 == sway_rev
                    })
                });
            if can_reuse {
                if let Some(sway_rev) = self.rw.instances.sway_rev {
                    self.rw.phases.foliage_sway_key = Some((
                        scene.id(),
                        kept.list,
                        scene.meshlet_serial(),
                        foliage_serial,
                        asset_rev,
                        self.rw.cache.meshes_ready,
                        meshes_len,
                        sway_rev,
                    ));
                }
            } else {
                self.rw.phases.foliage_sway.clear();
                self.rw.phases.foliage_sway.resize(meshes_len, 0.0);
                let previous = if self.rw.instances.previous_sway.len() == n {
                    self.rw.instances.previous_sway.as_slice()
                } else {
                    &[]
                };
                for (i, inst) in scene.objects.instances.iter().enumerate() {
                    if scene.mesh_foliage(inst.mesh).is_some() {
                        let slot = &mut self.rw.phases.foliage_sway[inst.mesh.index()];
                        *slot = (*slot)
                            .max(inst.sway)
                            .max(previous.get(i).copied().unwrap_or(inst.sway));
                    }
                }
                self.rw.phases.foliage_sway_key = if kept.list != 0
                    && self.rw.instances.previous_sway.len() == n
                    && let Some(sway_rev) = self.rw.instances.sway_rev
                {
                    Some((
                        scene.id(),
                        kept.list,
                        scene.meshlet_serial(),
                        foliage_serial,
                        asset_rev,
                        self.rw.cache.meshes_ready,
                        meshes_len,
                        sway_rev,
                    ))
                } else {
                    None
                };
            }
        }
        let sway = &self.rw.phases.foliage_sway;
        for (i, mesh) in self.rw.cache.meshes.iter_mut().enumerate() {
            if mesh.revision == DEFERRED_REVISION {
                continue;
            }
            let Some(source) = &scene.mesh_foliage_all()[i] else {
                if mesh.foliage.take().is_some() {
                    // set_mesh may have changed the geometry as well.
                    mesh.bounds = scene.meshes()[i]
                        .bounds()
                        .map(|(lo, hi)| ((lo + hi) * 0.5, (hi - lo) * 0.5));
                    bounds_changed = true;
                }
                continue;
            };
            if mesh
                .foliage
                .as_ref()
                .is_none_or(|f| !std::sync::Arc::ptr_eq(&f.source, source))
            {
                let data = &scene.meshes()[i];
                let half = |(lo, hi)| ((lo + hi) * 0.5, (hi - lo) * 0.5);
                let anchors =
                    || (source.vertices.iter()).map(|v| Vec3::new(v.leaf[0], v.leaf[1], v.leaf[2]));
                mesh.foliage = Some(FoliageMesh {
                    source: source.clone(),
                    card_mean: Default::default(),
                    // As its levels draw it: a thinned one's leaves larger.
                    rest: source
                        .rest_box(data.vertices.iter().map(|v| Vec3::from_array(v.position)))
                        .map(half),
                    deformation: source
                        .bounds(data.vertices.iter().map(|v| Vec3::from_array(v.position))),
                    anchors: (
                        source.rest_box(anchors()).map(half),
                        source.bounds(anchors()),
                    ),
                });
            }
            let f = mesh.foliage.as_ref().unwrap();
            let margin = winds
                .iter()
                .map(|w| {
                    f.deformation.deform_margin(
                        crate::wind_field::lean_cap(Some(*w).filter(|w| w.strength > 0.0), false)
                            .max(self.world.wind_field.lean_cap()),
                    )
                })
                .fold(0.0f32, f32::max)
                * sway[i].max(1.0);
            let new_bounds = f
                .rest
                .map(|(center, half)| (center, half + Vec3::splat(margin)));
            if mesh.bounds != new_bounds {
                mesh.bounds = new_bounds;
                bounds_changed = true;
            }
        }
        if bounds_changed {
            self.rw.cache.mesh_bounds_rev = self.rw.cache.mesh_bounds_rev.wrapping_add(1);
        }
    }

    /// Plans and writes the frame of every visual body: the simulation
    /// surfaces the scene made visual ([`RenderScene::set_visual_body`]),
    /// their rest shapes this tick, the colliders near them and their
    /// conservative bounds. After [`Renderer::refresh_meshes`].
    pub(crate) fn refresh_visual(&mut self, scene: &RenderScene) {
        let Renderer {
            world,
            rw,
            device,
            queue,
            ..
        } = self;
        let cache = &mut rw.cache;
        let Some(pipelines) = world.visual.as_mut() else {
            return;
        };
        let mut bodies = Vec::new();
        for (i, (gpu, surface_slot)) in cache
            .meshes
            .iter_mut()
            .zip(cache.surfaces.iter_mut())
            .enumerate()
        {
            let Some(surface) = surface_slot.as_mut() else {
                continue;
            };
            let Some(body) = scene.mesh_visual.get(i).and_then(Option::as_ref) else {
                surface.visual = None;
                continue;
            };
            let kind = scene.mesh_surfaces[i];
            let (rest, triangles) = crate::visual_sim::rest_of(&scene.meshes()[i]);
            if surface
                .visual
                .as_ref()
                .is_none_or(|v| !v.topology.matches(kind, body, &rest, &triangles))
            {
                let topology = crate::visual_sim::Topology::build(kind, body, &rest, &triangles);
                surface.visual = Some(pipelines.mesh(device, topology));
            }
            let v = surface.visual.as_mut().expect("made above");
            v.bounds = crate::visual_sim::grown_bounds(&rest, v.topology.margin);
            let (lo, hi) = v.bounds;
            gpu.bounds = Some(((lo + hi) * 0.5, (hi - lo) * 0.5));
            bodies.push((i, rest));
        }
        // Visual garments: within their reach of this frame's skinned pose.
        let mut seen = std::collections::HashSet::new();
        let garments: Vec<_> = scene
            .objects
            .deformed_vertices
            .iter()
            .filter_map(|d| d.garment.as_ref())
            .filter_map(|g| {
                let body = g.visual.as_ref()?;
                if !seen.insert(g.key.0) {
                    return None;
                }
                let reach = body.reach.iter().fold(0.0f32, |m, &r| m.max(r));
                let margin = reach + body.radius.max(0.0) + body.backstop.max(0.0);
                Some((g.key.0, crate::visual_sim::grown_bounds(&g.targets, margin)))
            })
            .collect();
        pipelines.garment_lists.clear();
        if bodies.is_empty() && garments.is_empty() {
            return;
        }
        let mut bounds: Vec<_> = bodies
            .iter()
            .map(|&(i, _)| {
                let s = cache.surfaces[i].as_ref().expect("a surface");
                s.visual.as_ref().expect("a visual body").bounds
            })
            .collect();
        bounds.extend(garments.iter().map(|&(_, b)| b));
        let mut lists = pipelines.write_colliders(device, queue, &scene.world.colliders, &bounds);
        let garment_lists = lists.split_off(bodies.len());
        pipelines.garment_lists = garments
            .iter()
            .map(|&(key, _)| key)
            .zip(garment_lists)
            .collect();
        let dt = if scene.frame.tick_rate > 0.0 {
            1.0 / scene.frame.tick_rate
        } else {
            1.0 / 60.0
        };
        for ((i, rest), list) in bodies.into_iter().zip(lists) {
            let body = scene.mesh_visual[i].as_ref().expect("visual");
            let surface = cache.surfaces[i].as_mut().expect("a surface");
            let crate::surface::SurfaceMesh { source, visual, .. } = surface;
            pipelines.prepare(
                device,
                queue,
                visual.as_mut().expect("a visual body"),
                body,
                &rest,
                &rest,
                1.0,
                &[],
                scene.frame.tick,
                dt,
                list,
                Mat4::IDENTITY,
                scene.frame.origin,
                &scene.world.force_fields,
                &scene.world.water,
                source,
            );
        }
    }

    /// Leaves mesh slot `i` as one whose mesh is not uploaded yet: no
    /// geometry, skin or surface, at [`DEFERRED_REVISION`]. (Its blendshape
    /// range is packed again with the upload, `set_skin`.) True if a slab
    /// allocation was freed.
    pub(crate) fn empty_mesh_slot(&mut self, i: usize) -> bool {
        let cache = &mut self.rw.cache;
        let alloc = cache
            .mesh_allocator
            .get_or_insert_with(|| crate::MeshAllocator::new(&self.device));
        let freed = alloc.free(i);
        cache.meshes[i] = alloc.empty_mesh(DEFERRED_REVISION);
        cache.surfaces[i] = None;
        cache.strands[i] = None;
        cache.skins[i] = None;
        cache.joint_boxes[i].clear();
        cache.morph_reaches[i].clear();
        cache.asset_rev = cache.asset_rev.wrapping_add(1);
        cache.mesh_bounds_rev = cache.mesh_bounds_rev.wrapping_add(1);
        freed
    }

    /// Uploads or updates one mesh slot `i` to `revision`. Returns `true` if
    /// an existing slab allocation was freed.
    pub(crate) fn upload_mesh_slot(
        &mut self,
        scene: &RenderScene,
        i: usize,
        revision: u64,
        scattered: bool,
    ) -> bool {
        let source = &scene.meshes()[i];
        if let Some(draw) = &scene.mesh_strands[i] {
            return self.upload_strands(scene, i, draw, revision);
        }
        self.rw.cache.strands[i] = None;
        let gpu_simulated = self.rw.cache.meshes[i].simulated;
        let gpu_revision = self.rw.cache.meshes[i].revision;
        let gpu_lazy = {
            let gpu = &self.rw.cache.meshes[i];
            gpu.compact.is_some() || gpu.scattered.is_some()
        };
        if let Some(kind) = scene.mesh_surfaces[i] {
            let level = surface::subdivisions(scene.objects.cloth_subdivisions);
            if let Some(surface) = self.rw.cache.surfaces[i]
                .as_ref()
                .filter(|s| s.matches(source, level))
            {
                if gpu_revision != revision && scene.mesh_visual[i].is_none() {
                    surface.update(&self.queue, source);
                }
                let gpu = &mut self.rw.cache.meshes[i];
                gpu.bounds = surface::bounds(source);
                gpu.revision = revision;
                return false;
            }
            let freed = self
                .rw
                .cache
                .mesh_allocator
                .as_mut()
                .is_some_and(|alloc| alloc.free(i));
            let (mut fresh, surf) = self.upload_surface(i, source, kind, level);
            fresh.revision = revision;
            self.rw.cache.meshes[i] = fresh;
            self.rw.cache.surfaces[i] = surf;
            return freed;
        }
        let pooled = self.pools_vertices(scene, i);
        if gpu_simulated {
            let freed = self
                .rw
                .cache
                .mesh_allocator
                .as_mut()
                .is_some_and(|alloc| alloc.free(i));
            let mut fresh = self.upload_mesh(i, source, false, pooled);
            fresh.revision = revision;
            self.rw.cache.meshes[i] = fresh;
            self.rw.cache.surfaces[i] = None;
            return freed;
        }
        let compact = scene.mesh_encodings()[i] == VertexEncoding::Compact
            && scene.skins()[i].is_none()
            && scene.morphs()[i].is_none();
        if compact || scattered || gpu_lazy {
            let freed = self
                .rw
                .cache
                .mesh_allocator
                .as_mut()
                .is_some_and(|alloc| alloc.free(i));
            let mut fresh = self.upload_mesh(i, source, compact, pooled || scattered);
            fresh.revision = revision;
            self.rw.cache.meshes[i] = fresh;
            if scattered {
                self.ensure_scattered(scene, i);
            }
            return freed;
        }
        if source.vertices.is_empty() && source.indices.is_empty() {
            let alloc = self
                .rw
                .cache
                .mesh_allocator
                .get_or_insert_with(|| crate::MeshAllocator::new(&self.device));
            let freed = alloc.free(i);
            self.rw.cache.meshes[i] = alloc.empty_mesh(revision);
            return freed;
        }
        if !pooled && gpu_revision != DEFERRED_REVISION {
            let vertices = crate::vertices_with_tangents(source);
            let updated = {
                let cache = &mut self.rw.cache;
                cache.mesh_allocator.as_mut().is_some_and(|alloc| {
                    alloc.try_update_in_place(
                        &self.queue,
                        i,
                        &mut cache.meshes[i],
                        &vertices,
                        &source.indices,
                    )
                })
            };
            if updated {
                let bounds = source
                    .bounds()
                    .map(|(lo, hi)| ((lo + hi) * 0.5, (hi - lo) * 0.5));
                let gpu = &mut self.rw.cache.meshes[i];
                gpu.bounds = bounds;
                gpu.revision = revision;
                return false;
            }
        }
        let freed = self
            .rw
            .cache
            .mesh_allocator
            .as_mut()
            .is_some_and(|alloc| alloc.free(i));
        let mut fresh = self.upload_mesh(i, source, false, pooled);
        fresh.revision = revision;
        self.rw.cache.meshes[i] = fresh;
        freed
    }

    /// Uploads what the scattered copies of a mesh draw ([`crate::Scattered`]);
    /// nothing for a mesh that has it.
    pub(crate) fn ensure_scattered(&mut self, scene: &RenderScene, mesh: usize) {
        let Some(gpu) = self.rw.cache.meshes.get_mut(mesh) else {
            return;
        };
        let foliage = scene.mesh_foliage_all()[mesh].as_ref();
        let held = gpu.scattered.as_ref().is_some_and(|s| {
            s.foliage.as_ref().map(|f| std::sync::Arc::as_ptr(&f.2))
                == foliage.map(std::sync::Arc::as_ptr)
        });
        if held || gpu.index_count == 0 || gpu.revision == DEFERRED_REVISION {
            return;
        }
        let source = &scene.meshes()[mesh];
        let used = source.indices.iter().max().map_or(0, |&i| i as usize + 1);
        let vertices: Vec<crate::ScatterVertex> = source.vertices
            [..used.min(source.vertices.len())]
            .iter()
            .map(Into::into)
            .collect();
        if vertices.is_empty() {
            return;
        }
        let upload = |label, contents: &[u8]| {
            crate::buffer_init(
                &self.device,
                &self.queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents,
                    usage: wgpu::BufferUsages::VERTEX,
                },
            )
        };
        gpu.scattered = Some(crate::Scattered {
            vertices: upload("scattered vertices", bytemuck::cast_slice(&vertices)),
            foliage: foliage.map(|f| {
                let own = &f.vertices[..used.min(f.vertices.len())];
                // Separate streams keep the 32-byte attachment fetch aligned.
                let mut stream = Vec::<[f32; 2]>::with_capacity(own.len() * 5);
                stream.extend_from_slice(bytemuck::cast_slice(own));
                stream.extend(own.iter().map(crate::foliage::attachment_seeds));
                let seeds = std::mem::size_of_val(own) as u64;
                let buffer = upload("foliage vertices", bytemuck::cast_slice(&stream));
                (buffer, seeds, f.clone())
            }),
        });
    }

    /// Uploads the f32 vertices and lean positions of a mesh that is compact or
    /// scattered, for a pipeline that reads [`Vertex`] or [`POSITION_LAYOUT`] (a
    /// material that is not plain, a skinned instance); nothing for a mesh that
    /// has them.
    pub(crate) fn ensure_full(&mut self, scene: &RenderScene, mesh: usize) {
        if self
            .rw
            .cache
            .meshes
            .get(mesh)
            .is_none_or(|m| m.full || m.index_count == 0 || m.revision == DEFERRED_REVISION)
            || scene.meshes()[mesh].vertices.is_empty()
        {
            return;
        }
        let verts = crate::vertices_with_tangents(&scene.meshes()[mesh]);
        let cache = &mut self.rw.cache;
        let alloc = cache
            .mesh_allocator
            .get_or_insert_with(|| crate::MeshAllocator::new(&self.device));
        alloc.alloc_vertices_for_existing(
            &self.device,
            &self.queue,
            &mut cache.meshes,
            mesh,
            &verts,
        );
        cache.asset_rev = cache.asset_rev.wrapping_add(1);
    }

    /// Uploads the tightly-packed 12 B/vertex `positions` stream on demand for
    /// a meshlet-pooled mesh that is drawn through a non-meshlet `pos_only`
    /// path (e.g. legacy shadow / occluder fallback).
    pub(crate) fn ensure_positions(&mut self, scene: &RenderScene, mesh: usize) {
        if self.rw.cache.meshes.get(mesh).is_none_or(|m| {
            m.has_positions || m.simulated || m.index_count == 0 || m.revision == DEFERRED_REVISION
        }) || scene.meshes()[mesh].vertices.is_empty()
        {
            return;
        }
        let positions = self.upload_positions(&scene.meshes()[mesh]);
        let gpu = &mut self.rw.cache.meshes[mesh];
        gpu.positions = positions;
        gpu.has_positions = true;
        self.rw.cache.asset_rev = self.rw.cache.asset_rev.wrapping_add(1);
    }

    /// Whether mesh `i`'s f32 vertices live in the meshlet vertex pool
    /// alone: a clustered mesh no surface simulates, in a scene that draws
    /// meshlets ([`Self::meshlets`]). One that only scatters have draws by
    /// neither ([`crate::GpuMesh::only_scattered`]).
    pub(crate) fn pools_vertices(&self, scene: &RenderScene, i: usize) -> bool {
        self.meshlets(scene)
            && scene
                .mesh_clusters_all()
                .get(i)
                .is_some_and(Option::is_some)
            && !scene.mesh_simulated(i)
    }

    /// Keeps the meshlet path's pools in step with the scene's clustered
    /// meshes, right after their uploads: a mesh [`Self::pools_vertices`]
    /// takes is written into the vertex pool from the CPU, never into a
    /// buffer of its own first.
    pub(crate) fn sync_meshlet_pool(&mut self, scene: &RenderScene) -> u64 {
        if !(self.meshlets(scene) && scene.mesh_clusters_all().iter().any(Option::is_some)) {
            return 0;
        }
        let cache = &mut self.rw.cache;
        let alloc = cache
            .mesh_allocator
            .get_or_insert_with(|| crate::MeshAllocator::new(&self.device));
        self.rw
            .visibility
            .clusters(&self.device, &self.world.wind_field.lean_view)
            .sync(&self.device, &self.queue, scene, &mut cache.meshes, alloc)
    }
}

/// Where the scene draws a coat: its strands turn towards the eye as its
/// first instance sees it.
fn strands_transform(scene: &RenderScene, mesh: usize) -> Mat4 {
    drawn_at(scene, mesh).unwrap_or(Mat4::IDENTITY)
}

/// Where the scene draws a mesh's first instance, if any.
fn drawn_at(scene: &RenderScene, mesh: usize) -> Option<Mat4> {
    let mut instances = scene.objects.instances.iter();
    let first = instances.find(|i| i.mesh.index() == mesh)?;
    Some(first.transform)
}
