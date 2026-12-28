//! Trails, ribbons and beams on the GPU (`shaders/trails.wgsl`,
//! `ribbon.wgsl` `vs_strip`): every strip is a run of [`StripPoint`]s in
//! one buffer, which the vertex shader turns into segments facing the
//! bound camera (a view's camera draws the same points facing its own eye),
//! so the CPU builds no vertices and nothing per camera.
//!
//! A ribbon's or beam's points are written by the CPU as they are given. A
//! trail's history lives on the GPU: a ring of the positions its head
//! passed, one per elapsed tick for its style's lifetime, which a compute
//! pass steps once a frame from the head and the tick and turns into the
//! trail's points. The CPU keeps only where each ring is and when it must
//! start again (a new or restyled trail, a tick that goes back, another
//! scene). Picture only: nothing reads it back.
//!
//! Used where the device has compute and storage buffers in the vertex
//! stage; elsewhere [`crate::ribbons::Trails`] builds the strips on the CPU.
//!
//! The approach is the GPU ribbon of Niagara and of Unity's VFX Graph
//! strips (a per-strip point history in a buffer, expanded into camera
//! facing quads in the vertex shader); written here from that design, no
//! code taken.

use crate::deferred::{Deferred, Sampled};
use crate::gpu::data_texture::DataTexture;
use crate::gpu::ranges::Ranges;
use crate::oit::{ARENA_WGSL, OIT_WGSL};
use crate::particles::MAX_CURVE_KEYS;
use crate::ribbons::{
    Beam, MAX_TRAIL_POINTS, Ribbon, RibbonFrame, RibbonRun, StripPoint, Trail, TrailStyle,
    fixed_strips, life_ticks, strip_points, strip_seed, trail_layer,
};
use crate::scene::TextureHandle;
use glam::Vec3;
use std::collections::HashMap;

const POINT_BYTES: u64 = std::mem::size_of::<StripPoint>() as u64;
/// One element of the rings (`vec4<u32>`).
const RING_BYTES: u64 = 16;

/// `struct Job` in trails.wgsl: one trail this frame.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct JobGpu {
    head: [f32; 4],
    shift: [f32; 4],
    /// xyz: [`Trail::drawn`]; w: 1 when it is not zero.
    drawn: [f32; 4],
    base: u32,
    cap: u32,
    tick: u32,
    flags: u32,
    style: u32,
    out_first: u32,
    out_count: u32,
    /// The trail's random bits (an effect material's random values).
    seed: u32,
}

/// `struct Style` in trails.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct StyleGpu {
    life_ticks: u32,
    min_distance: f32,
    width_keys: u32,
    color_keys: u32,
    tile: f32,
    /// Every point's [`StripPoint::flags`].
    flags: u32,
    pad: [u32; 2],
    width: [[f32; 4]; MAX_CURVE_KEYS],
    color_t: [[f32; 4]; MAX_CURVE_KEYS / 4],
    color: [[f32; 4]; MAX_CURVE_KEYS],
}

impl StyleGpu {
    fn of(style: &TrailStyle, materials: &[crate::EffectMaterial], tick_rate: f32) -> StyleGpu {
        let mut s = StyleGpu {
            life_ticks: life_ticks(style, tick_rate).min(u64::from(u32::MAX)) as u32,
            min_distance: style.min_distance,
            width_keys: style.width.keys.len().min(MAX_CURVE_KEYS) as u32,
            color_keys: style.color.keys.len().min(MAX_CURVE_KEYS) as u32,
            tile: match style.uv {
                crate::ribbons::RibbonUv::Stretch => 0.0,
                crate::ribbons::RibbonUv::Tile { length } => length.max(1e-6),
            },
            flags: crate::ribbons::point_flags(
                style.texture,
                crate::ribbons::StripLook::weight(style.look, style.effect, materials),
            ),
            pad: [0; 2],
            width: [[0.0; 4]; MAX_CURVE_KEYS],
            color_t: [[0.0; 4]; MAX_CURVE_KEYS / 4],
            color: [[0.0; 4]; MAX_CURVE_KEYS],
        };
        for (i, &(t, w)) in style.width.keys.iter().take(MAX_CURVE_KEYS).enumerate() {
            s.width[i] = [t, w, 0.0, 0.0];
        }
        for (i, &(t, c)) in style.color.keys.iter().take(MAX_CURVE_KEYS).enumerate() {
            s.color_t[i / 4][i % 4] = t;
            s.color[i] = crate::ribbons::StripLook::color(style.look, style.effect, materials, c);
        }
        s
    }
}

