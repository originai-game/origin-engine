//! The visible strands: ribbons drawn around the simulated guides, turned
//! towards the eye. The coat (which guides move a strand, its root, its
//! colour) is uploaded once; a frame uploads the guides, the scalp and the
//! contacts, and `strands.wgsl` expands them into the vertices every pass
//! draws. [`ribbons`] is the same expansion for a device without compute.

use super::grow::{Root, perpendicular};
use super::solve::outside_edge;
use crate::mesh::history::History;
use crate::{Deferred, MeshData, Vertex};
use glam::{Mat4, Vec3, Vec4};
use og_core::capsule::Capsule;
use og_core::half::f32_to_f16;
use std::cell::Cell;
use std::sync::Arc;

pub(crate) const WGSL: &str = wgsl!("strands.wgsl");

/// Everything about a coat's strands that no tick changes.
#[derive(Clone, Debug)]
pub struct StrandCoat {
    /// How many guides move it, and the edges along each and each strand.
    pub(crate) guides: u32,
    pub(crate) segments: u32,
    /// How many of those edges a drawn one spans ([`Self::thinned`]).
    pub(crate) spans: u32,
    pub(crate) width: f32,
    pub(crate) clump: f32,
    /// Where along a strand its pigment starts to turn into its tip's; 1 for
    /// a coat of strands of one colour.
    pub(crate) tip_start: f32,
    /// How far a strand may lie from the guides' and the scalp's box.
    pub(crate) margin: f32,
    /// How far of that it strays by itself.
    pub(crate) stray: f32,
    /// The skin each strand stands for (m²).
    pub(crate) skin: f32,
    /// How long its strands are, before what the author's map makes of it (m).
    pub(crate) length: f32,
    pub(crate) hairs: Vec<Hair>,
}

/// One visible strand.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hair {
    pub root: Root,
    /// The guides it follows, the nearest first, and their weights.
    pub guides: [u32; 3],
    pub weights: [f32; 3],
    /// Its length as a share of its guides'.
    pub cut: f32,
    /// Where around the shaft it leaves the lock.
    pub phase: f32,
    /// How far it strays from the lock at its tip, in widths.
    pub flyaway: f32,
    /// How far it goes with the single hair beside its guides instead of
    /// with them (0 to 1).
    pub loose: f32,
    pub pigment: Vec3,
    pub tip: Vec3,
}

impl Hair {
    /// Its colour at `t` along it: past `start` the root's pigment gives way
    /// evenly to the tip's. Pigment absorbs by the square of its colour's
    /// logarithm (coat.wgsl `coat_absorbs`); a mean of the colours themselves
    /// would hide dark tips, which the strand's taper leaves little width.
    /// Light takes that of the material's colour times this one, so under a
    /// material that is not white only the way between the two ends is
    /// approximate.
    fn colour(&self, t: f32, start: f32) -> Vec3 {
        if t <= start {
            return self.pigment;
        }
        // A light strand's shade takes its colour past 1, which absorbs none.
        let most = self.pigment.max(self.tip).max_element().max(1.0);
        let pigment = |c: Vec3| {
            (c / most).map(|c| {
                let depth = og_core::math::ln(c.clamp(1e-5, 1.0));
                depth * depth
            })
        };
        let there = (t - start) / (1.0 - start);
        pigment(self.pigment)
            .lerp(pigment(self.tip), there)
            .map(|p| og_core::math::exp(-p.sqrt()))
            * most
    }
}

/// What the scene draws a strands mesh from beside its points
/// ([`crate::RenderScene::set_strands`]).
#[derive(Clone, Debug)]
pub(crate) struct StrandDraw {
    pub coat: Arc<StrandCoat>,
    pub capsules: Vec<Capsule>,
    /// How soaked each guide is ([`crate::Groom::soak`]).
    pub water: Vec<f32>,
    /// Whether the strands lie over the contacts as they are.
    pub rests: bool,
}

impl StrandDraw {
    /// The contacts its strands stay out of.
    fn obstacles(&self) -> &[Capsule] {
        if self.rests { &[] } else { &self.capsules }
    }
}

/// How far a strand gathers into its lock at `clump`, soaked by `water`: the
/// water between wet hairs draws them together (strands.wgsl `drawn_in`).
fn drawn_in(clump: f32, water: f32) -> f32 {
    clump + (0.96 - clump).max(0.0) * water
}

impl StrandCoat {
    /// The guides' points and as many of the single hairs beside them, which
    /// a strands mesh holds before its scalp's.
    pub(crate) fn guide_points(&self) -> usize {
        2 * self.guides as usize * (self.segments as usize + 1)
    }

    pub(crate) fn vertices(&self) -> u64 {
        self.hairs.len() as u64 * 2 * (u64::from(self.segments) + 1)
    }

