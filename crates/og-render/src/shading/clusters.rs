//! Forward+ clustered lighting.
//!
//! The view is cut into [`CLUSTER_GRID`] clusters: 16 × 9 screen tiles,
//! each split into 24 slices of view depth (logarithmic between the
//! camera's near and far planes for a perspective camera, even for an
//! orthographic one). Every frame the CPU assigns each point and spot light
//! to the clusters its sphere of influence (`range`) can touch: the sphere's
//! view-space box, clipped to the near plane, projected to a screen
//! rectangle (widened by a pixel for the TAA jitter) and a depth range. The
//! lit shader finds its fragment's cluster from the pixel and the view depth
//! and shades only that cluster's lights, in scene order, so a light it
//! skips is one that adds exactly zero there and frames with the old
//! per-fragment loop's lights are unchanged.
//!
//! The CPU build was measured against a compute pass and kept: at 256
//! lights it takes tens of microseconds, less
//! than a compute dispatch's own overhead. The tables reach the shader as
//! read-only storage buffers.
//!
//! Limits, and how they degrade:
//! - Lights whose sphere misses the view are culled (`lights_culled`).
//! - At most [`MAX_LIGHTS`] visible lights are drawn: past that the ones
//!   with the most radiance at the camera are kept (intensity × the
//!   brightest channel of the colour over the squared distance from the
//!   camera, at least 1 m), the rest counted in `lights_dropped`.
//! - A cluster holds at most [`MAX_CLUSTER_LIGHTS`]. Past that cap a
//!   cluster keeps its most important lights (the same score) and loses the
//!   rest there only (`cluster_lights_dropped`).

use crate::frame::{CameraFrame, Frustum};
use crate::scene::{LightDesc, LightKind};
use glam::{Vec3, Vec4};
pub use og_render_data::clusters::*;

/// The frame layout's entry for the light tables (binding 7,
/// [`LIGHT_TABLES_AT`]).
pub(crate) fn layout_entry(stages: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 7,
        visibility: stages,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// The light tables' buffer, at its fixed size.
pub(crate) fn buffer(device: &wgpu::Device) -> wgpu::Buffer {
    const _: () = assert!(std::mem::size_of::<crate::frame::LightGpu>() == LIGHT_VEC4S * 16);
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some("light tables"),
            size: LIGHT_TABLES_AT[4],
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    )
}

/// Writes `lights`' records alone into the light tables `buffer`.
pub(crate) fn write_records(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    lights: &[crate::frame::LightGpu],
) {
    if !lights.is_empty() {
        let bytes = bytemuck::cast_slice(lights);
        crate::traffic::write_buffer(queue, buffer, LIGHT_TABLES_AT[0], bytes);
    }
}

/// Writes `lights`, the frame's local shadow views `tiles` and the clusters
/// `built` into the light tables `buffer`.
pub(crate) fn write_tables(
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    lights: &[crate::frame::LightGpu],
    tiles: &[crate::TileGpu],
    built: &ClusterBuilder,
) {
    if lights.is_empty() {
        return;
    }
    write_records(queue, buffer, lights);
    if !tiles.is_empty() {
        crate::traffic::write_buffer(
            queue,
            buffer,
            LIGHT_TABLES_AT[1],
            bytemuck::cast_slice(&tiles[..tiles.len().min(SHADOW_TILES)]),
        );
    }
    crate::traffic::write_buffer(
        queue,
        buffer,
        LIGHT_TABLES_AT[2],
        bytemuck::cast_slice(&built.table),
    );
    crate::traffic::write_buffer(
        queue,
        buffer,
        LIGHT_TABLES_AT[3],
        bytemuck::cast_slice(&built.ref_words()),
    );
}

/// The light lists of cube faces drawn without clusters (probes.rs: the
/// reflection probes' captures).
pub(crate) struct FaceLights {
    /// Each face's frame uniform `cluster`: -1, its list's first reference
    /// and its count (clusters.rs `frame_lights`); zero, every light, for
    /// a face past the lists' room ([`FACE_LISTS`]).
    pub cluster: Vec<[f32; 4]>,
    /// The lists' references, from [`LIGHT_REFS`] on.
    refs: Vec<u8>,
}