/// A trail's ring: `cap` points after a header at `base`.
struct Slot {
    base: u32,
    cap: u32,
    last_tick: u64,
    seen: u64,
}

pub(crate) struct GpuTrails {
    slots: HashMap<u64, Slot>,
    ranges: Ranges,
    ring: wgpu::Buffer,
    ring_gen: u64,
    jobs: wgpu::Buffer,
    jobs_gen: u64,
    styles: wgpu::Buffer,
    styles_gen: u64,
    style_cache: Vec<u8>,
    count: wgpu::Buffer,
    /// The strip points (data_texture.rs), three texels each.
    points: DataTexture,
    points_gen: u64,
    layout: wgpu::BindGroupLayout,
    /// Cached compute bind group keyed by `[jobs_gen, styles_gen, ring_gen, points_gen]`.
    compute_group: Option<([u64; 4], wgpu::BindGroup)>,
    /// Made on first use (deferred.rs).
    pub(crate) pipeline: Deferred<wgpu::ComputePipeline>,
    pub(crate) draw_layout: wgpu::BindGroupLayout,
    /// The strip points for `vs_strip` (group 2), without a scene.
    pub(crate) draw_group: wgpu::BindGroup,
    white: wgpu::TextureView,
    /// The strip pipelines, one a look (`StripLook::ALL`'s order).
    pub(crate) pipelines: [Sampled<wgpu::RenderPipeline>; 6],
    scene_id: u64,
    frame: u64,
    /// Origin moves since the last frame, added to every remembered point.
    shift: Vec3,
    /// The frame's step, planned ([`GpuTrails::build`]) and not yet
    /// recorded ([`GpuTrails::encode`]).
    pending: Option<Pending>,
}

/// What [`GpuTrails::encode`] records of a frame [`GpuTrails::build`]
/// planned.
struct Pending {
    /// The rings before they grew, copied into the grown buffer first.
    grown_from: Option<wgpu::Buffer>,
    group: wgpu::BindGroup,
    jobs: u32,
}

fn storage_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    read_only: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: false,
        },
    )
}

const STORAGE: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE.union(wgpu::BufferUsages::COPY_DST);

/// What a distortion strip reads, in its group 2: the image copied behind it
/// (1) and that image's depth (2).
pub(crate) fn scene_entries() -> [wgpu::BindGroupLayoutEntry; 2] {
    [(1, true), (2, false)].map(|(binding, filterable)| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    })
}

/// A strip draw's group 2: the strip points (none for the strips drawn from
/// vertices), then the image and its depth.
pub(crate) fn strip_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    points: Option<&wgpu::TextureView>,
    [scene, depth]: [&wgpu::TextureView; 2],
) -> wgpu::BindGroup {
    let views = [(0, points), (1, Some(scene)), (2, Some(depth))];
    let entries: Vec<_> = views
        .into_iter()
        .filter_map(|(binding, view)| {
            Some(wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view?),
            })
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("strip"),
        layout,
        entries: &entries,
    })
}

impl GpuTrails {
    /// Whether the device runs this path: compute (the strips' vertex
    /// stage reads the points from a data texture).
    pub(crate) fn supported(flags: wgpu::DownlevelFlags) -> bool {
        flags.contains(wgpu::DownlevelFlags::COMPUTE_SHADERS)
    }