    pub(crate) fn indices(&self) -> Vec<u32> {
        let row = 2 * (self.segments + 1);
        let edges = (0..self.segments).step_by(self.spans as usize);
        (0..self.hairs.len() as u32)
            .flat_map(|h| edges.clone().map(move |j| (h, j)))
            .flat_map(|(h, j)| {
                let end = (j + self.spans).min(self.segments);
                let [v, w] = [j, end].map(|j| h * row + 2 * j);
                [v, v + 1, w, w, v + 1, w + 1]
            })
            .collect()
    }

    /// The coat as it looks from where `every` strands side by side show
    /// as one: one of so many, as wide as they were together, hiding as
    /// much and standing for as much skin. (Roots lie in no order.)
    pub(crate) fn thinned(&self, every: u32) -> Self {
        let share = every as f32;
        Self {
            // By the square root: a strand stays as long as it is wide.
            spans: every.isqrt().clamp(1, self.segments.div_ceil(3)),
            width: self.width * share,
            skin: self.skin * share,
            hairs: (self.hairs.iter().step_by(every as usize))
                .map(|h| Hair {
                    // In widths: it strays as far.
                    flyaway: h.flyaway / share,
                    ..*h
                })
                .collect(),
            ..*self
        }
    }

    /// The coat as strands.wgsl reads it.
    fn words(&self) -> Vec<u32> {
        let mut out = vec![
            self.hairs.len() as u32,
            self.segments,
            self.tip_start.to_bits(),
            0,
        ];
        let stride = self.segments + 1;
        for h in &self.hairs {
            out.extend(h.root.corners);
            out.extend([h.root.u, h.root.v].map(f32::to_bits));
            out.extend(h.guides.map(|g| g * stride));
            out.extend(h.weights.map(f32::to_bits));
            out.extend([h.cut, h.phase, h.flyaway].map(f32::to_bits));
            out.extend(h.pigment.to_array().map(f32::to_bits));
            let [r, g, b] = h.tip.to_array().map(|c| u32::from(f32_to_f16(c)));
            out.extend([h.loose.to_bits(), r | g << 16, b]);
        }
        out
    }
}

/// The mesh the scene keeps for a coat: its guides', its single hairs' and
/// its scalp's points, with no triangles. Bounds and measurements read it. A
/// guide's points have what they lie over as their normal and first uv
/// ([`Groom::over`]).
///
/// [`Groom::over`]: crate::Groom::over
pub(crate) fn points(groom: &crate::Groom) -> MeshData {
    let point = |p: &Vec3| Vertex {
        position: p.to_array(),
        ..Default::default()
    };
    let guides = groom.guides().iter().zip(groom.over());
    MeshData {
        vertices: guides
            .map(|(p, (out, off))| Vertex {
                normal: out.to_array(),
                uv: [off, 0.0],
                ..point(p)
            })
            .chain(groom.loose().iter().map(point))
            .chain(groom.surface().iter().map(point))
            .collect(),
        indices: Vec::new(),
    }
}

/// The centre and half extent of everything the coat draws. A strand leaves
/// a point of the scalp by a mean of its guides' ways from their roots, so it
/// lies in the scalp's box grown by theirs, which holds a short coat closely;
/// the box round the guides holds a long one.
pub(crate) fn bounds(coat: &StrandCoat, mesh: &MeshData) -> Option<(Vec3, Vec3)> {
    let boxed = |points: &mut dyn Iterator<Item = Vec3>| {
        points.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p), hi.max(p))
        })
    };
    let (lo, hi) = mesh.bounds()?;
    let (guides, scalp) = mesh.vertices.split_at(coat.guide_points());
    let skin = boxed(&mut scalp.iter().map(|v| v.position.into()));
    let ways = boxed(
        &mut guides.chunks(coat.segments as usize + 1).flat_map(|guide| {
            let root = Vec3::from(guide[0].position);
            guide.iter().map(move |v| Vec3::from(v.position) - root)
        }),
    );
    let lo = (lo - coat.margin).max(skin.0 + ways.0 - coat.stray);
    let hi = (hi + coat.margin).min(skin.1 + ways.1 + coat.stray);
    Some(((lo + hi) * 0.5, (hi - lo) * 0.5))
}

/// The eye in the space of a coat drawn at `transform`. An orthographic
/// view looks from far behind its camera.
pub(crate) fn eye(camera: &crate::Camera, transform: &Mat4) -> Vec3 {
    let mut eye = camera.position;
    if matches!(camera.projection, crate::Projection::Orthographic { .. }) {
        eye -= (camera.target - camera.position).normalize_or_zero() * 1e4;
    }
    transform.inverse().transform_point3(eye)
}

