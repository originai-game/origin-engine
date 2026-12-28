//! A ground with every rule the kernel has, and the GPU's run of a job.

use og_cover::fixed::ONE;
use og_cover::gpu::{Job, PASS_DARTS, PASS_EMIT, PASS_RESOLVE, WORKGROUP, wgsl};
use og_cover::raster::{
    FORMAT_BYTE, FORMAT_HEIGHT, FORMAT_SHARE, Raster, Rasters, Texels, height_of,
    steepness_of_degrees,
};
use og_cover::rules::{
    BESIDE, Box, Cluster, DRY, Ground, Laid, Layer, Mask, Presence, Rule, Shape, Water,
};

pub struct Scene {
    pub table: Vec<Raster>,
    pub data: Vec<Vec<u32>>,
    pub ground: Ground,
    pub rules: Vec<Rule>,
}

impl Texels for Scene {
    fn texel(&self, raster: u32, c: u32, r: u32) -> u32 {
        let t = &self.table[raster as usize];
        self.data[raster as usize][(r * t.size[0] + c) as usize]
    }
}

const M: i32 = 256;

fn deg(lo: f64, hi: f64, fade: f64) -> [i32; 4] {
    [
        steepness_of_degrees(lo - fade).min(steepness_of_degrees(lo)),
        steepness_of_degrees(lo),
        steepness_of_degrees(hi),
        steepness_of_degrees(hi + fade),
    ]
}