    /// The layout of `vs_strip`'s group 2 (the strip points, then what a
    /// distortion reads: [`scene_entries`]), for the strip pipelines' layout.
    pub(crate) fn draw_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
        let points = crate::gpu::data_texture::data_entry(0, wgpu::ShaderStages::VERTEX, true);
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("strip points"),
            entries: &[&[points], &scene_entries()[..]].concat(),
        })
    }

    /// `vs_strip`'s group 2 over the image `scene` and its depth.
    pub(crate) fn scene_group(
        &self,
        device: &wgpu::Device,
        scene: [&wgpu::TextureView; 2],
    ) -> wgpu::BindGroup {
        strip_group(device, &self.draw_layout, Some(&self.points.view), scene)
    }

    pub(crate) fn new(
        device: &wgpu::Device,
        draw_layout: wgpu::BindGroupLayout,
        white: wgpu::TextureView,
        pipelines: [Sampled<wgpu::RenderPipeline>; 6],
    ) -> GpuTrails {
        let compute = wgpu::ShaderStages::COMPUTE;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("trails"),
            entries: &[
                storage_entry(0, compute, true),
                storage_entry(1, compute, true),
                storage_entry(2, compute, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: compute,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba32Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: compute,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline = {
            let (device, layout) = (device.clone(), layout.clone());
            Deferred::from_compute_desc_lazy(&device.clone(), move || {
                crate::deferred::OwnedComputePipelineDesc {
                    label: "trails".into(),
                    layout: Some(
                        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                            label: Some("trails"),
                            bind_group_layouts: &[Some(&layout)],
                            immediate_size: 0,
                        }),
                    ),
                    module: crate::gpu::shader_module(
                        &device,
                        wgpu::ShaderModuleDescriptor {
                            label: Some("trails"),
                            source: wgpu::ShaderSource::Wgsl(WGSL.into()),
                        },
                    ),
                    entry_point: "advance".into(),
                    overrides: Vec::new(),
                }
            })
        };
        let points = points_texture(device, 256);
        let draw_group = strip_group(device, &draw_layout, Some(&points.view), [&white, &white]);
        GpuTrails {
            slots: HashMap::new(),
            ranges: Ranges::default(),
            ring: buffer(
                device,
                "trail rings",
                RING_BYTES * 4096,
                STORAGE.union(wgpu::BufferUsages::COPY_SRC),
            ),
            ring_gen: 1,
            jobs: buffer(device, "trail jobs", 64 * 64, STORAGE),
            jobs_gen: 1,
            styles: buffer(device, "trail styles", 320 * 16, STORAGE),
            styles_gen: 1,
            style_cache: Vec::new(),
            count: buffer(
                device,
                "trail count",
                16,
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            ),
            points,
            points_gen: 1,
            layout,
            compute_group: None,
            pipeline,
            draw_layout,
            draw_group,
            white,
            pipelines,
            scene_id: 0,
            frame: 0,
            shift: Vec3::ZERO,
            pending: None,
        }
    }

    /// Carries the histories across a move of the render origin
    /// (`origin.rs`): `d`, the old origin minus the new, is added to every
    /// point at the next step.
    pub(crate) fn shift(&mut self, d: Vec3) {
        self.shift += d;
    }

    /// Plans the step of the trails' histories to `tick`, for
    /// [`GpuTrails::encode`] to record in the frame's encoder, and lays out
    /// every strip of the frame as runs of the strip point buffer
    /// (`vs_strip`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene_id: u64,
        styles: &[TrailStyle],
        effect_materials: &[crate::EffectMaterial],
        trails: &[Trail],
        trail_layers: &[(u64, i32)],
        ribbons: &[Ribbon],
        beams: &[Beam],
        tick: u64,
        tick_rate: f32,
        eye: Vec3,
        forward: Vec3,
        oit_order_free: bool,
    ) -> Result<RibbonFrame, String> {
        // A frame planned and never recorded (it failed after this) steps
        // on its own now: the histories and the buffers this plan reuses
        // are as it left them.
        if self.pending.is_some() {
            let mut encoder = crate::Encoder::untimed(device.create_command_encoder(
                &wgpu::CommandEncoderDescriptor {
                    label: Some("trails"),
                },
            ));
            self.encode(&mut encoder);
            queue.submit(Some(encoder.finish()));
        }
        self.frame += 1;
        if self.scene_id != scene_id {
            self.scene_id = scene_id;
            self.slots.clear();
            self.ranges = Ranges::default();
            self.style_cache.clear();
        }
        // Validate every trail style up front so an Err never drops `self.shift`
        // or leaves `self.slots` half-mutated.
        for t in trails {
            let _ = crate::ribbons::trail_style(styles, t)?;
        }
        let tick_rate = tick_rate.max(1e-3);
        let shift = std::mem::take(&mut self.shift);
        // What each strip draws: a trail's job, or the points of a ribbon
        // or beam.
        enum Body {
            Trail(usize),
            Points(crate::ribbons::Strip),
        }
        struct Entry {
            layer: Option<i32>,
            texture: Option<TextureHandle>,
            look: crate::ribbons::StripLook,
            effect: Option<crate::EffectMaterialHandle>,
            hook: Option<usize>,
            depth: f32,
            body: Body,
        }
        let mut entries: Vec<Entry> = Vec::new();
        let mut jobs: Vec<JobGpu> = Vec::new();
        for t in trails {
            let style = crate::ribbons::trail_style(styles, t)?;
            // An id twice in a frame draws its first: one step a ring a frame.
            if self.slots.get(&t.id).is_some_and(|s| s.seen == self.frame) {
                continue;
            }
            let need_cap =
                (life_ticks(style, tick_rate) + 2).min(u64::from(MAX_TRAIL_POINTS)) as u32;
            // Allocate power-of-two ring slabs and only grow/reset when the
            // trail is new or needs more capacity than its current slab holds.
            // Style edits (colour, width, shorter lifetime) never wipe history.
            let mut reset = false;
            if self.slots.get(&t.id).is_none_or(|s| need_cap > s.cap) {
                if let Some(old) = self.slots.remove(&t.id) {
                    self.ranges
                        .release(u64::from(old.base), u64::from(old.cap + 1));
                }
                reset = true;
                let cap = need_cap.max(32).next_power_of_two().min(MAX_TRAIL_POINTS);
                let base = self.ranges.alloc(u64::from(cap + 1)) as u32;
                self.slots.insert(
                    t.id,
                    Slot {
                        base,
                        cap,
                        last_tick: t.tick,
                        seen: 0,
                    },
                );
            }
            let slot = self.slots.get_mut(&t.id).expect("made above");
            reset |= t.tick < slot.last_tick;
            slot.last_tick = t.tick;
            slot.seen = self.frame;
            entries.push(Entry {
                layer: trail_layer(trail_layers, t.id),
                texture: style.texture,
                look: crate::ribbons::StripLook::of_strip(
                    style.look,
                    style.effect,
                    effect_materials,
                ),
                effect: style.effect,
                hook: crate::ribbons::effect_hook(style.effect, effect_materials),
                depth: (t.position - eye).dot(forward),
                body: Body::Trail(jobs.len()),
            });
            jobs.push(JobGpu {
                head: t.position.extend(0.0).to_array(),
                shift: shift.extend(0.0).to_array(),
                drawn: t.drawn.extend(f32::from(t.drawn != Vec3::ZERO)).to_array(),
                base: slot.base,
                cap: slot.cap,
                tick: t.tick as u32,
                flags: u32::from(reset) | (u32::from(!t.sampling) << 1),
                style: t.style.index() as u32,
                out_first: 0,
                out_count: (need_cap + 1).min(slot.cap + 1),
                seed: strip_seed(t.id),
            });
        }
        let frame = self.frame;
        let ranges = &mut self.ranges;
        self.slots.retain(|_, s| {
            let keep = s.seen == frame;
            if !keep {
                ranges.release(u64::from(s.base), u64::from(s.cap + 1));
            }
            keep
        });
        for s in fixed_strips(ribbons, beams, effect_materials, tick, tick_rate) {
            let depth = crate::ribbons::strip_depth(&s.points, eye, forward);
            entries.push(Entry {
                layer: s.layer,
                texture: s.texture,
                look: s.look,
                effect: s.effect,
                hook: s.hook,
                depth,
                body: Body::Points(s),
            });
        }
        og_core::sort::sort_by(&mut entries, |a, b| {
            crate::ribbons::cmp_strip_order(
                a.layer,
                a.look,
                a.texture,
                a.effect,
                a.hook,
                a.depth,
                b.layer,
                b.look,
                b.texture,
                b.effect,
                b.hook,
                b.depth,
                oit_order_free,
            )
        });
        let mut out = RibbonFrame::default();
        let mut points: Vec<StripPoint> = Vec::new();
        for e in &entries {
            let first = points.len() as u32;
            match &e.body {
                Body::Trail(j) => {
                    jobs[*j].out_first = first;
                    let n = jobs[*j].out_count as usize;
                    points.resize(points.len() + n, StripPoint::default());
                }
                Body::Points(s) => strip_points(s, &mut points),
            }
            let count = points.len() as u32 - first;
            out.strips += 1;
            out.segments += count.saturating_sub(1);
            match out.runs.last_mut() {
                Some(r)
                    if r.texture == e.texture
                        && r.look == e.look
                        && r.layer == e.layer
                        && r.effect == e.effect
                        && r.hook == e.hook =>
                {
                    r.count += count
                }
                _ => out.runs.push(RibbonRun {
                    texture: e.texture,
                    look: e.look,
                    layer: e.layer,
                    points: true,
                    first,
                    count,
                    effect: e.effect,
                    hook: e.hook,
                }),
            }
        }
        if points.is_empty() {
            return Ok(out);
        }
        if points.len() as u32 * TEXELS > self.points.texels {
            self.points = points_texture(device, (points.len() as u32).next_power_of_two());
            self.points_gen += 1;
            self.draw_group = self.scene_group(device, [&self.white, &self.white]);
        }
        self.points.write(queue, 0, bytemuck::cast_slice(&points));
        if jobs.is_empty() {
            return Ok(out);
        }
        let ring_bytes = self.ranges.end * RING_BYTES;
        let grown_from = (ring_bytes > self.ring.size()).then(|| {
            let grown = buffer(
                device,
                "trail rings",
                ring_bytes.next_power_of_two(),
                STORAGE.union(wgpu::BufferUsages::COPY_SRC),
            );
            self.ring_gen += 1;
            std::mem::replace(&mut self.ring, grown)
        });
        let style_data: Vec<StyleGpu> = styles
            .iter()
            .map(|s| StyleGpu::of(s, effect_materials, tick_rate))
            .collect();
        let style_bytes: &[u8] = bytemuck::cast_slice(&style_data);
        if style_bytes != self.style_cache.as_slice() {
            if style_bytes.len() as u64 > self.styles.size() {
                self.styles = buffer(
                    device,
                    "trail styles",
                    (style_bytes.len() as u64).next_power_of_two(),
                    STORAGE,
                );
                self.styles_gen += 1;
            }
            crate::traffic::write_buffer(queue, &self.styles, 0, style_bytes);
            self.style_cache.clear();
            self.style_cache.extend_from_slice(style_bytes);
        }
        let job_bytes: &[u8] = bytemuck::cast_slice(&jobs);
        if job_bytes.len() as u64 > self.jobs.size() {
            self.jobs = buffer(
                device,
                "trail jobs",
                (job_bytes.len() as u64).next_power_of_two(),
                STORAGE,
            );
            self.jobs_gen += 1;
        }
        crate::traffic::write_buffer(queue, &self.jobs, 0, job_bytes);
        crate::traffic::write_buffer(
            queue,
            &self.count,
            0,
            bytemuck::cast_slice(&[jobs.len() as u32, 0, 0, 0]),
        );
        let gen_key = [
            self.jobs_gen,
            self.styles_gen,
            self.ring_gen,
            self.points_gen,
        ];
        let group = match &self.compute_group {
            Some((k, g)) if *k == gen_key => g.clone(),
            _ => {
                let g = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("trails"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.jobs.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: self.styles.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: self.ring.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::TextureView(&self.points.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: self.count.as_entire_binding(),
                        },
                    ],
                });
                self.compute_group = Some((gen_key, g.clone()));
                g
            }
        };
        self.pending = Some(Pending {
            grown_from,
            group,
            jobs: jobs.len() as u32,
        });
        Ok(out)
    }

    pub(crate) fn ahead(&self) -> bool {
        self.pipeline.ahead()
    }

    /// Records the step [`GpuTrails::build`] planned, before any pass
    /// that draws the strips: nothing without one.
    pub(crate) fn encode(&mut self, encoder: &mut crate::Encoder) {
        let Some(planned) = self.pending.take() else {
            return;
        };
        if let Some(old) = &planned.grown_from {
            encoder.copy_buffer_to_buffer(old, 0, &self.ring, 0, old.size());
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("trails"),
            timestamp_writes: None,
        });
        pass.set_pipeline(self.pipeline.wait());
        pass.set_bind_group(0, &planned.group, &[]);
        pass.dispatch_workgroups(planned.jobs.div_ceil(64), 1, 1);
    }
}

