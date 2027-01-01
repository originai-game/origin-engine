//! The garment's visual pose only. Four compute bindings; the lit and
//! prepass shaders keep reading their existing deformation palette slots.

use crate::visual_sim::{Topology, VisualMesh, VisualPipelines};
use crate::{Deferred, GarmentDeformation, GarmentTopology};
use rustc_hash::FxHashMap;
use std::sync::Arc;

pub(crate) const WGSL: &str = concat!(wgsl!("skinning.wgsl"), wgsl!("garment.wgsl"));

pub(crate) struct Mesh {
    topology: Arc<GarmentTopology>,
    input: wgpu::Buffer,
    adjacency: wgpu::Buffer,
    points: wgpu::Buffer,
    group: crate::gpu::bind_cache::SingleBindCache<wgpu::TextureView>,
    initialized: bool,
    /// The GPU simulation of a visual garment (SIMULATION_VISUAL).
    visual: Option<VisualMesh>,
}

impl Mesh {
    pub(crate) fn bytes(&self) -> u64 {
        self.input.size()
            + self.adjacency.size()
            + self.points.size()
            + self.visual.as_ref().map_or(0, VisualMesh::bytes)
    }
}

pub(crate) struct Pipelines {
    layout: wgpu::BindGroupLayout,
    pose: Deferred<wgpu::ComputePipeline>,
    scatter: Deferred<wgpu::ComputePipeline>,
}

fn adjacency(t: &GarmentTopology) -> Vec<u32> {
    let mut incident = vec![Vec::new(); t.rest.len()];
    for (f, triangle) in t.triangles.iter().enumerate() {
        for &p in triangle {
            incident[p as usize].push(f as u32);
        }
    }
    let offset = 4 + t.triangles.len() * 3;
    let faces = offset + t.rest.len() + 1;
    let mut data = vec![t.triangles.len() as u32, offset as u32, faces as u32, 0];
    data.extend(t.triangles.iter().flatten());
    let mut end = 0;
    for faces in &incident {
        data.push(end);
        end += faces.len() as u32;
    }
    data.push(end);
    data.extend(incident.into_iter().flatten());
    data[3] = data.len() as u32;
    for &(point, sign) in &t.vertices {
        data.extend([point, sign.to_bits()]);
    }
    if let Some(proxy) = &t.proxy {
        for &(ids, weights) in &proxy.bindings {
            data.extend(ids);
            data.extend(weights.map(f32::to_bits));
        }
        if let Some(outward) = &proxy.outward {
            for n in outward {
                data.extend(n.to_array().map(f32::to_bits));
            }
        }
    }
    data
}