/// Writes the faces' lists after the clusters' references in `buffer`.
pub(crate) fn write_face_lights(queue: &wgpu::Queue, buffer: &wgpu::Buffer, lists: &FaceLights) {
    if lists.refs.is_empty() {
        return;
    }
    let mut bytes = lists.refs.clone();
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    crate::traffic::write_buffer(
        queue,
        buffer,
        LIGHT_TABLES_AT[3] + LIGHT_REFS as u64,
        &bytes,
    );
}

/// What the camera looks like to the cluster build.
pub(crate) struct ClusterView<'a> {
    pub camera: &'a CameraFrame,
    pub frustum: &'a Frustum,
    pub position: Vec3,
    pub near: f32,
    pub far: f32,
    pub width: u32,
    pub height: u32,
}

/// One frame's clusters.
#[derive(Default)]
pub(crate) struct ClusterStats {
    /// Lights outside the view.
    pub culled: u32,
    /// Visible lights past [`MAX_LIGHTS`].
    pub dropped: u32,
    /// Light references dropped from clusters over their cap.
    pub refs_dropped: u32,
    /// Light references stored.
    pub refs: u32,
}

/// The CPU cluster build. Its vectors are kept between frames.
#[derive(Default)]
pub(crate) struct ClusterBuilder {
    /// Scene indices of the lights drawn, in scene order (their records).
    pub kept: Vec<usize>,
    /// Per cluster: first reference | count << 24.
    pub table: Vec<u32>,
    /// One byte per reference.
    pub refs: Vec<u8>,
    /// The depth slices' near and far planes of the last build (what
    /// [`ClusterBuilder::bin_decals`] slices by).
    planes: (f32, f32),
    /// x: clusters across per pixel, y: down per pixel, z and w: the depth
    /// slice's scale and bias (of log2 depth for a perspective camera).
    pub params: [f32; 4],
    pub stats: ClusterStats,
    boxes: Vec<[u32; 6]>,
    order: Vec<usize>,
    total: Vec<u32>,
    count: Vec<u32>,
    fill: Vec<u32>,
    scores: Vec<f32>,
    /// A renderer made without rect lights (`LitFeatures::AREA_LIGHTS`)
    /// keeps none: no record, no shadow, no light anywhere.
    pub skip_rects: bool,
}

/// The light's weight when lights must be dropped.
pub(crate) fn importance(light: &LightDesc, eye: Vec3) -> f32 {
    let d2 = (light.position - eye).length_squared().max(1.0);
    light.color.max_element().max(0.0) * light.intensity.max(0.0) / d2
}

impl ClusterBuilder {
    /// Assigns the lights to clusters.
    pub fn build(&mut self, lights: &[LightDesc], view: &ClusterView) {
        self.stats = ClusterStats::default();
        self.select(lights, view);
        self.assign(lights, view);
    }

    /// Assigns `kept` (another view's [`ClusterBuilder::kept`], whose light
    /// records are shared) to this view's clusters: the planar reflection's
    /// mirrored camera shades the main view's lights.
    pub fn build_kept(&mut self, lights: &[LightDesc], kept: &[usize], view: &ClusterView) {
        self.stats = ClusterStats::default();
        self.kept.clear();
        self.kept.extend_from_slice(kept);
        self.assign(lights, view);
    }

    /// The light list of each of `faces` (cube faces' frustums): the kept
    /// lights whose sphere it touches, in scene order, so a face shades
    /// what it shaded walking every light and skips only lights that add
    /// exactly zero in it (as a cluster skips them).
    pub fn face_lights(
        &self,
        lights: &[LightDesc],
        faces: impl Iterator<Item = Frustum>,
    ) -> FaceLights {
        let spheres: Vec<(Vec3, f32)> = self
            .kept
            .iter()
            .map(|&i| light_bounding_sphere(&lights[i]))
            .collect();
        let room = FACE_LISTS * MAX_LIGHTS;
        let mut refs = Vec::new();
        let cluster = faces
            .map(|frustum| {
                let first = refs.len();
                if first + spheres.len() > room {
                    return [0.0; 4];
                }
                refs.extend(
                    spheres
                        .iter()
                        .enumerate()
                        .filter(|(_, (c, r))| frustum.intersects_sphere(*c, r.max(1e-3)))
                        .map(|(k, _)| k as u8),
                );
                [
                    -1.0,
                    (LIGHT_REFS + first) as f32,
                    (refs.len() - first) as f32,
                    0.0,
                ]
            })
            .collect();
        FaceLights { cluster, refs }
    }