/// A strip point's texels in the points' data texture.
const TEXELS: u32 = (POINT_BYTES / 16) as u32;

/// The strip points' data texture, room for `points`: written by the CPU
/// (ribbons and beams) and by the trails' step.
fn points_texture(device: &wgpu::Device, points: u32) -> DataTexture {
    DataTexture::new(
        device,
        "strip points",
        wgpu::TextureFormat::Rgba32Uint,
        points * TEXELS,
        wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::STORAGE_BINDING,
    )
}

/// The trail step's module (compute).
pub(crate) const WGSL: &str = wgsl!("trails.wgsl");

pub(crate) const RIBBON_WGSL: &str = wgsl!("ribbon.wgsl");

/// The strips' module with an optional effect shader hook (alpha strips join
/// the order-independent passes).
pub(crate) fn ribbon_source_with(hook: Option<&crate::MaterialShader>) -> String {
    crate::assemble(
        &[
            &crate::fluid_shared_source(),
            OIT_WGSL,
            ARENA_WGSL,
            crate::effect::EFFECT_WGSL,
            &crate::effect::hooks_source(hook),
            crate::particles::blend::FX_LOOK_WGSL,
            crate::particles::blend::FX_LIGHT_WGSL,
            RIBBON_WGSL,
        ],
        &[crate::Capability::ScreenAo],
    )
}

/// The default strips' module without custom shader hooks.
pub(crate) fn ribbon_source() -> String {
    ribbon_source_with(None)
}