impl Pipelines {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let mut entries: Vec<_> = (0..3)
            .map(|binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage {
                        read_only: binding < 2,
                    },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            })
            .collect();
        // The joint palette (skin.rs), a data texture.
        entries.push(wgpu::BindGroupLayoutEntry {
            binding: 3,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: wgpu::TextureFormat::Rgba32Float,
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("garment draw"),
            entries: &entries,
        });
        let pipeline = |entry: &'static str| {
            let device = device.clone();
            let layout = layout.clone();
            Deferred::anywhere(move || {
                crate::traffic::create_compute_pipeline(
                    &device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some(entry),
                        layout: Some(&device.create_pipeline_layout(
                            &wgpu::PipelineLayoutDescriptor {
                                label: Some("garment draw"),
                                bind_group_layouts: &[Some(&layout)],
                                immediate_size: 0,
                            },
                        )),
                        module: &crate::gpu::shader_module(
                            &device,
                            wgpu::ShaderModuleDescriptor {
                                label: Some("garment draw"),
                                source: wgpu::ShaderSource::Wgsl(WGSL.into()),
                            },
                        ),
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        Self {
            pose: pipeline("pose"),
            scatter: pipeline("scatter"),
            layout,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn encode(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut crate::Encoder,
        cache: &mut FxHashMap<(u64, usize), Mesh>,
        scene: &crate::RenderScene,
        draws: &[(u32, u32)],
        output: &wgpu::TextureView,
        previous: Option<u32>,
        visual: Option<&VisualPipelines>,
    ) {
        // All primitives of an entity share one welded pose. Choose a stable
        // owner independently of material draw order, retaining per-draw history.
        let mut ordered: Vec<_> = draws
            .iter()
            .map(|&(d, first)| {
                (
                    scene.objects.deformed_vertices[d as usize]
                        .garment
                        .as_ref()
                        .expect("garment draw"),
                    first,
                )
            })
            .collect();
        ordered.sort_unstable_by_key(|(g, _)| g.key);
        cache.retain(|key, _| ordered.binary_search_by_key(key, |(g, _)| g.key).is_ok());
        let mut contacts = Vec::new();
        let mut due = Vec::new();
        let mut owner = None;
        for &(g, first) in &ordered {
            let expected_rows = REST_FROM + REST_ROWS * g.topology.rest.len() + tail_rows(g);
            let expected_bytes = expected_rows as u64 * 16;
            let needs_build = cache.get(&g.key).is_none_or(|mesh| {
                !Arc::ptr_eq(&mesh.topology, &g.topology) || mesh.input.size() != expected_bytes
            });
            let mesh = if needs_build {
                let rows = inputs(g, first, previous, true);
                let built = self.mesh(device, queue, g, bytemuck::cast_slice(&rows));
                cache.insert(g.key, built);
                cache.get_mut(&g.key).expect("inserted above")
            } else {
                let mesh = cache.get_mut(&g.key).expect("checked above");
                let reset = !mesh.initialized || scene.frame.camera_cut;
                let head = input_head(g, first, previous, reset);
                let tail = input_tail(g);
                let tail_offset = (REST_FROM + REST_ROWS * g.topology.rest.len()) as u64 * 16;
                crate::traffic::write_buffer(queue, &mesh.input, 0, bytemuck::cast_slice(&head));
                if !tail.is_empty() {
                    crate::traffic::write_buffer(
                        queue,
                        &mesh.input,
                        tail_offset,
                        bytemuck::cast_slice(&tail),
                    );
                }
                mesh
            };
            if owner == Some(g.key.0) {
                mesh.visual = None;
                continue;
            }
            owner = Some(g.key.0);
            let solver = visual.filter(|v| simulate(device, queue, v, mesh, g, scene).is_some());
            if solver.is_some() {
                let sim = mesh.visual.as_mut().expect("simulated");
                due.extend(sim.due());
                if g.visual.as_ref().is_some_and(|b| b.thickness > 0.) {
                    contacts.push((g.key, sim.bounds, sim.plan.steps > 0));
                }
            }
            let params = [
                g.points.len() as f32,
                if solver.is_some() {
                    1.
                } else if placed(g) {
                    0.
                } else {
                    -1.
                },
                f32::from(g.topology.proxy.is_some()),
                g.blend,
            ];
            crate::traffic::write_buffer(
                queue,
                &mesh.input,
                10 * 16,
                bytemuck::cast_slice(&params),
            );
        }
        if let Some(v) = visual {
            v.encode(encoder, &due, true);
        }
        // Sweep the bounds once. Freeze both sides before any corrections.
        if let Some(v) = visual
            && contacts.iter().any(|c| c.2)
        {
            contacts.sort_by(|(_, (a, _), _), (_, (b, _), _)| a.x.total_cmp(&b.x));
            let mut pairs = Vec::new();
            let mut frozen = std::collections::HashSet::new();
            for (i, &(key, (lo, hi), step)) in contacts.iter().enumerate() {
                for &(peer, (other_lo, other_hi), peer_step) in &contacts[i + 1..] {
                    if other_lo.x > hi.x {
                        break;
                    }
                    if (!step && !peer_step) || lo.cmpgt(other_hi).any() || hi.cmplt(other_lo).any()
                    {
                        continue;
                    }
                    for id in [key, peer] {
                        if frozen.insert(id) {
                            v.freeze_contacts(encoder, cache[&id].visual.as_ref().unwrap());
                        }
                    }
                    if step {
                        pairs.push((key, peer));
                    }
                    if peer_step {
                        pairs.push((peer, key));
                    }
                }
            }
            pairs.sort_unstable();
            for (key, peer) in pairs {
                let mesh = &cache[&key];
                v.separate(
                    device,
                    encoder,
                    mesh.visual.as_ref().unwrap(),
                    cache[&peer].visual.as_ref().unwrap(),
                    &mesh.points,
                );
            }
        }
        let mut posed = None;
        for (g, _) in ordered {
            let shared = posed.filter(|&(id, _)| id == g.key.0);
            if let Some(key) = shared {
                let offset = g.points.len() as u64 * 16;
                encoder.copy_buffer_to_buffer(
                    &cache[&key].points,
                    offset,
                    &cache[&g.key].points,
                    offset,
                    g.topology.rest.len() as u64 * 16,
                );
            }
            let mesh = cache.get_mut(&g.key).expect("prepared garment");
            let group = mesh.group.get_or_insert_with(output.clone(), || {
                let mut entries: Vec<_> = [&mesh.input, &mesh.adjacency, &mesh.points]
                    .into_iter()
                    .enumerate()
                    .map(|(i, b)| wgpu::BindGroupEntry {
                        binding: i as u32,
                        resource: b.as_entire_binding(),
                    })
                    .collect();
                entries.push(wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(output),
                });
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("garment draw"),
                    layout: &self.layout,
                    entries: &entries,
                })
            });
            let dispatch = |encoder: &mut crate::Encoder, pipeline, count: usize| {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("garment draw"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, group, &[]);
                let groups = (count as u32).div_ceil(64);
                pass.dispatch_workgroups(groups.min(65535), groups.div_ceil(65535), 1);
            };
            if shared.is_none() {
                dispatch(encoder, self.pose.wait(), g.topology.rest.len());
                posed = Some(g.key);
            }
            dispatch(encoder, self.scatter.wait(), g.topology.vertices.len());
            mesh.initialized = true;
        }
    }

    fn mesh(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        g: &GarmentDeformation,
        input: &[u8],
    ) -> Mesh {
        let buffer = |label, data: &[u8]| {
            crate::buffer_init(
                device,
                queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: data,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                },
            )
        };
        Mesh {
            topology: g.topology.clone(),
            input: buffer("garment inputs", input),
            adjacency: buffer(
                "garment adjacency",
                bytemuck::cast_slice(&adjacency(&g.topology)),
            ),
            points: crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("garment points and history"),
                    size: (g.points.len() + g.topology.rest.len() + g.topology.vertices.len())
                        as u64
                        * 16,
                    usage: wgpu::BufferUsages::STORAGE
                        | wgpu::BufferUsages::COPY_SRC
                        | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            ),
            group: Default::default(),
            initialized: false,
            visual: None,
        }
    }
}