    /// The visible lights, then the most important [`MAX_LIGHTS`] of them.
    fn select(&mut self, lights: &[LightDesc], view: &ClusterView) {
        self.kept.clear();
        for (i, l) in lights.iter().enumerate() {
            if self.skip_rects && matches!(l.kind, LightKind::Rect { .. }) {
                continue;
            }
            let (center, radius) = light_bounding_sphere(l);
            if view.frustum.intersects_sphere(center, radius.max(1e-3)) {
                self.kept.push(i);
            } else {
                self.stats.culled += 1;
            }
        }
        if self.kept.len() > MAX_LIGHTS {
            self.scores.clear();
            self.scores.extend(
                self.kept
                    .iter()
                    .map(|&i| importance(&lights[i], view.position)),
            );
            let mut by_score: Vec<usize> = (0..self.kept.len()).collect();
            og_core::sort::sort_by(&mut by_score, |&a, &b| {
                self.scores[b].total_cmp(&self.scores[a]).then(a.cmp(&b))
            });
            let mut keep = vec![false; self.kept.len()];
            for &k in &by_score[..MAX_LIGHTS] {
                keep[k] = true;
            }
            self.stats.dropped = (self.kept.len() - MAX_LIGHTS) as u32;
            let mut k = 0;
            self.kept.retain(|_| {
                k += 1;
                keep[k - 1]
            });
        }
    }

    /// The kept lights' clusters, capped, in the tables.
    fn assign(&mut self, lights: &[LightDesc], view: &ClusterView) {
        let near = view.near.max(1e-4);
        let far = view.far.max(near * 1.0001);
        self.planes = (near, far);
        let gz = CLUSTER_GRID[2] as f32;
        let (scale, bias) = if view.camera.orthographic {
            let scale = gz / (far - near);
            (scale, -near * scale)
        } else {
            let scale = gz / (far / near).log2();
            (scale, -near.log2() * scale)
        };
        self.params = [
            CLUSTER_GRID[0] as f32 / view.width.max(1) as f32,
            CLUSTER_GRID[1] as f32 / view.height.max(1) as f32,
            scale,
            bias,
        ];

        // Each kept light's cluster box.
        self.boxes.clear();
        for &i in &self.kept {
            let (center, radius) = light_bounding_sphere(&lights[i]);
            let b = sphere_box(center, radius, view, near, scale, bias);
            self.boxes.push(b);
        }

        // Count, cap, then fill in importance order.
        self.total.clear();
        self.total.resize(CLUSTERS, 0);
        for b in &self.boxes {
            for_each_cluster(b, |c| self.total[c] += 1);
        }
        // Every cluster at its cap fits the references' buffer (LIGHT_REFS).
        let cap = MAX_CLUSTER_LIGHTS as u32;
        self.count.clear();
        self.count.extend(self.total.iter().map(|&t| t.min(cap)));
        let overflow = self.total.iter().any(|&t| t > cap);
        self.table.clear();
        let mut offset = 0u32;
        for &n in &self.count {
            self.table.push(offset | (n << 24));
            offset += n;
        }
        self.stats.refs = offset;
        self.stats.refs_dropped = self.total.iter().map(|&t| t - t.min(cap)).sum();
        self.order.clear();
        self.order.extend(0..self.kept.len());
        if overflow {
            self.scores.clear();
            self.scores.extend(
                self.kept
                    .iter()
                    .map(|&i| importance(&lights[i], view.position)),
            );
            let scores = &self.scores;
            og_core::sort::sort_by(&mut self.order, |&a, &b| {
                scores[b].total_cmp(&scores[a]).then(a.cmp(&b))
            });
        }
        self.refs.clear();
        self.refs.resize(offset as usize, 0);
        self.fill.clear();
        self.fill.resize(CLUSTERS, 0);
        for &r in &self.order {
            let (refs, fill, count, table) =
                (&mut self.refs, &mut self.fill, &self.count, &self.table);
            for_each_cluster(&self.boxes[r], |c| {
                if fill[c] < count[c] {
                    refs[((table[c] & 0x00ff_ffff) + fill[c]) as usize] = r as u8;
                    fill[c] += 1;
                }
            });
        }
        if overflow {
            // Shade in scene order, as without the cap.
            for (c, &n) in self.count.iter().enumerate() {
                let first = (self.table[c] & 0x00ff_ffff) as usize;
                self.refs[first..first + n as usize].sort_unstable();
            }
        }
    }