/// A frame's rows as strands.wgsl reads them.
fn pose(draw: &StrandDraw, mesh: &MeshData, eye: Vec3) -> Vec<[f32; 4]> {
    let (coat, capsules, water) = (&draw.coat, draw.obstacles(), &draw.water);
    let mut rows = Vec::with_capacity(2 + mesh.vertices.len() + 2 * capsules.len());
    rows.push(eye.extend(coat.width).to_array());
    rows.push([
        coat.clump,
        capsules.len() as f32,
        mesh.vertices.len() as f32,
        coat.guide_points() as f32,
    ]);
    rows.extend(
        mesh.vertices
            .iter()
            .map(|v| Vec3::from(v.position).extend(0.0).to_array()),
    );
    // (A guide's own on each of its points.)
    let stride = coat.segments as usize + 1;
    for (guide, water) in rows[2..].chunks_mut(stride).zip(water) {
        guide.iter_mut().for_each(|p| p[3] = *water);
    }
    for c in capsules {
        rows.push(c.a.extend(c.radius_a).to_array());
        rows.push(c.b.extend(c.radius_b).to_array());
    }
    rows.extend(over(coat, mesh).map(|o| o.to_array()));
    rows
}

/// What each of the guides' points lies over.
fn over(coat: &StrandCoat, mesh: &MeshData) -> impl Iterator<Item = Vec4> {
    (mesh.vertices[..coat.guide_points() / 2].iter()).map(|v| Vec3::from(v.normal).extend(v.uv[0]))
}

/// How far out of the skin a strand's point `at` must go to lie on it, from what
/// the points of the guides it follows by `shares` lie over. A strand grows
/// beside its guides, where a head or a limb is turned from under them: going
/// their way from its own root alone it would sink in. The skin between two
/// points is taken for an arc, which leaves both at the same angle.
fn lifted(at: Vec3, shares: [f32; 3], guides: [Vec3; 3], over: [Vec4; 3]) -> Vec3 {
    let out: Vec3 = (0..3).map(|k| over[k].truncate() * shares[k]).sum();
    // Less the fewer of them are near the skin, or where they lie on two
    // sides of an ear.
    let sure = (4.0 * out.length() - 1.0).min(1.0);
    if sure <= 0.0 {
        return Vec3::ZERO;
    }
    let out = out.normalize();
    let (mut deep, mut near) = (0.0, 0.0);
    for k in (0..3).filter(|&k| over[k].truncate() != Vec3::ZERO) {
        let own = over[k].truncate();
        let skin = guides[k] - own * over[k].w;
        deep += shares[k] * 0.5 * (skin - at).dot(own + out);
        near += shares[k];
    }
    out * (sure * deep.max(0.0) / near)
}

/// strands.wgsl `gathers`.
fn gathers(clump: f32, weights: [f32; 3]) -> f32 {
    let own = ((weights[0] - weights[1]) / (weights[0] + weights[1])).max(1e-6);
    clump * own / (1.0 - clump * (1.0 - own))
}

/// How much of each of its guides a strand follows, their ways from their
/// roots given a quarter, half and all the way along: `weights` where they
/// run together, its nearest alone where they part. A mean of hair that falls
/// to both sides of a parting would stand up between them.
fn followed(weights: [f32; 3], ways: [[Vec3; 3]; 3]) -> [f32; 3] {
    let mut o = weights;
    for k in 1..3 {
        let apart = (0..3).fold(0f32, |most, j| {
            let long = ways[0][j].length().max(ways[k][j].length());
            most.max(ways[k][j].distance(ways[0][j]) / long.max(1e-6))
        });
        let t = ((1.2 - apart) / 0.4).clamp(0.0, 1.0);
        o[k] *= t * t * (3.0 - 2.0 * t);
    }
    let total: f32 = o.iter().sum();
    o.map(|w| w / total.max(1e-6))
}