impl Scene {
    pub fn new() -> Scene {
        let mut table = Vec::new();
        let mut data = Vec::new();
        let mut raster =
            |step: f64, offset: f64, n: u32, format: u32, f: &dyn Fn(f64, f64) -> u32| {
                let first = (-80.0 / step).floor() as i32;
                let r = Raster::new(
                    [first, first],
                    [n, n],
                    [step, step],
                    [offset, offset],
                    format,
                );
                data.push(
                    (0..n * n)
                        .map(|i| {
                            let x = (f64::from(first) + f64::from(i % n) + offset) * step;
                            let z = (f64::from(first) + f64::from(i / n) + offset) * step;
                            f(x, z)
                        })
                        .collect(),
                );
                table.push(r);
                table.len() as u32 - 1
            };
        #[allow(clippy::disallowed_methods)] // synthetic test fixture terrain height/mask curves
        let height = raster(1.0, 0.0, 161, FORMAT_HEIGHT, &|x, z| {
            height_of((9.0 * (x / 13.0).sin() + 6.0 * (z / 9.0).cos() + 0.02 * x * z / 10.0) as f32)
                as u32
        });
        #[allow(clippy::disallowed_methods)]
        let controls: Vec<u32> = (0..3)
            .map(|k| {
                raster(2.0, 0.5, 81, FORMAT_BYTE, &move |x, z| {
                    let v = match k {
                        0 => 0.5 + 0.5 * (x / 23.0).cos(),
                        1 => 0.5 + 0.5 * (z / 17.0 + x / 41.0).sin(),
                        _ => 0.3,
                    };
                    (v * 255.0).round() as u32
                })
            })
            .collect();
        #[allow(clippy::disallowed_methods)]
        let density = raster(4.0, 0.0, 41, FORMAT_SHARE, &|x, _| {
            ((0.6 + 0.4 * (x / 31.0).sin()) * 65536.0) as u32
        });
        #[allow(clippy::disallowed_methods)]
        let radius = raster(4.0, 0.0, 41, FORMAT_SHARE, &|_, z| {
            ((0.5 + 0.5 * (z / 27.0).sin()) * 65536.0) as u32
        });
        let mask = raster(4.0, 0.0, 41, FORMAT_BYTE, &|x, z| {
            u32::from(x > 20.0 && z < -20.0) * 255
        });
        let hole = raster(1.0, 0.0, 161, FORMAT_BYTE, &|x, z| {
            u32::from((-12.0..-4.0).contains(&x) && (30.0..38.0).contains(&z))
        });
        let ground = Ground {
            moisture: og_cover::rules::Moisture::of(0.5, 0.8, 0.45, 0.3, 37.0, 2.5),
            height: Some(height),
            hole: Some(hole),
            layers: vec![
                Layer {
                    control: controls[0],
                    slope: deg(0.0, 30.0, 8.0),
                    altitude: [i32::MIN, i32::MIN, i32::MAX, i32::MAX],
                },
                Layer {
                    control: controls[1],
                    slope: deg(0.0, 40.0, 10.0),
                    altitude: [-20 * 1024, -12 * 1024, 30 * 1024, 40 * 1024],
                },
                Layer {
                    control: controls[2],
                    slope: deg(30.0, 90.0, 10.0),
                    altitude: [i32::MIN, i32::MIN, i32::MAX, i32::MAX],
                },
            ],
            // Two long boxes, then rows of small turned ones: more than a
            // bin holds, binned over a grid.
            clearings: [
                Box {
                    centre: [10 * M, 0, -10 * M],
                    turn: [32767, 0],
                    half: [6 * M, 100 * 1024, 4 * M],
                },
                Box {
                    centre: [-30 * M, 0, 10 * M],
                    turn: [28377, 16384],
                    half: [10 * M, 100 * 1024, 3 * M],
                },
            ]
            .into_iter()
            .chain((0..40).map(|i| Box {
                centre: [(-50 + 7 * (i % 8)) * M, 0, (-45 + 9 * (i / 8)) * M],
                turn: [23170, 23170 - 600 * (i % 5)],
                half: [M, 100 * 1024, M / 2],
            }))
            .collect(),
            // Trees that stand already, in rows over the middle.
            standing: Laid {
                raster: Raster::new([-20, -18], [37, 33], [2.0, 2.0], [0.5, 0.5], FORMAT_BYTE),
                shares: (0..37 * 33)
                    .map(|i| {
                        let (c, r) = (i % 37, i / 37);
                        let rim = c == 0 || r == 0 || c == 36 || r == 32;
                        if rim {
                            0
                        } else {
                            ((c * 53 + r * 29) % 11 * 25) as u8
                        }
                    })
                    .collect(),
            },
            // What two species of them shed lies past their crowns.
            fallen: [31, 47]
                .map(|k| Laid {
                    raster: Raster::new([-20, -18], [37, 33], [2.0, 2.0], [0.5, 0.5], FORMAT_BYTE),
                    shares: (0..37 * 33)
                        .map(|i| {
                            let (c, r) = (i % 37, i / 37);
                            let rim = c == 0 || r == 0 || c == 36 || r == 32;
                            let deep = (c * k + r * 13) % 9 * 31;
                            if rim { 0 } else { deep as u8 }
                        })
                        .collect(),
                })
                .into(),
            // A road along x.
            road: Laid {
                raster: Raster::new([-30, 8], [60, 15], [2.0, 2.0], [0.5, 0.5], FORMAT_BYTE),
                shares: (0..60 * 15)
                    .map(|i| {
                        let (c, r) = (i % 60, i / 60);
                        let rim = c == 0 || r == 0 || c == 59 || r == 14;
                        let past = f32::abs(r as f32 - 7.0) * 2.0 - 2.5;
                        match rim {
                            true => 0,
                            false => (og_cover::rules::nearness(past) * 255.0) as u8,
                        }
                    })
                    .collect(),
            },
            // A pond 3 m down over a 40 m square, on a 2 m raster, and the
            // ground beside it.
            water: {
                let raster = Raster::new([-5, -5], [40, 40], [2.0, 2.0], [0.0, 0.0], FORMAT_HEIGHT);
                let levels: Vec<i32> = (0..40 * 40)
                    .map(|i| {
                        let (c, r) = (i % 40 - 5, i / 40 - 5);
                        let inside = (3..23).contains(&c) && (3..23).contains(&r);
                        let beside = (0..28).contains(&c) && (0..28).contains(&r);
                        match (inside, beside) {
                            (true, _) => -3 * 1024,
                            (_, true) => (-3 * 1024 - 300) | BESIDE,
                            _ => DRY,
                        }
                    })
                    .collect();
                Water {
                    sea: -40 * 1024,
                    raster,
                    levels: levels.into(),
                }
            },
        };
        let rules = vec![
            Rule {
                kind: 1,
                tags: 0xa,
                seed: 7,
                radius: [4 * M as u32, 7 * M as u32],
                radius_raster: radius,
                rounds: 3,
                priority: 2,
                footprint: 2 * M as u32,
                presence: Some(Presence {
                    layers: 2,
                    edge: 3 * 256,
                }),
                cluster: Some(Cluster {
                    scale: 30 * M as u32,
                    threshold: 29_491,
                    band: 6_554,
                }),
                depth: [DRY, DRY, -512, -512],
                // A wood: it shuts two thirds of the sky where it is whole.
                canopy: 43_690,
                shape: Shape {
                    scale: [0.8, 1.3],
                    skew: 256,
                    jitter: 13_107,
                    align: 0.3,
                    tilt: 0.2,
                    sink: 0.1,
                    girth: 0.6,
                    edge_scale: 0.4,
                    ..Shape::default()
                },
                ..Rule::default()
            },
            Rule {
                kind: 2,
                seed: 7,
                radius: [384, 384],
                rounds: 2,
                priority: 1,
                footprint: M as u32,
                density,
                presence: Some(Presence {
                    layers: 1,
                    edge: 2 * 256,
                }),
                masks: vec![Mask {
                    raster: mask,
                    threshold: 45_875,
                }],
                depth: [DRY, DRY, 0, 0],
                // An understorey: out from under the wood's closed canopy,
                // on ground damp enough, with a little canopy of its own.
                shade: Some([i32::MIN, i32::MIN, 13_107, 39_322]),
                moisture: Some([29_491, 36_045, i32::MAX, i32::MAX]),
                canopy: 9_830,
                shape: Shape {
                    scale: [0.5, 0.9],
                    skew: -128,
                    grade: density,
                    align: 1.0,
                    ..Shape::default()
                },
                ..Rule::default()
            },
            Rule {
                kind: 3,
                seed: 9,
                radius: [M as u32, M as u32],
                rounds: 1,
                footprint: 128,
                cluster: Some(Cluster {
                    scale: 12 * M as u32,
                    threshold: ONE / 2,
                    band: 3_277,
                }),
                // Herbs of the wood's floor: under some canopy only.
                shade: Some([3_277, 16_384, i32::MAX, i32::MAX]),
                ..Rule::default()
            },
            // Reeds: from half a metre up the pond's bank to 2 m deep, thinning past both.
            Rule {
                kind: 4,
                seed: 11,
                radius: [200, 200],
                rounds: 2,
                depth: [-1024, -512, 2048, 2560],
                ..Rule::default()
            },
            // A verge: within 3 m of the road, on gentle ground.
            Rule {
                kind: 5,
                seed: 13,
                radius: [150, 150],
                rounds: 2,
                road: og_cover::rules::beside_road([0.2, 3.0], 2.0),
                slope: og_cover::rules::slopes([0.0, 12.0], 10.0),
                ..Rule::default()
            },
            // The litter of each species, off the pond.
            Rule {
                kind: 6,
                seed: 17,
                radius: [180, 180],
                fallen: Some(1),
                depth: [DRY, DRY, 0, 0],
                ..Rule::default()
            },
            Rule {
                kind: 7,
                seed: 19,
                radius: [180, 180],
                fallen: Some(0),
                ..Rule::default()
            },
        ];
        Scene {
            table,
            data,
            ground,
            rules,
        }
    }