/// Prepares a visual garment's solve this frame into `mesh.points`; None
/// for a garment the tick simulates, or one without its collider list or
/// shapes this frame (it then draws its points as given).
fn simulate(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pipelines: &VisualPipelines,
    mesh: &mut Mesh,
    g: &GarmentDeformation,
    scene: &crate::RenderScene,
) -> Option<()> {
    let Some(body) = g.visual.as_deref() else {
        mesh.visual = None;
        return None;
    };
    let shapes = body.garment.as_ref()?;
    let n = g.points.len();
    let list = *pipelines.garment_lists.get(&g.key.0)?;
    if shapes.rest.len() != n || shapes.normals.len() != n || g.targets.len() != n {
        return None;
    }
    let triangles = g
        .topology
        .proxy
        .as_ref()
        .map_or(&g.topology.triangles, |p| &p.triangles);
    if mesh
        .visual
        .as_ref()
        .is_none_or(|v| !v.topology.matches(None, body, &shapes.rest, triangles))
    {
        let topology = Topology::build(None, body, &shapes.rest, triangles);
        mesh.visual = Some(pipelines.mesh(device, topology));
    }
    let dt = if scene.frame.tick_rate > 0.0 {
        1.0 / scene.frame.tick_rate
    } else {
        1.0 / 60.0
    };
    let Mesh { visual, points, .. } = mesh;
    let sim = visual.as_mut().expect("made above");
    sim.owner = g.key.0 as u32;
    if body.thickness > 0. {
        let margin = body.reach.iter().copied().fold(0f32, f32::max) + body.thickness;
        sim.bounds = crate::visual_sim::grown_bounds(&g.targets, margin);
    }
    pipelines.prepare(
        device,
        queue,
        sim,
        body,
        &g.targets,
        &g.points,
        g.blend,
        &shapes.normals,
        scene.frame.tick,
        dt,
        list,
        g.world,
        scene.frame.origin,
        &scene.world.force_fields,
        &scene.world.water,
        points,
    );
    Some(())
}