    /// The references as little-endian words, padded to whole vec4s.
    pub fn ref_words(&self) -> Vec<u32> {
        let mut words: Vec<u32> = self
            .refs
            .chunks(4)
            .map(|c| {
                let mut b = [0u8; 4];
                b[..c.len()].copy_from_slice(c);
                u32::from_le_bytes(b)
            })
            .collect();
        words.resize(words.len().next_multiple_of(4).max(4), 0);
        words
    }
}

/// One frame's decals binned into the clusters of the main view and of each
/// planar reflection: `cells` is a table a view (one word per cluster: where
/// in `cells` its references start, 24 bits, and their count, 8 bits)
/// followed by every view's references (one decal record index a word,
/// ascending within a cluster, so later decals blend over earlier).
#[derive(Default)]
pub(crate) struct DecalBins {
    pub cells: Vec<u32>,
    /// References dropped from clusters over [`crate::MAX_CLUSTER_DECALS`].
    pub refs_dropped: u32,
    boxes: Vec<(u32, [u32; 6])>,
    count: Vec<u32>,
    fill: Vec<u32>,
}

impl DecalBins {
    /// Empties the bins, with room for the tables of `views` views.
    pub fn clear(&mut self, views: usize) {
        self.cells.clear();
        self.cells.resize(views * CLUSTERS, 0);
        self.refs_dropped = 0;
    }
}

impl ClusterBuilder {
    /// Bins the decals' bounding spheres (centre, radius, in record order)
    /// into the clusters of the view this builder last built, as `out`'s
    /// `table`: a cluster over [`crate::MAX_CLUSTER_DECALS`] keeps its
    /// newest (highest index).
    pub fn bin_decals(
        &self,
        spheres: &[(Vec3, f32)],
        view: &ClusterView,
        table: usize,
        out: &mut DecalBins,
    ) {
        let cap = crate::MAX_CLUSTER_DECALS as u32;
        out.boxes.clear();
        let (scale, bias) = (self.params[2], self.params[3]);
        for (i, &(c, r)) in spheres.iter().enumerate() {
            if view.frustum.intersects_sphere(c, r.max(1e-3)) {
                let b = sphere_box(c, r, view, self.planes.0.max(1e-4), scale, bias);
                out.boxes.push((i as u32, b));
            }
        }
        out.count.clear();
        out.count.resize(CLUSTERS, 0);
        for (_, b) in &out.boxes {
            for_each_cluster(b, |c| out.count[c] += 1);
        }
        let table = table * CLUSTERS;
        let mut offset = out.cells.len() as u32;
        for (c, n) in out.count.iter_mut().enumerate() {
            out.refs_dropped += n.saturating_sub(cap);
            *n = (*n).min(cap);
            out.cells[table + c] = offset | (*n << 24);
            offset += *n;
        }
        out.cells.resize(offset as usize, 0);
        // Newest first, each written from its cluster's end backwards.
        out.fill.clear();
        out.fill.resize(CLUSTERS, 0);
        let (cells, fill, count) = (&mut out.cells, &mut out.fill, &out.count);
        for (i, b) in out.boxes.iter().rev() {
            for_each_cluster(b, |c| {
                if fill[c] < count[c] {
                    fill[c] += 1;
                    let at = (cells[table + c] & 0x00ff_ffff) + count[c] - fill[c];
                    cells[at as usize] = *i;
                }
            });
        }
    }
}