/// strands.wgsl on the CPU, for a device without compute: it counts no strands
/// (density.rs), so they darken towards their roots instead.
pub(crate) fn ribbons(draw: &StrandDraw, mesh: &MeshData, eye: Vec3) -> MeshData {
    let (coat, capsules, water) = (&draw.coat, draw.obstacles(), &draw.water);
    let points: Vec<Vec3> = mesh.vertices.iter().map(|v| v.position.into()).collect();
    let (curves, surface) = points.split_at(coat.guide_points());
    let (guides, single) = curves.split_at(curves.len() / 2);
    let over: Vec<_> = over(coat, mesh).collect();
    let n = coat.segments as usize;
    let mut vertices = Vec::with_capacity(coat.vertices() as usize);
    let mut line = vec![Vec3::ZERO; n + 1];
    for h in &coat.hairs {
        let root = h.root.position(surface);
        let [fx, fy, _] = h.root.frame(surface);
        let first = h.guides.map(|g| g as usize * (n + 1));
        let offset = guides[first[0]] - root;
        let along = [n.div_ceil(4), n.div_ceil(2), n];
        let ways = first.map(|g| along.map(|j| guides[g + j] - guides[g]));
        let weights = followed(h.weights, ways);
        let (s, c) = og_core::math::sin_cos(h.phase);
        let (sin_turn, cos_turn) = og_core::math::sin_cos((1.5 + h.phase) / n as f32);
        let mut radial = fx * s + fy * c;
        let water = water[h.guides[0] as usize];
        let clump = gathers(drawn_in(coat.clump, water), weights);
        // Water holds a single hair to its lock.
        let loose = h.loose * (1.0 - water);
        let mut shaft = root;
        line[0] = root;
        for j in 1..=n {
            let t = j as f32 / n as f32;
            let gather = clump * t;
            let mut at = root + offset * gather;
            let shares =
                [0, 1, 2].map(|k| weights[k] * (1.0 - gather) + if k == 0 { gather } else { 0.0 });
            for k in 0..3 {
                let along = guides[first[k] + j].lerp(single[first[k] + j], loose);
                at += (along - guides[first[k]]) * (shares[k] * h.cut);
            }
            at += lifted(
                at,
                shares,
                first.map(|g| guides[g + j]),
                first.map(|g| over[g + j]),
            );
            // Carry the flyaway around the local shaft instead of
            // scattering in world XZ. Its curl follows the moving surface.
            if let Some(axis) = (at - shaft).try_normalize() {
                radial = (radial - axis * axis.dot(radial))
                    .try_normalize()
                    .unwrap_or_else(|| perpendicular(axis));
                radial = radial * cos_turn + axis.cross(radial) * sin_turn;
            }
            shaft = at;
            let stray = radial * (coat.width * t * h.flyaway * (1.0 - water));
            [line[j - 1], line[j]] = outside_edge(
                [line[j - 1], at + stray],
                j == 1,
                capsules,
                0.5 * coat.width,
            );
        }
        let mut last = Vec3::ZERO;
        for j in 0..=n {
            let t = j as f32 / n as f32;
            let along = (line[(j + 1).min(n)] - line[j.saturating_sub(1)])
                .try_normalize()
                .unwrap_or(Vec3::Y);
            let mut side = along
                .cross(eye - line[j])
                .try_normalize()
                .unwrap_or_else(|| perpendicular(along));
            if last.dot(side) < 0.0 {
                side = -side;
            }
            last = side;
            let half = side * (0.5 * coat.width * (1.0 - 0.95 * t * t));
            let color = (h.colour(t, coat.tip_start) * (0.34 + 0.66 * t.sqrt())).extend(1.0);
            for (u, p) in [(0.0, line[j] - half), (1.0, line[j] + half)] {
                vertices.push(Vertex {
                    position: p.to_array(),
                    normal: side.cross(along).to_array(),
                    uv: [u, t],
                    color: color.to_array(),
                    tangent: (side * coat.width).extend(1.0).to_array(),
                });
            }
        }
    }
    MeshData {
        vertices,
        indices: coat.indices(),
    }
}

pub(crate) struct StrandPipelines {
    pub(super) density: super::density::Density,
    /// Poses uploaded, of every coat.
    poses: Cell<u64>,
    layout: wgpu::BindGroupLayout,
    expand: Deferred<wgpu::ComputePipeline>,
}

/// A coat on the GPU, beside the vertices it expands into.
pub(crate) struct StrandMesh {
    pub(crate) coat: Arc<StrandCoat>,
    words: wgpu::Buffer,
    pose: wgpu::Buffer,
    /// What `pose` holds, and the mesh's revision it is of.
    rows: Vec<[f32; 4]>,
    revision: Option<u64>,
    group: wgpu::BindGroup,
    /// The vertices the coat expands into.
    pub(super) output: wgpu::Buffer,
    /// Which of all poses it has, wherever the eye is, and which the vertices
    /// hold (0: none yet).
    posed: u64,
    pub(super) drawn: Cell<u64>,
    pub(crate) history: History,
}

