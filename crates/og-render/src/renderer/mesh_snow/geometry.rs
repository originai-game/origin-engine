//! Coarse meshes get subdivided caps with skirts. Dense meshes keep their
//! shared vertices and fade to the underlying material at the budget edge.

use super::*;

pub(super) type Point = [[f32; 4]; 3];
const RADIUS: f32 = 24.0;
pub(super) const MAX_POINTS: usize = 65536;

#[derive(Default)]
pub(super) struct Shell {
    pub points: Vec<Point>,
    pub indices: Vec<u32>,
    pub casting: u32,
}

impl Shell {
    pub fn build(&mut self, scene: &RenderScene, eye: Vec3, meshes: &[GpuMesh]) {
        self.points.clear();
        self.indices.clear();
        self.casting = 0;
        let objects = &scene.objects;
        let history = objects.previous_transforms.len() == objects.instances.len();
        // One prefix for the shadow draws; a non-caster still receives snow.
        for cast in [true, false] {
            // Reserve the supporting surfaces before detailed props. The
            // latter use their full-resolution topology, independent of LOD.
            let mut candidates = Vec::new();
            for (k, instance) in objects.instances.iter().enumerate() {
                if instance.cast_shadows != cast
                    || !instance.receive_shadows
                    || instance.fx.reveal < 1.0
                    || instance.fx.sightlines != 0
                    || instance.sway != 0.0
                    || objects.instance_layers.get(k).copied().unwrap_or(1)
                        & scene.frame.camera_layers
                        == 0
                    || scene
                        .mesh_surfaces
                        .get(instance.mesh.index())
                        .is_some_and(Option::is_some)
                    || scene.mesh_foliage(instance.mesh).is_some()
                    || scene.material_shader(instance.material).is_some()
                {
                    continue;
                }
                let Some(m) = scene.standard_material(instance.material) else {
                    continue;
                };
                if m.unlit != 0
                    || m.is_transparent()
                    || m.transmission > 0.0
                    || m.alphaTest > 0.0
                    || m.wireframe != 0
                    || m.weathering <= 0.0
                    || m.side != 0
                {
                    continue;
                }
                let model = instance.transform;
                let clustered = scene.meshlet_drawable(instance.mesh, instance.material);
                let mut distance = 0.0;
                if let Some((centre, half)) =
                    meshes.get(instance.mesh.index()).and_then(|m| m.bounds)
                {
                    let centre = model.transform_point3(centre);
                    let span = glam::Mat3::from_mat4(model).abs() * half;
                    distance = eye
                        .clamp(centre - span, centre + span)
                        .distance_squared(eye);
                    if distance >= RADIUS * RADIUS {
                        continue;
                    }
                }
                candidates.push((clustered, distance, k, m));
            }
            candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
            for (clustered, distance, k, m) in candidates {
                let instance = &objects.instances[k];
                let Some(mesh) = scene.mesh(instance.mesh) else {
                    continue;
                };
                let model = instance.transform;
                let before = if history {
                    objects.previous_transforms[k]
                } else {
                    model
                };
                if clustered {
                    let fade = (8.0 - distance.sqrt()).clamp(0.0, 1.0);
                    if fade > 0.0
                        && let Some((centre, half)) = meshes[instance.mesh.index()].bounds
                    {
                        let span = glam::Mat3::from_mat4(model).abs() * half;
                        let size = span.x.max(span.z) * 2.0;
                        if size > 0.15 && size < 8.0 && model.determinant() != 0.0 {
                            let start = model.transform_point3(centre) - span;
                            self.crown(
                                mesh,
                                model,
                                before,
                                start,
                                size,
                                m.weathering.clamp(0.0, 1.0) * fade,
                            );
                            if cast {
                                self.casting = self.indices.len() as u32;
                            }
                        }
                    }
                    continue;
                }
                let sign = model.determinant().signum();
                let [x, y, z] = [model.x_axis, model.y_axis, model.z_axis].map(|v| v.truncate());
                let cofactor = glam::Mat3::from_cols(y.cross(z), z.cross(x), x.cross(y));
                if mesh.indices.len() > MAX_POINTS {
                    // A single landscape must leave room for nearby props.
                    // Select by distance rather than index order, and reuse
                    // the mesh's connectivity: no interior walls per facet.
                    let limit = (MAX_POINTS - self.points.len()).min(MAX_POINTS / 2);
                    if limit == 0 {
                        continue;
                    }
                    let mut near = Vec::new();
                    for (i, v) in mesh.vertices.iter().enumerate() {
                        let p = model.transform_point3(Vec3::from(v.position));
                        let d = p.distance_squared(eye);
                        if d < RADIUS * RADIUS {
                            near.push((d, i));
                        }
                    }
                    let mut radius = RADIUS;
                    if near.len() > limit {
                        radius = near
                            .select_nth_unstable_by(limit, |a, b| a.0.total_cmp(&b.0))
                            .1
                            .0
                            .sqrt();
                        near.truncate(limit);
                    }
                    let mut remap = vec![u32::MAX; mesh.vertices.len()];
                    for (d, i) in near {
                        let v = mesh.vertices[i];
                        let local = Vec3::from(v.position);
                        let p = model.transform_point3(local);
                        let n = (cofactor * Vec3::from(v.normal) * sign).normalize_or_zero();
                        let fade = ((radius - d.sqrt()) / (radius * 0.2).max(0.1)).clamp(0.0, 1.0);
                        remap[i] = self.points.len() as u32;
                        self.points.push([
                            p.extend(m.weathering.clamp(0.0, 1.0)).to_array(),
                            n.extend(fade).to_array(),
                            before.transform_point3(local).extend(1.0).to_array(),
                        ]);
                    }
                    for tri in mesh.indices.as_chunks::<3>().0 {
                        let ids = tri.map(|i| remap.get(i as usize).copied().unwrap_or(u32::MAX));
                        if !ids.contains(&u32::MAX)
                            && self.indices.len() + 3 <= self.points.len() * 6
                        {
                            self.indices.extend(ids);
                        }
                    }
                    if cast {
                        self.casting = self.indices.len() as u32;
                    }
                    continue;
                }
                for tri in mesh.indices.as_chunks::<3>().0 {
                    if self.points.len() + 660 > MAX_POINTS {
                        return;
                    }
                    if tri.iter().any(|&i| i as usize >= mesh.vertices.len()) {
                        continue;
                    }
                    let vertices = tri.map(|i| mesh.vertices[i as usize]);
                    let local = vertices.map(|v| Vec3::from(v.position));
                    let p = local.map(|x| model.transform_point3(x));
                    let [a, b, c] = p;
                    let face = (b - a).cross(c - a).normalize_or_zero() * sign;
                    if face.y < 0.15
                        || eye
                            .clamp(a.min(b).min(c), a.max(b).max(c))
                            .distance_squared(eye)
                            >= RADIUS * RADIUS
                    {
                        continue;
                    }
                    let n = vertices.map(|v| {
                        if m.flatShading != 0 {
                            face
                        } else {
                            (cofactor * Vec3::from(v.normal) * sign).normalize_or(face)
                        }
                    });
                    let prev = local.map(|x| before.transform_point3(x));
                    self.cap(p, n, prev, eye, m.weathering.clamp(0.0, 1.0));
                    if cast {
                        self.casting = self.indices.len() as u32;
                    }
                }
            }
        }
    }