/// Calls `f` with every cluster index in the box (x0, x1, y0, y1, z0, z1, inclusive).
fn for_each_cluster(b: &[u32; 6], mut f: impl FnMut(usize)) {
    let (gx, gy) = (CLUSTER_GRID[0], CLUSTER_GRID[1]);
    for z in b[4]..=b[5] {
        for y in b[2]..=b[3] {
            let row = (z * gy + y) * gx;
            for x in b[0]..=b[1] {
                f((row + x) as usize);
            }
        }
    }
}

/// Tight bounding sphere for a light's illuminated volume. For spot lights
/// this encloses the spherical cone sector (apex + outer cone + spherical cap)
/// tightly instead of the full omni-directional range sphere.
fn light_bounding_sphere(l: &LightDesc) -> (Vec3, f32) {
    let range = l.range.max(1e-3);
    if let LightKind::Spot {
        direction,
        angle_degrees,
        ..
    } = l.kind
    {
        let dir = direction.normalize_or_zero();
        let angle = angle_degrees.to_radians();
        if dir.length_squared() > 0.5 && angle < std::f32::consts::FRAC_PI_2 {
            let angle = angle.max(0.0);
            let (sin_a, cos_a) = angle.sin_cos();
            if angle <= std::f32::consts::FRAC_PI_4 {
                let r = range / (2.0 * cos_a);
                return (l.position + dir * r, r);
            }
            return (l.position + dir * (range * cos_a), range * sin_a);
        }
    }
    (l.position, range)
}

/// The clusters a sphere (a light's range, a decal's box) can touch.
fn sphere_box(
    center: Vec3,
    radius: f32,
    view: &ClusterView,
    near: f32,
    scale: f32,
    bias: f32,
) -> [u32; 6] {
    let [gx, gy, gz] = CLUSTER_GRID;
    let r = radius.max(1e-3);
    let cam = view.camera;
    // Depth slices from the view depth of the sphere's extent.
    let d = (center - view.position).dot(cam.forward);
    let slice = |depth: f32| {
        let s = if cam.orthographic {
            depth * scale + bias
        } else {
            depth.max(1e-6).log2() * scale + bias
        };
        s.clamp(0.0, (gz - 1) as f32)
    };
    // A hair of margin: the shader's log2 may round the other way.
    let z0 = (slice(d - r) - 0.01).max(0.0) as u32;
    let z1 = ((slice(d + r) + 0.01) as u32).min(gz - 1);
    // The view-space box, clipped to the near plane, projected.
    let c = cam.view.transform_point3(center);
    let zmax = if cam.orthographic {
        c.z + r
    } else {
        (c.z + r).min(-near)
    };
    let zmin = c.z - r;
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    if zmin > zmax {
        return [0, gx - 1, 0, gy - 1, z0, z1];
    }
    for k in 0..8 {
        let p = Vec4::new(
            if k & 1 == 0 { c.x - r } else { c.x + r },
            if k & 2 == 0 { c.y - r } else { c.y + r },
            if k & 4 == 0 { zmin } else { zmax },
            1.0,
        );
        let q = cam.proj * p;
        let ndc = q.truncate() / q.w.max(1e-6);
        lo = lo.min(ndc);
        hi = hi.max(ndc);
    }
    // NDC to clusters, a pixel wider on each side (the TAA jitter).
    let (px, py) = (
        2.0 / view.width.max(1) as f32,
        2.0 / view.height.max(1) as f32,
    );
    let tile = |v: f32, n: u32| ((v * 0.5 + 0.5) * n as f32).clamp(0.0, (n - 1) as f32) as u32;
    let x0 = tile(lo.x - px, gx);
    let x1 = tile(hi.x + px, gx);
    // Pixel rows run down: NDC +y is row 0.
    let y0 = tile(-(hi.y + py), gy);
    let y1 = tile(-(lo.y - py), gy);
    [x0, x1, y0, y1, z0, z1]
}