impl StrandPipelines {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let entries: Vec<_> = (0..3)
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
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("strands"),
            entries: &entries,
        });
        let expand = {
            let (device, layout) = (device.clone(), layout.clone());
            Deferred::anywhere(move || {
                crate::traffic::create_compute_pipeline(
                    &device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some("strands"),
                        layout: Some(&device.create_pipeline_layout(
                            &wgpu::PipelineLayoutDescriptor {
                                label: Some("strands"),
                                bind_group_layouts: &[Some(&layout)],
                                immediate_size: 0,
                            },
                        )),
                        module: &crate::gpu::shader_module(
                            &device,
                            wgpu::ShaderModuleDescriptor {
                                label: Some("strands"),
                                source: wgpu::ShaderSource::Wgsl(WGSL.into()),
                            },
                        ),
                        entry_point: Some("expand"),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        Self {
            density: super::density::Density::new(device, queue),
            poses: Cell::new(0),
            layout,
            expand,
        }
    }

    pub(crate) fn mesh(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        draw: &StrandDraw,
        mesh: &MeshData,
        output: &wgpu::Buffer,
    ) -> StrandMesh {
        let words = crate::buffer_init(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("strands coat"),
                contents: bytemuck::cast_slice(&draw.coat.words()),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            },
        );
        let guides = draw.coat.guide_points() / 2;
        let rows = 2 + mesh.vertices.len() + 2 * draw.obstacles().len() + guides;
        let (pose, group) = self.pose(device, &words, output, rows);
        StrandMesh {
            coat: draw.coat.clone(),
            words,
            pose,
            rows: Vec::new(),
            revision: None,
            group,
            output: output.clone(),
            posed: 0,
            drawn: Cell::new(0),
            history: History::new(device, output.size()),
        }
    }

    fn pose(
        &self,
        device: &wgpu::Device,
        words: &wgpu::Buffer,
        output: &wgpu::Buffer,
        rows: usize,
    ) -> (wgpu::Buffer, wgpu::BindGroup) {
        let pose = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("strands pose"),
                size: rows as u64 * 16,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let entries: Vec<_> = [words, &pose, output]
            .into_iter()
            .enumerate()
            .map(|(i, b)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: b.as_entire_binding(),
            })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("strands"),
            layout: &self.layout,
            entries: &entries,
        });
        (pose, group)
    }

    /// Uploads this frame's pose, seen from `eye`: all of it when the mesh,
    /// at `revision`, has another than it had, else only the eye. A coat on
    /// someone who walks sees the eye move every frame.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        strands: &mut StrandMesh,
        draw: &StrandDraw,
        mesh: &MeshData,
        revision: u64,
        eye: Vec3,
    ) {
        // The first row is the eye's.
        let first = eye.extend(draw.coat.width).to_array();
        let rows = (strands.revision != Some(revision)).then(|| pose(draw, mesh, eye));
        strands.revision = Some(revision);
        let Some(rows) = rows.filter(|rows| rows.get(1..) != strands.rows.get(1..)) else {
            if strands.rows[0] != first {
                strands.rows[0] = first;
                crate::traffic::write_buffer(queue, &strands.pose, 0, bytemuck::bytes_of(&first));
                strands.history.change();
            }
            return;
        };
        self.poses.set(self.poses.get() + 1);
        strands.posed = self.poses.get();
        if strands.pose.size() < rows.len() as u64 * 16 {
            (strands.pose, strands.group) =
                self.pose(device, &strands.words, &strands.output, rows.len());
        }
        crate::traffic::write_buffer(queue, &strands.pose, 0, bytemuck::cast_slice(&rows));
        strands.rows = rows;
        strands.history.change();
    }

    pub(crate) fn encode(
        &self,
        encoder: &mut crate::Encoder,
        strands: &StrandMesh,
        output: &wgpu::Buffer,
        reset: bool,
        drawn: bool,
    ) {
        strands
            .history
            .encode(encoder, output, reset, drawn, |encoder| {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("strands"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(self.expand.wait());
                pass.set_bind_group(0, &strands.group, &[]);
                let groups = (strands.coat.hairs.len() as u32).div_ceil(64);
                pass.dispatch_workgroups(groups.min(65535), groups.div_ceil(65535), 1);
                strands.drawn.set(strands.posed);
            });
    }
}

impl StrandMesh {
    /// Whether it holds the coat `draw` draws.
    pub(crate) fn of(&self, draw: &StrandDraw) -> bool {
        Arc::ptr_eq(&self.coat, &draw.coat)
    }

    pub(crate) fn bytes(&self) -> u64 {
        self.words.size() + self.pose.size() + self.history.previous.size()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Groom, GroomForces, GroomStyle, Scalp};

    fn style(guides: u32, strands: u32, segments: u32) -> GroomStyle {
        GroomStyle {
            seed: 1,
            guides,
            strands,
            segments,
            length: 0.15,
            width: 0.001,
            clump: 0.45,
            curl: 0.0,
            turns: 2.0,
            comb: Vec3::ZERO,
            flow: vec![],
            lengths: vec![],
            tip_colors: vec![],
            tip_start: 0.5,
            density: vec![],
            roots: vec![],
            edges: vec![],
            stiffness: 0.25,
            drag: 5.0,
            separation: 0.0,
            hang: None,
            tied: false,
        }
    }

    fn draw(groom: &Groom, eye: Vec3) -> MeshData {
        let draw = StrandDraw {
            coat: groom.coat().clone(),
            capsules: groom.capsules().to_vec(),
            water: groom.water().to_vec(),
            rests: groom.rests(),
        };
        ribbons(&draw, &points(groom), eye)
    }

    /// The middle of ribbon vertices `v` and `v + 1`.
    fn middle(mesh: &MeshData, v: usize) -> Vec3 {
        let at = |i: usize| Vec3::from(mesh.vertices[i].position);
        (at(v) + at(v + 1)) * 0.5
    }