    pub fn rasters(&self) -> Rasters<'_> {
        Rasters {
            table: &self.table,
            texels: self,
        }
    }
}

const HOST: &str = "
@group(1) @binding(0) var<storage, read> host_texels: array<u32>;
@group(1) @binding(1) var<storage, read> host_offsets: array<u32>;
@group(1) @binding(2) var<storage, read_write> host_shapes: array<vec4<f32>>;

fn cover_texel(raster: u32, c: u32, r: u32) -> u32 {
  return host_texels[host_offsets[raster] + r * cover_job.rasters[raster].size.x + c];
}

@compute @workgroup_size(64)
fn host_shape(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) n: vec3<u32>) {
  let slot = cover_slot(id, n);
  if (slot >= cover_step.w) { return; }
  let i = cover_job.rules[cover_step.x].place.x + slot;
  let rec = cover_copies[i];
  if (rec.z == 0u) { return; }
  let s = cover_shape(cover_step.x, rec);
  host_shapes[i * 3u] = vec4<f32>(s.at, 0.0);
  host_shapes[i * 3u + 1u] = s.rotation;
  host_shapes[i * 3u + 2u] = vec4<f32>(s.scale, 0.0);
}
";

/// The job run on the GPU: its cells, its copies and each copy's shape
/// (at, rotation, scale; twelve floats).
/// The cells, the copies and the shapes a GPU run leaves.
pub type Run = (Vec<[u32; 4]>, Vec<[u32; 4]>, Vec<[f32; 12]>);

