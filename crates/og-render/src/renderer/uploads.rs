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
        pooled: bool,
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
        let full = compact.is_none() && !pooled;
        let cache = &mut self.cache;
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
        let bytes = count * std::mem::size_of::<Vertex>() as u64;
        let Some(pipelines) =
            self.world.surfaces.as_ref().filter(|_| {
                bytes > 0 && bytes <= self.device.limits().max_storage_buffer_binding_size
            })
        else {
            return (
                self.upload_mesh(mesh_idx, &surface::fallback(mesh, kind), false, false),
                None,
            );
        };
        let vertices = crate::traffic::create_buffer(
            &self.device,
            &wgpu::BufferDescriptor {
                label: Some("simulation surface vertices"),
                size: bytes,
                usage: wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            },
        );
        let positions = self
            .cache
            .mesh_allocator
            .get_or_insert_with(|| crate::MeshAllocator::new(&self.device))
            .empty_positions();
        let indices: Vec<u32> = (0..count as u32).collect();
        let indices = crate::buffer_init(
            &self.device,
            &self.queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("simulation surface indices"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            },
        );
        let surface = pipelines.mesh(&self.device, &self.queue, mesh, &vertices, level);
        (
            GpuMesh {
                vertices,
                positions,
                pooled: None,
                pooled_positions: None,
                pooled_indices: None,
                slab: None,
                indices,
                index_count: count as u32,
                full: true,
                has_positions: false,
                compact: None,
                bounds: surface::bounds(mesh),
                revision: 0,
                foliage: None,
                simulated: true,
            },
            Some(surface),
        )
    }

    /// Use the same conservative box for CPU sorting and every GPU cull pass.
    /// A shared mesh takes the largest current/previous sway of its instances;
    /// this avoids adding a per-instance cull stream just for the margin.
    pub(crate) fn refresh_foliage_bounds(&mut self, scene: &RenderScene) {
        let scene_has_foliage = scene.mesh_foliage_all().iter().any(Option::is_some);
        if !scene_has_foliage && self.cache.meshes.iter().all(|m| m.foliage.is_none()) {
            return;
        }
        let winds = crate::foliage::foliage_winds(
            scene,
            self.history.previous_wind,
            [crate::wind_field::NO_GRID; 2],
        )
        .0;
        let mut sway = if scene_has_foliage {
            vec![0.0f32; self.cache.meshes.len()]
        } else {
            Vec::new()
        };
        let previous = if self.instances.previous_sway.len() == scene.objects.instances.len() {
            self.instances.previous_sway.as_slice()
        } else {
            &[]
        };
        // Only a scene with a foliage mesh walks its instances (a town of
        // 94,784 buildings and no foliage walked them every frame).
        if scene_has_foliage {
            for (i, inst) in scene.objects.instances.iter().enumerate() {
                if scene.mesh_foliage(inst.mesh).is_some() {
                    sway[inst.mesh.index()] = sway[inst.mesh.index()]
                        .max(inst.sway)
                        .max(previous.get(i).copied().unwrap_or(inst.sway));
                }
            }
        }
        for (i, mesh) in self.cache.meshes.iter_mut().enumerate() {
            let Some(source) = &scene.mesh_foliage_all()[i] else {
                if mesh.foliage.take().is_some() {
                    // set_mesh may have changed the geometry as well.
                    mesh.bounds = scene.meshes()[i]
                        .bounds()
                        .map(|(lo, hi)| ((lo + hi) * 0.5, (hi - lo) * 0.5));
                }
                continue;
            };
            if mesh
                .foliage
                .as_ref()
                .is_none_or(|f| !std::sync::Arc::ptr_eq(&f.source, source))
            {
                let data = &scene.meshes()[i];
                // Separate streams keep the 32-byte attachment fetch aligned.
                let mut stream = Vec::<[f32; 2]>::with_capacity(source.vertices.len() * 5);
                stream.extend_from_slice(bytemuck::cast_slice(&source.vertices));
                stream.extend(source.vertices.iter().map(crate::foliage::attachment_seeds));
                let vertices = crate::buffer_init(
                    &self.device,
                    &self.queue,
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("foliage vertices"),
                        contents: bytemuck::cast_slice(&stream),
                        usage: wgpu::BufferUsages::VERTEX,
                    },
                );
                mesh.foliage = Some(FoliageMesh {
                    vertices,
                    source: source.clone(),
                    card_mean: Default::default(),
                    // As its levels draw it: a thinned one's leaves larger.
                    rest: source
                        .rest_box(data.vertices.iter().map(|v| Vec3::from_array(v.position)))
                        .map(|(lo, hi)| ((lo + hi) * 0.5, (hi - lo) * 0.5)),
                    deformation: source
                        .bounds(data.vertices.iter().map(|v| Vec3::from_array(v.position))),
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
            mesh.bounds = f
                .rest
                .map(|(center, half)| (center, half + Vec3::splat(margin)));
        }
    }

    /// Plans and writes the frame of every visual body: the simulation
    /// surfaces the scene made visual ([`RenderScene::set_visual_body`]),
    /// their rest shapes this tick, the colliders near them and their
    /// conservative bounds. After [`Renderer::refresh_meshes`].
    pub(crate) fn refresh_visual(&mut self, scene: &RenderScene) {
        let Renderer {
            world,
            cache,
            device,
            queue,
            ..
        } = self;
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
                surface.visual = Some(pipelines.mesh(device, queue, topology));
            }
            let v = surface.visual.as_mut().expect("made above");
            v.bounds = crate::visual_sim::grown_bounds(&rest, v.topology.margin);
            let (lo, hi) = v.bounds;
            gpu.bounds = Some(((lo + hi) * 0.5, (hi - lo) * 0.5));
            bodies.push((i, rest));
        }
        // Visual garments: within their reach of this frame's skinned pose.
        let garments: Vec<_> = scene
            .objects
            .deformed_vertices
            .iter()
            .filter_map(|d| d.garment.as_ref())
            .filter_map(|g| {
                let body = g.visual.as_ref()?;
                let reach = body.reach.iter().fold(0.0f32, |m, &r| m.max(r));
                let margin = reach + body.radius.max(0.0) + body.backstop.max(0.0);
                Some((g.key, crate::visual_sim::grown_bounds(&g.targets, margin)))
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

    /// Uploads meshes the scene replaced since they were last uploaded: in
    /// place when the existing slab slot fits, else freeing the old slot and
    /// allocating fresh.
    pub(crate) fn refresh_meshes(&mut self, scene: &RenderScene) {
        let mut any_freed = false;
        for (i, &revision) in scene.mesh_revisions().iter().enumerate() {
            let Some(gpu) = self.cache.meshes.get(i) else {
                break;
            };
            let source = &scene.meshes()[i];
            if let Some(kind) = scene.mesh_surfaces[i] {
                let level = surface::subdivisions(scene.objects.cloth_subdivisions);
                if let Some(surface) = self.cache.surfaces[i]
                    .as_ref()
                    .filter(|s| s.matches(source, level))
                {
                    // A visual body's vertices are its GPU simulation's.
                    if gpu.revision != revision && scene.mesh_visual[i].is_none() {
                        surface.update(&self.queue, source);
                    }
                    let gpu = &mut self.cache.meshes[i];
                    gpu.bounds = surface::bounds(source);
                    gpu.revision = revision;
                } else {
                    if let Some(alloc) = &mut self.cache.mesh_allocator {
                        any_freed |= alloc.free(i);
                    }
                    let (mut fresh, surf) = self.upload_surface(i, source, kind, level);
                    fresh.revision = revision;
                    self.cache.meshes[i] = fresh;
                    self.cache.surfaces[i] = surf;
                }
                continue;
            }
            let pooled = self.pools_vertices(scene, i);
            if gpu.simulated {
                if let Some(alloc) = &mut self.cache.mesh_allocator {
                    any_freed |= alloc.free(i);
                }
                let mut fresh = self.upload_mesh(i, source, false, pooled);
                fresh.revision = revision;
                self.cache.meshes[i] = fresh;
                self.cache.surfaces[i] = None;
                continue;
            }
            if gpu.revision == revision {
                continue;
            }
            let compact = scene.mesh_encodings()[i] == VertexEncoding::Compact
                && scene.skins()[i].is_none()
                && scene.morphs()[i].is_none();
            if compact || gpu.compact.is_some() {
                if let Some(alloc) = &mut self.cache.mesh_allocator {
                    any_freed |= alloc.free(i);
                }
                let mut fresh = self.upload_mesh(i, source, compact, pooled);
                fresh.revision = revision;
                self.cache.meshes[i] = fresh;
                continue;
            }
            if source.vertices.is_empty() && source.indices.is_empty() {
                let alloc = self
                    .cache
                    .mesh_allocator
                    .get_or_insert_with(|| crate::MeshAllocator::new(&self.device));
                any_freed |= alloc.free(i);
                self.cache.meshes[i] = alloc.empty_mesh(revision);
                continue;
            }
            if !pooled {
                let vertices = crate::vertices_with_tangents(source);
                let updated = {
                    let cache = &mut self.cache;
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
                    let gpu = &mut self.cache.meshes[i];
                    gpu.bounds = bounds;
                    gpu.revision = revision;
                    continue;
                }
            }
            if let Some(alloc) = &mut self.cache.mesh_allocator {
                any_freed |= alloc.free(i);
            }
            let mut fresh = self.upload_mesh(i, source, false, pooled);
            fresh.revision = revision;
            self.cache.meshes[i] = fresh;
        }
        if any_freed {
            let cache = &mut self.cache;
            if let Some(alloc) = &mut cache.mesh_allocator {
                alloc.compact_if_fragmented(&self.device, &self.queue, &mut cache.meshes);
            }
        }
    }

    /// Uploads a compact mesh's f32 vertices and lean positions, for a pipeline
    /// that reads [`Vertex`] or [`POSITION_LAYOUT`] (a material that is not
    /// plain, a scatter, a skinned instance); nothing for a mesh that has them.
    pub(crate) fn ensure_full(&mut self, scene: &RenderScene, mesh: usize) {
        if self
            .cache
            .meshes
            .get(mesh)
            .is_none_or(|m| m.full || m.index_count == 0)
            || scene.meshes()[mesh].vertices.is_empty()
        {
            return;
        }
        let verts = crate::vertices_with_tangents(&scene.meshes()[mesh]);
        let cache = &mut self.cache;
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
    }

    /// Uploads the tightly-packed 12 B/vertex `positions` stream on demand for
    /// a meshlet-pooled mesh that is drawn through a non-meshlet `pos_only`
    /// path (e.g. legacy shadow / occluder fallback).
    pub(crate) fn ensure_positions(&mut self, scene: &RenderScene, mesh: usize) {
        if self
            .cache
            .meshes
            .get(mesh)
            .is_none_or(|m| m.has_positions || m.simulated || m.index_count == 0)
            || scene.meshes()[mesh].vertices.is_empty()
        {
            return;
        }
        let positions = self.upload_positions(&scene.meshes()[mesh]);
        let gpu = &mut self.cache.meshes[mesh];
        gpu.positions = positions;
        gpu.has_positions = true;
    }

    /// Whether mesh `i`'s f32 vertices live in the meshlet vertex pool
    /// alone: a clustered mesh no surface simulates, in a scene that draws
    /// meshlets ([`Self::meshlets`]).
    pub(crate) fn pools_vertices(&self, scene: &RenderScene, i: usize) -> bool {
        self.meshlets(scene)
            && scene
                .mesh_clusters_all()
                .get(i)
                .is_some_and(Option::is_some)
            && scene.mesh_surfaces.get(i).is_none_or(Option::is_none)
    }

    /// Keeps the meshlet path's pools in step with the scene's clustered
    /// meshes, right after their uploads: a mesh [`Self::pools_vertices`]
    /// takes is written into the vertex pool from the CPU, never into a
    /// buffer of its own first.
    pub(crate) fn sync_meshlet_pool(&mut self, scene: &RenderScene) -> u64 {
        if !(self.meshlets(scene) && scene.mesh_clusters_all().iter().any(Option::is_some)) {
            return 0;
        }
        let cache = &mut self.cache;
        let alloc = cache
            .mesh_allocator
            .get_or_insert_with(|| crate::MeshAllocator::new(&self.device));
        self.visibility
            .clusters(&self.device, &self.world.wind_field.lean_view)
            .sync(&self.device, &self.queue, scene, &mut cache.meshes, alloc)
    }
}