/// The input row where the rest pose starts (after the header and the
/// world transform and its inverse), and its rows per vertex.
const REST_FROM: usize = 11;
const REST_ROWS: usize = 4;

fn input_head(
    g: &GarmentDeformation,
    first: u32,
    previous: Option<u32>,
    reset: bool,
) -> [[f32; 4]; REST_FROM] {
    let t = &g.topology;
    let w = g.world.to_cols_array_2d();
    let wi = g.world.inverse().to_cols_array_2d();
    [
        [
            t.rest.len() as f32,
            t.vertices.len() as f32,
            g.palette.len() as f32,
            f32::from(t.proxy.as_ref().is_some_and(|p| p.outward.is_some())),
        ],
        [
            (first * 4) as f32,
            ((previous.unwrap_or(0) + first) * 4) as f32,
            f32::from(previous.is_some()),
            f32::from(reset),
        ],
        w[0],
        w[1],
        w[2],
        w[3],
        wi[0],
        wi[1],
        wi[2],
        wi[3],
        [
            g.points.len() as f32,
            0.,
            f32::from(t.proxy.is_some()),
            g.blend,
        ],
    ]
}

/// Whether its points are elsewhere than its targets before any solve.
fn placed(g: &GarmentDeformation) -> bool {
    !Arc::ptr_eq(&g.points, &g.targets)
}

fn tail_rows(g: &GarmentDeformation) -> usize {
    g.palette.len() * 4
        + if placed(g) {
            g.points.len() + g.targets.len()
        } else {
            0
        }
}

fn input_tail(g: &GarmentDeformation) -> Vec<[f32; 4]> {
    let mut rows = Vec::with_capacity(tail_rows(g));
    for m in g.palette.iter() {
        rows.extend(m.to_cols_array_2d());
    }
    if placed(g) {
        rows.extend(g.points.iter().map(|p| p.extend(0.).to_array()));
        rows.extend(g.targets.iter().map(|p| p.extend(0.).to_array()));
    }
    rows
}

fn inputs(g: &GarmentDeformation, first: u32, previous: Option<u32>, reset: bool) -> Vec<[f32; 4]> {
    let t = &g.topology;
    let mut rows = Vec::with_capacity(REST_FROM + REST_ROWS * t.rest.len() + tail_rows(g));
    rows.extend_from_slice(&input_head(g, first, previous, reset));
    debug_assert_eq!(rows.len(), REST_FROM);
    for ((p, n), (j, w)) in t.rest.iter().zip(&t.normals).zip(&t.skin) {
        rows.extend([
            p.extend(1.).to_array(),
            n.extend(0.).to_array(),
            j.map(f32::from),
            *w,
        ]);
    }
    rows.extend(input_tail(g));
    rows
}