    /// Roots stay on the scalp whichever way the ribbons turn, tinted by
    /// the paint under them.
    #[test]
    fn strands_stand_on_the_scalp_in_its_colours_from_any_eye() {
        let scalp = Scalp {
            positions: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            indices: vec![0, 1, 2],
            colors: vec![Vec3::X, Vec3::Y, Vec3::Z],
        };
        let groom = Groom::new(&scalp, &style(3, 40, 4)).unwrap();
        let front = draw(&groom, Vec3::new(1.0, 0.0, 2.0));
        let side = draw(&groom, Vec3::new(-2.0, 1.0, 0.0));
        assert_eq!(front.indices.len(), 40 * 4 * 6);
        for v in (0..front.vertices.len()).step_by(10) {
            let root = middle(&front, v);
            assert!(root.distance(middle(&side, v)) < 1e-5);
            let [r, g, b, _] = front.vertices[v].color;
            assert!((g / (r + g + b) - root.x).abs() < 1e-4);
            assert!((b / (r + g + b) - root.y).abs() < 1e-4);
        }
    }

    /// A strand keeps its root's colour up to `tip_start` and ends in its tip's,
    /// as light or dark as its root is.
    #[test]
    fn strands_turn_into_the_colour_of_their_tips() {
        let (root, tip) = (Vec3::new(0.4, 0.2, 0.02), Vec3::new(0.02, 0.2, 0.6));
        let scalp = Scalp {
            positions: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            indices: vec![0, 1, 2],
            colors: vec![root; 3],
        };
        let tipped = GroomStyle {
            tip_colors: vec![tip; 3],
            ..style(3, 40, 4)
        };
        let mesh = draw(&Groom::new(&scalp, &tipped).unwrap(), Vec3::Z);
        for strand in mesh.vertices.chunks(10) {
            // The CPU's strands darken towards their roots (`ribbons`).
            let at = |j: usize| {
                let v = &strand[2 * j];
                Vec3::from_slice(&v.color) / (0.34 + 0.66 * v.uv[1].sqrt())
            };
            let shade = at(0).y / root.y;
            assert!(at(2).abs_diff_eq(root * shade, 1e-5));
            assert!(at(4).abs_diff_eq(tip * shade, 1e-5));
            let half = at(3);
            assert!(half.x < 0.5 * at(2).x && half.x > at(4).x);
            assert!((half.y - at(2).y).abs() < 1e-5);
            assert!(half.z < at(4).z && half.z > at(2).z);
        }

        // Colours past 1 neither jump where the change starts nor end short.
        let (root, tip) = (Vec3::new(1.5, 1.2, 0.3), Vec3::new(0.02, 1.4, 1.8));
        let scalp = Scalp {
            colors: vec![root; 3],
            ..scalp
        };
        let bright = GroomStyle {
            tip_colors: vec![tip; 3],
            tip_start: 0.499_999_9,
            ..tipped
        };
        let mesh = draw(&Groom::new(&scalp, &bright).unwrap(), Vec3::Z);
        for strand in mesh.vertices.chunks(10) {
            let at = |j: usize| {
                let v = &strand[2 * j];
                Vec3::from_slice(&v.color) / (0.34 + 0.66 * v.uv[1].sqrt())
            };
            let shade = at(0).x / root.x;
            assert!(at(2).abs_diff_eq(root * shade, 0.01));
            assert!(at(4).abs_diff_eq(tip * shade, 1e-4));
        }
    }