    // A chipped mesh can have several normals at the same point. Raising
    // each face separately tears it apart. Rasterise its upper envelope
    // once, tapering to the untouched surface at cliffs and holes.
    fn crown(
        &mut self,
        mesh: &MeshData,
        model: glam::Mat4,
        before: glam::Mat4,
        start: Vec3,
        size: f32,
        amount: f32,
    ) {
        use glam::{Vec2, Vec3Swizzles};
        let side = (size / 0.016).ceil().min(64.0) as usize + 1;
        if self.points.len() + side * side > MAX_POINTS {
            return;
        }
        let step = size / (side - 1) as f32;
        let mut heights = vec![f32::NEG_INFINITY; side * side];
        for tri in mesh.indices.as_chunks::<3>().0 {
            if tri.iter().any(|&i| i as usize >= mesh.vertices.len()) {
                continue;
            }
            let [a, b, c] = tri
                .map(|i| model.transform_point3(mesh.vertices[i as usize].position.into()) - start);
            let [u, v] = [(b - a).xz(), (c - a).xz()];
            let det = u.perp_dot(v);
            if det.abs() < 1e-10 {
                continue;
            }
            let lo = (a.min(b).min(c).xz() / step).ceil().as_uvec2();
            let hi = (a.max(b).max(c).xz() / step)
                .as_uvec2()
                .min(glam::UVec2::splat(side as u32 - 1));
            for z in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let q = Vec2::new(x as f32, z as f32) * step - a.xz();
                    let s = q.perp_dot(v) / det;
                    let t = u.perp_dot(q) / det;
                    if s >= 0.0 && t >= 0.0 && s + t <= 1.0 {
                        let h = &mut heights[z as usize * side + x as usize];
                        *h = h.max(a.y + s * (b.y - a.y) + t * (c.y - a.y));
                    }
                }
            }
        }
        // Limit the slope of the snow itself, not of the stone. Each
        // relaxation propagates the rim one cell inward; holes stay bare.
        let mut top = heights.iter().map(|h| h + 0.1).collect::<Vec<_>>();
        for (i, &h) in heights.iter().enumerate() {
            let (x, z) = (i % side, i / side);
            if x == 0
                || z == 0
                || x + 1 == side
                || z + 1 == side
                || [i - 1, i + 1, i - side, i + side]
                    .iter()
                    .any(|&j| (h - heights[j]).abs() >= step * 2.0)
            {
                top[i] = h;
            }
        }
        for _ in 0..(0.1 / step).ceil() as usize {
            for i in side..top.len() - side {
                if heights[i].is_finite() && top[i] > heights[i] {
                    let low = top[i - 1]
                        .min(top[i + 1])
                        .min(top[i - side])
                        .min(top[i + side]);
                    top[i] = top[i].min(low + step).max(heights[i]);
                }
            }
        }
        // Round the ridges where opposing ramps meet. Only lower peaks:
        // neither the fixed rim nor a hole may gain snow from its neighbours.
        let mut rounded = top.clone();
        for _ in 0..(0.035 / step).ceil() as usize {
            for i in side..top.len() - side {
                if top[i] > heights[i] {
                    let around = top[i - 1] + top[i + 1] + top[i - side] + top[i + side];
                    rounded[i] = (top[i] * 0.5 + around * 0.125).clamp(heights[i], top[i]);
                } else {
                    rounded[i] = top[i];
                }
            }
            std::mem::swap(&mut top, &mut rounded);
        }
        let prev = before * model.inverse();
        let mut ids = vec![u32::MAX; heights.len()];
        for (i, &h) in heights.iter().enumerate() {
            if !h.is_finite() {
                continue;
            }
            let (x, z) = (i % side, i / side);
            let p = start + Vec3::new(x as f32 * step, h, z as f32 * step);
            let mut n = Vec3::Y;
            let taper = ((top[i] - h) / 0.1).clamp(0.0, 1.0);
            if taper > 0.0 {
                n = Vec3::new(
                    top[i - 1] - top[i + 1],
                    2.0 * step,
                    top[i - side] - top[i + side],
                )
                .normalize();
            }
            ids[i] = self.points.len() as u32;
            self.points.push([
                p.extend(amount).to_array(),
                n.extend(taper).to_array(),
                prev.transform_point3(p).extend(2.0).to_array(),
            ]);
            if x > 0 && z > 0 {
                for face in [[i - side - 1, i - 1, i], [i - side - 1, i, i - side]] {
                    if face.iter().all(|&j| (heights[j] - h).abs() < step * 2.0) {
                        self.indices.extend(face.map(|j| ids[j]));
                    }
                }
            }
        }
    }

    fn cap(&mut self, p: [Vec3; 3], normals: [Vec3; 3], prev: [Vec3; 3], eye: Vec3, amount: f32) {
        let [a, b, c] = p;
        let length = a.distance(b).max(a.distance(c)).max(b.distance(c));
        let steps = (length / 0.1).ceil().clamp(1.0, 32.0) as u32;
        let start = self.points.len() as u32;
        // Row lengths steps+1, steps, ..., 1.
        let at = |i: u32, j: u32| start + i * (2 * steps + 3 - i) / 2 + j;
        for i in 0..=steps {
            for j in 0..=steps - i {
                let blend = |[x, y, z]: [Vec3; 3]| {
                    (x * (steps - i - j) as f32 + y * i as f32 + z * j as f32) / steps as f32
                };
                let world = blend(p);
                let fade = ((RADIUS - world.distance(eye)) / 5.0).clamp(0.0, 1.0);
                self.points.push([
                    world.extend(amount).to_array(),
                    blend(normals).normalize_or(Vec3::Y).extend(fade).to_array(),
                    blend(prev).extend(1.0).to_array(),
                ]);
                if i + j < steps {
                    self.indices.extend([at(i, j), at(i + 1, j), at(i, j + 1)]);
                    if i + j + 1 < steps {
                        self.indices
                            .extend([at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)]);
                    }
                }
            }
        }
        let rim = self.points.len() as u32;
        let top = |k: u32| match k / steps {
            0 => at(k, 0),
            1 => at(2 * steps - k, k - steps),
            _ => at(0, 3 * steps - k),
        };
        for k in 0..3 * steps {
            let next = (k + 1) % (3 * steps);
            let mut foot = self.points[top(k) as usize];
            // Tuck the skirt into its own triangle. On stacked meshes a
            // vertical skirt would fight the next object's coplanar wall.
            for (row, triangle) in [(0, p), (2, prev)] {
                let centre = triangle.into_iter().sum::<Vec3>() / 3.0;
                let v = Vec3::from_slice(&foot[row]);
                let inset = (centre - v).clamp_length_max(0.001);
                foot[row][0] += inset.x;
                foot[row][2] += inset.z;
            }
            foot[0][3] = 0.0;
            foot[2][3] = 0.0;
            self.points.push(foot);
            self.indices
                .extend([top(k), rim + k, rim + next, top(k), rim + next, top(next)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crown_keeps_only_the_top_surface_and_tapers_at_the_rim() {
        let mut mesh = MeshData {
            vertices: Vec::new(),
            indices: Vec::new(),
        };
        for y in [0.3, 0.0] {
            let i = mesh.vertices.len() as u32;
            for [x, z] in [[0., 0.], [0., 0.5], [0.5, 0.5], [0.5, 0.]] {
                mesh.vertices.push(crate::Vertex {
                    position: [x, y, z],
                    ..Default::default()
                });
            }
            mesh.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        }
        let mut shell = Shell::default();
        shell.crown(
            &mesh,
            glam::Mat4::IDENTITY,
            glam::Mat4::from_translation(Vec3::X),
            Vec3::ZERO,
            0.5,
            1.0,
        );
        assert_eq!(shell.points.len(), 33 * 33);
        assert_eq!(shell.indices.len(), 32 * 32 * 6);
        for [p, n, prev] in shell.points {
            assert_eq!(p[1], 0.3);
            assert_eq!(prev[0], p[0] + 1.0);
            if p[0] == 0.0 || p[2] == 0.5 {
                assert_eq!(n[3], 0.0);
            }
            if p[0] == 0.25 && p[2] == 0.25 {
                assert!(n[3] > 0.99);
            }
        }
    }

    #[test]
    fn caps_close_all_three_edges_at_every_subdivision() {
        for steps in 1..=32 {
            let p = [Vec3::ZERO, Vec3::Z, Vec3::X]
                .map(|x| x * (steps as f32 - 0.5) * 0.1 / std::f32::consts::SQRT_2);
            let mut shell = Shell::default();
            shell.cap(p, [Vec3::Y; 3], p, Vec3::ZERO, 1.0);
            assert_eq!(shell.indices.len(), 3 * (steps * steps + 6 * steps));
            let mut edges = std::collections::BTreeMap::new();
            for &[a, b, c] in shell.indices.as_chunks::<3>().0 {
                for (i, j) in [(a, b), (b, c), (c, a)] {
                    *edges.entry((i.min(j), i.max(j))).or_insert(0) += 1;
                }
            }
            let mut open = 0;
            for ((i, j), count) in edges {
                if count == 1 {
                    open += 1;
                    for k in [i, j] {
                        assert_eq!(shell.points[k as usize][0][3], 0.0);
                    }
                } else {
                    assert_eq!(count, 2);
                }
            }
            assert_eq!(open, 3 * steps);
        }
    }
}