pub fn run_gpu(s: &Scene, job: &Job) -> Run {
    pollster::block_on(async {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .expect("GPU adapter");
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_limits: adapter.limits(),
                ..Default::default()
            })
            .await
            .expect("device");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cover"),
            source: wgpu::ShaderSource::Wgsl(wgsl::placement_source(0, HOST).into()),
        });
        let storage = |data: &[u8], usage: wgpu::BufferUsages| {
            upload(&device, &queue, data, wgpu::BufferUsages::STORAGE | usage)
        };
        let n = job.cells.max(1);
        let job_buf = storage(&job.bytes(), wgpu::BufferUsages::empty());
        let zeros = vec![0u8; n * 16];
        let cells = storage(&zeros, wgpu::BufferUsages::COPY_SRC);
        let darts = storage(&zeros, wgpu::BufferUsages::empty());
        let copies = storage(&zeros, wgpu::BufferUsages::COPY_SRC);
        let shapes = storage(&vec![0u8; n * 48], wgpu::BufferUsages::COPY_SRC);
        let mut offsets = Vec::new();
        let mut texels = Vec::new();
        for d in &s.data {
            offsets.push(texels.len() as u32);
            texels.extend_from_slice(d);
        }
        let texel_buf = storage(bytemuck::cast_slice(&texels), wgpu::BufferUsages::empty());
        let offset_buf = storage(bytemuck::cast_slice(&offsets), wgpu::BufferUsages::empty());
        let pipeline = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let passes = [
            pipeline("cover_darts"),
            pipeline("cover_resolve"),
            pipeline("cover_emit"),
            pipeline("host_shape"),
        ];
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut steps = job.steps();
        let emits: Vec<_> = steps
            .iter()
            .filter(|s| s.pass == PASS_EMIT)
            .copied()
            .collect();
        steps.extend(
            emits
                .into_iter()
                .map(|s| og_cover::gpu::Step { pass: 3, ..s }),
        );
        for step in steps {
            let p = &passes[step.pass as usize];
            let uniform = upload(
                &device,
                &queue,
                bytemuck::bytes_of(&step),
                wgpu::BufferUsages::UNIFORM,
            );
            let entries0: Vec<wgpu::BindGroupEntry> = match step.pass {
                PASS_DARTS => vec![(0, &job_buf), (1, &cells), (2, &darts), (4, &uniform)],
                PASS_RESOLVE => vec![(0, &job_buf), (1, &cells), (2, &darts), (4, &uniform)],
                PASS_EMIT => vec![(0, &job_buf), (1, &cells), (3, &copies), (4, &uniform)],
                _ => vec![(0, &job_buf), (3, &copies), (4, &uniform)],
            }
            .into_iter()
            .map(|(binding, b)| wgpu::BindGroupEntry {
                binding,
                resource: b.as_entire_binding(),
            })
            .collect();
            let g0 = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &p.get_bind_group_layout(0),
                entries: &entries0,
            });
            // Only the darts and the shapes read texels.
            let host: Vec<wgpu::BindGroupEntry> = match step.pass {
                PASS_DARTS => vec![(0, &texel_buf), (1, &offset_buf)],
                3 => vec![(0, &texel_buf), (1, &offset_buf), (2, &shapes)],
                _ => Vec::new(),
            }
            .into_iter()
            .map(|(binding, b)| wgpu::BindGroupEntry {
                binding,
                resource: b.as_entire_binding(),
            })
            .collect();
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(p);
            pass.set_bind_group(0, &g0, &[]);
            if !host.is_empty() {
                let g1 = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &p.get_bind_group_layout(1),
                    entries: &host,
                });
                pass.set_bind_group(1, &g1, &[]);
            }
            let groups = step.cells.div_ceil(WORKGROUP).max(1);
            let x = groups.min(65535);
            pass.dispatch_workgroups(x, groups.div_ceil(x), 1);
        }
        let read = |b: &wgpu::Buffer, size: usize, encoder: &mut wgpu::CommandEncoder| {
            let r = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: size as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_buffer_to_buffer(b, 0, &r, 0, size as u64);
            r
        };
        let rc = read(&cells, n * 16, &mut encoder);
        let rp = read(&copies, n * 16, &mut encoder);
        let rs = read(&shapes, n * 48, &mut encoder);
        queue.submit([encoder.finish()]);
        let fetch = |b: &wgpu::Buffer| {
            b.slice(..)
                .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: None,
                })
                .expect("poll");
            b.slice(..).get_mapped_range().expect("mapped").to_vec()
        };
        let (c, p, sh) = (fetch(&rc), fetch(&rp), fetch(&rs));
        (
            bytemuck::cast_slice::<u8, [u32; 4]>(&c).to_vec(),
            bytemuck::cast_slice::<u8, [u32; 4]>(&p).to_vec(),
            bytemuck::cast_slice::<u8, [f32; 12]>(&sh).to_vec(),
        )
    })
}

/// A buffer holding `data` (at least 16 bytes), uploaded through the queue.
fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    data: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let b = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (data.len() as u64).max(16).next_multiple_of(4),
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&b, 0, data);
    b
}