    #[test]
    fn a_nearer_guide_on_the_reverse_face_of_a_thin_ear_pulls_no_strand_through_it() {
        let scalp = Scalp {
            positions: [
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, -0.001],
                [0.0, 1.0, -0.001],
                [1.0, 0.0, -0.001],
            ]
            .map(Vec3::from)
            .to_vec(),
            indices: (0..6).collect(),
            colors: vec![],
        };
        let ear = GroomStyle {
            clump: 0.0,
            roots: vec![Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 0.3, 0.3)],
            density: vec![1.0, 1.0, 1.0, 0.0, 0.0, 0.0],
            ..style(2, 32, 2)
        };
        let mesh = draw(&Groom::new(&scalp, &ear).unwrap(), Vec3::new(1.0, 0.0, 2.0));
        for v in (4..mesh.vertices.len()).step_by(6) {
            assert!(middle(&mesh, v).z > 0.1);
        }
    }

    /// Strands whose roots are neighbours stay neighbours at their tips, also
    /// where one follows another guide than the next: a coat parts nowhere. A
    /// clump of 1 still brings every tip to its guide's.
    #[test]
    fn a_coat_gathers_into_locks_without_parting_between_them() {
        let scalp = Scalp {
            positions: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            indices: vec![0, 1, 2],
            colors: vec![],
        };
        let tips = |clump, water| {
            let coat = GroomStyle {
                clump,
                roots: vec![Vec3::new(0.0, 0.2, 0.2), Vec3::new(0.0, 0.6, 0.2)],
                ..style(2, 4000, 4)
            };
            let mut groom = Groom::new(&scalp, &coat).unwrap();
            groom.soak(|_| water);
            let mesh = draw(&groom, Vec3::new(0.3, 0.3, 5.0));
            let mut tips: Vec<[f32; 2]> = (0..mesh.vertices.len())
                .step_by(10)
                .map(|v| [middle(&mesh, v), middle(&mesh, v + 8)])
                .filter(|[root, _]| (root.y - 0.2).abs() < 0.05 && (0.2..0.6).contains(&root.x))
                .map(|[root, tip]| [root.x, tip.x])
                .collect();
            tips.sort_by(|a, b| a[1].total_cmp(&b[1]));
            tips
        };
        let locks = tips(0.45, 0.0);
        let widest = |t: &[[f32; 2]]| t.windows(2).fold(0f32, |w, p| w.max(p[1][1] - p[0][1]));
        assert!(locks.len() > 200);
        assert!(widest(&locks) < 0.03, "a gap of {}", widest(&locks));
        // Gathered all the same: a strand near a guide ends nearer to it.
        assert!(
            locks
                .iter()
                .any(|[root, tip]| *root > 0.27 && *root < 0.3 && *tip < root - 0.02)
        );
        // Water draws nearly all of a lock together.
        let near = |t: &[[f32; 2]]| {
            let held = |t: &&[f32; 2]| (t[1] - 0.2).abs().min((t[1] - 0.6).abs()) < 0.05;
            t.iter().filter(held).count() as f32 / t.len() as f32
        };
        let (dry, soaked) = (near(&locks), near(&tips(0.45, 1.0)));
        assert!(dry < 0.5 && soaked > 0.8, "{dry} {soaked}");
        for [root, tip] in tips(1.0, 0.0) {
            let guide = if root < 0.4 { 0.2 } else { 0.6 };
            assert!((tip - guide).abs() < 0.02, "{root} ends at {tip}");
        }
    }

    /// Hair combed to both sides lies to one or the other at the parting, also
    /// between a guide of each.
    #[test]
    fn no_strand_stands_up_in_a_parting() {
        let scalp = Scalp {
            positions: [[-0.02, 0.0, 0.0], [0.02, 0.0, 0.0], [0.0, 0.0, -0.02]]
                .map(Vec3::from)
                .to_vec(),
            indices: vec![0, 1, 2],
            colors: vec![],
        };
        let guide = |x: f32| (0..8).map(move |_| Vec3::new(x, 0.0, 0.2).normalize() * 0.02);
        let parted = GroomStyle {
            clump: 0.0,
            roots: vec![Vec3::ZERO, Vec3::Y],
            edges: guide(-1.0).chain(guide(1.0)).collect(),
            ..style(2, 100, 8)
        };
        let mesh = draw(&Groom::new(&scalp, &parted).unwrap(), Vec3::Z);
        for v in (0..mesh.vertices.len()).step_by(18) {
            let [root, tip] = [v, v + 16].map(|v| middle(&mesh, v));
            assert!((tip - root).x.abs() > 0.12, "{root} {tip}");
        }
        // Between locks that only lean apart a coat stays whole.
        let guide = |x: f32| (0..8).map(move |_| Vec3::new(x, 0.0, 1.0).normalize() * 0.02);
        let leaning = GroomStyle {
            edges: guide(-0.32).chain(guide(0.32)).collect(),
            ..parted
        };
        let mesh = draw(&Groom::new(&scalp, &leaning).unwrap(), Vec3::Z);
        let mut tips: Vec<_> = (0..mesh.vertices.len())
            .step_by(18)
            .map(|v| middle(&mesh, v + 16).x)
            .collect();
        tips.sort_by(f32::total_cmp);
        let gap = tips.windows(2).map(|t| t[1] - t[0]).fold(0.0, f32::max);
        assert!(gap < 0.02, "{gap} between two hairs");
    }

    /// Long hair covers the head it falls over from its roots on: a strand
    /// lies on the skin beside its guides, which is turned from theirs.
    #[test]
    fn no_strand_sinks_into_the_head_between_its_guides() {
        const RADIUS: f32 = 0.09;
        let scalp = crate::systems::groom::skin::tests::dome(RADIUS, 48, 12);
        let long = GroomStyle {
            length: 0.3,
            ..style(220, 2000, 16)
        };
        let mut groom = Groom::new(&scalp, &long).unwrap();
        for _ in 0..180 {
            let fall = GroomForces {
                frame: None,
                gravity: Vec3::NEG_Y * 9.81,
                air: Default::default(),
                capsules: vec![],
            };
            groom.step(1.0 / 60.0, None, fall).unwrap();
        }
        let mesh = draw(&groom, Vec3::Z);
        let points = (0..mesh.vertices.len())
            .step_by(2)
            .map(|v| middle(&mesh, v));
        let mut off: Vec<_> = (points.filter(|p| p.y > 0.01))
            .map(|p| p.length() - RADIUS)
            .collect();
        off.sort_by(f32::total_cmp);
        // But for a few where it parts, at the very crown.
        let few = off[off.len() / 500];
        assert!(few > -0.001, "{few} under the skin");
        // And it lies there, not over it.
        let most = off[off.len() * 9 / 10];
        assert!(most < 0.004, "{most} off");
    }

    /// A finger pushed into a lock parts its strands between their points too:
    /// none is drawn through it.
    #[test]
    fn no_strand_is_drawn_through_a_contact() {
        let scalp = Scalp {
            positions: [[0.0, 0.0, 0.0], [0.04, 0.0, 0.0], [0.0, 0.0, 0.04]]
                .map(Vec3::from)
                .to_vec(),
            indices: vec![0, 1, 2],
            colors: vec![],
        };
        let lock = GroomStyle {
            density: vec![1.0; 3],
            comb: Vec3::NEG_Y,
            ..style(6, 200, 5)
        };
        let mut groom = Groom::new(&scalp, &lock).unwrap();
        let mut finger = Capsule {
            a: Vec3::new(-0.06, -0.075, -0.1),
            b: Vec3::new(-0.06, -0.075, 0.1),
            radius_a: 0.006,
            radius_b: 0.006,
        };
        let mut touched = 0;
        for _ in 0..50 {
            finger.a.x += 0.002;
            finger.b.x += 0.002;
            let push = GroomForces {
                frame: None,
                gravity: Vec3::NEG_Y * 9.81,
                air: Default::default(),
                capsules: vec![finger],
            };
            groom.step(1.0 / 60.0, None, push).unwrap();
            let mesh = draw(&groom, Vec3::Z);
            for v in (0..mesh.vertices.len()).step_by(12) {
                for j in 0..5 {
                    let [a, b] = [v + 2 * j, v + 2 * j + 2].map(|v| middle(&mesh, v));
                    let near = (0..=32).map(|k| a.lerp(b, k as f32 / 32.0));
                    let away = near.map(|p| finger.surface(p, 0.0).0).fold(1.0, f32::min);
                    assert!(away > -2e-4, "{away} at {a} {b}");
                    touched += u32::from(away < 1e-3);
                }
            }
        }
        assert!(touched > 100, "{touched}");
    }

    /// Seen from afar a coat of fewer strands hides as much of the skin, over
    /// the same of it and as far out, as all of them do: fewer that are no wider
    /// would go bald, and wider ones that stray by their width would bristle.
    #[test]
    fn a_thinned_coat_covers_what_the_whole_one_does() {
        let scalp = Scalp {
            positions: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            indices: vec![0, 1, 2],
            colors: vec![],
        };
        let groom = Groom::new(&scalp, &style(40, 32_000, 7)).unwrap();
        let eye = Vec3::new(0.3, 0.3, 40.0);
        let seen = |coat: Arc<StrandCoat>| {
            let draw = StrandDraw {
                coat,
                capsules: vec![],
                water: groom.water().to_vec(),
                rests: true,
            };
            let mesh = ribbons(&draw, &points(&groom), eye);
            let (mut area, mut middle, mut out) = (0.0, Vec3::ZERO, 0.0);
            for t in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| Vec3::from(mesh.vertices[i as usize].position));
                let own = 0.5 * (b - a).cross(c - a).length();
                let at = (a + b + c) / 3.0;
                area += own;
                middle += at * own;
                out += at.z * at.z * own;
            }
            (area, middle / area, (out / area).sqrt(), mesh.indices.len())
        };
        let whole = seen(groom.coat().clone());
        for every in [4, 16, 64] {
            let few = seen(groom.coat().thinned(every).into());
            assert!(
                (few.0 / whole.0 - 1.0).abs() < 0.05,
                "{} {}",
                few.0,
                whole.0
            );
            assert!(few.1.distance(whole.1) < 0.03, "{} {}", few.1, whole.1);
            assert!(
                (few.2 / whole.2 - 1.0).abs() < 0.05,
                "{} {}",
                few.2,
                whole.2
            );
            assert!(few.3 * every as usize <= whole.3);
        }
    }

    /// The box culling and the strands' grid use holds every strand of a coat,
    /// also one that gathers far from its guides.
    #[test]
    fn bounds_hold_every_strand() {
        let scalp = Scalp {
            positions: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            indices: vec![0, 1, 2],
            colors: vec![],
        };
        for (clump, length) in [(1.0, 1.0), (0.0, 0.05), (0.5, 4.0)] {
            let coat = GroomStyle {
                clump,
                length,
                width: 0.01,
                ..style(2, 200, 6)
            };
            let mut groom = Groom::new(&scalp, &coat).unwrap();
            let mut gust = GroomForces {
                frame: None,
                gravity: Vec3::ZERO,
                air: Default::default(),
                capsules: vec![],
            };
            gust.air.wind = Vec3::X * 9.0;
            for _ in 0..20 {
                groom.step(1.0 / 60.0, None, gust.clone()).unwrap();
            }
            let (centre, half) = bounds(groom.coat(), &points(&groom)).unwrap();
            for v in draw(&groom, Vec3::Z).vertices {
                assert!((Vec3::from(v.position) - centre).abs().cmple(half).all());
            }
        }
    }
}
