use super::*;

/// A model's default scene as the transfer reads it, in the model's space.
pub(super) struct Flat {
    pub(super) meshes: Vec<Mesh>,
    /// Per glTF material, then the default one; a map is a glTF image.
    pub(super) surfaces: Vec<Surface>,
    pub(super) triangles: usize,
}

pub(super) fn flatten(g: &GltfSource) -> Result<Flat, String> {
    let scene = g
        .doc
        .default_scene()
        .or_else(|| g.doc.scenes().next())
        .ok_or("the model has no scene")?;
    let image = |t: gltf::texture::Texture| t.source().index();
    // `KHR_texture_transform` on one of a material's maps (`texture`, its
    // JSON path under the material), as a matrix of uvs.
    let uv_of = |material: usize, texture: &str| -> Mat3 {
        let Some(t) = g.json.pointer(&format!(
            "/materials/{material}/{texture}/extensions/KHR_texture_transform"
        )) else {
            return Mat3::IDENTITY;
        };
        let pair = |key: &str, d: f32| {
            let lane = |i: usize| {
                t.get(key)
                    .and_then(|v| v.get(i))
                    .and_then(|v| v.as_f64())
                    .map_or(d, |x| x as f32)
            };
            Vec2::new(lane(0), lane(1))
        };
        let [r0, r1] = og_render_data::UvTransform {
            offset: pair("offset", 0.0),
            scale: pair("scale", 1.0),
            rotation: t.get("rotation").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
        }
        .matrix();
        Mat3::from_cols(
            Vec3::new(r0[0], r1[0], 0.0),
            Vec3::new(r0[1], r1[1], 0.0),
            Vec3::new(r0[2], r1[2], 1.0),
        )
    };
    // The base colour's transform is applied to the uvs read through it;
    // the normal map's is then its own after that one's inverse.
    let base_uv = |material: usize| uv_of(material, "pbrMetallicRoughness/baseColorTexture");
    let mut surfaces: Vec<Surface> = g
        .doc
        .materials()
        .enumerate()
        .map(|(i, m)| {
            let pbr = m.pbr_metallic_roughness();
            let b = pbr.base_color_factor();
            let e = Vec3::from(m.emissive_factor()) * m.emissive_strength().unwrap_or(1.0);
            let base = base_uv(i);
            let mut uv_transforms = [Mat3::IDENTITY; 5];
            if base.determinant().abs() > 1e-12 {
                uv_transforms[2] = uv_of(i, "normalTexture") * base.inverse();
            }
            Surface {
                base_color: Vec3::new(b[0], b[1], b[2]),
                base_map: pbr.base_color_texture().map(|t| image(t.texture())),
                roughness: pbr.roughness_factor(),
                metallic: pbr.metallic_factor(),
                metallic_roughness_map: pbr
                    .metallic_roughness_texture()
                    .map(|t| image(t.texture())),
                emissive: e,
                emissive_map: m.emissive_texture().map(|t| image(t.texture())),
                normal_map: m.normal_texture().map(|t| image(t.texture())),
                normal_scale: m.normal_texture().map_or(1.0, |t| t.scale()),
                uv_transforms,
                ..Default::default()
            }
        })
        .collect();
    // glTF's default material, as the model cook draws it.
    let default = surfaces.len();
    surfaces.push(Surface {
        base_color: Vec3::splat(0.8),
        roughness: 0.6,
        ..Default::default()
    });
    let mut out = Flat {
        meshes: Vec::new(),
        surfaces,
        triangles: 0,
    };
    let mut stack: Vec<(gltf::Node, Mat4)> = scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
    while let Some((node, parent)) = stack.pop() {
        // A node hidden at rest is not drawn, nor what hangs under it.
        if node
            .extension_value("KHR_node_visibility")
            .and_then(|v| v.get("visible")?.as_bool())
            == Some(false)
        {
            continue;
        }
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        stack.extend(node.children().map(|c| (c, world)));
        let Some(mesh) = node.mesh() else { continue };
        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let reader = prim.reader(|b| Some(&g.buffers[b.index()].0[..]));
            let Some(positions) = reader.read_positions() else {
                continue;
            };
            let positions: Vec<Vec3> = positions.map(Vec3::from).collect();
            let surface = prim.material().index().unwrap_or(default);
            let uv = prim.material().index().map(base_uv);
            let uvs: Vec<Vec2> = reader
                .read_tex_coords(0)
                .map(|t| {
                    t.into_f32()
                        .map(|t| {
                            let t = Vec2::from(t);
                            uv.map_or(t, |m| (m * t.extend(1.0)).truncate())
                        })
                        .collect()
                })
                .unwrap_or_default();
            let colors: Vec<Vec3> = reader
                .read_colors(0)
                .map(|c| c.into_rgb_f32().map(Vec3::from).collect())
                .unwrap_or_default();
            let normals: Vec<Vec3> = reader
                .read_normals()
                .map(|n| n.map(Vec3::from).collect())
                .unwrap_or_default();
            let tangents: Vec<Vec4> = reader
                .read_tangents()
                .map(|t| t.map(Vec4::from).collect())
                .unwrap_or_default();
            let read: Vec<u32> = reader
                .read_indices()
                .map(|i| i.into_u32().collect())
                .unwrap_or_else(|| (0..positions.len() as u32).collect());
            let mut indices = Vec::with_capacity(read.len());
            for t in read.as_chunks::<3>().0 {
                if t.iter().any(|&i| i as usize >= positions.len()) {
                    return Err(format!(
                        "mesh '{}': an index is past its vertices",
                        mesh.name().unwrap_or("")
                    ));
                }
                indices.push(*t);
            }
            let count = positions.len();
            let local = Mesh {
                positions,
                normals: if normals.len() == count {
                    normals
                } else {
                    Vec::new()
                },
                tangents: if tangents.len() == count {
                    tangents
                } else {
                    Vec::new()
                },
                uvs: if uvs.len() == count { uvs } else { Vec::new() },
                colors: if colors.len() == count {
                    colors
                } else {
                    Vec::new()
                },
                indices: indices.into_iter().flatten().collect(),
                material: surface,
                lightmapped: false,
                ..Default::default()
            };
            out.triangles += local.indices.len() / 3;
            out.meshes.push(placed(&local, world));
        }
    }
    Ok(out)
}

/// `mesh` placed by `m`: its positions moved, its normals and tangents
/// turned (a normal by the inverse transpose, as the renderer turns it),
/// and under a mirroring `m` its triangles' winding and its tangents'
/// handedness reversed, so it faces and is mapped as before.
pub(super) fn placed(mesh: &Mesh, m: Mat4) -> Mesh {
    let mirrored = m.determinant() < 0.0;
    let linear = Mat3::from_mat4(m);
    let normal = linear.inverse().transpose();
    let mut indices = mesh.indices.clone();
    if mirrored {
        for t in indices.as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
    }
    Mesh {
        positions: mesh
            .positions
            .iter()
            .map(|&p| m.transform_point3(p))
            .collect(),
        normals: mesh
            .normals
            .iter()
            .map(|&n| (normal * n).normalize_or_zero())
            .collect(),
        tangents: mesh
            .tangents
            .iter()
            .map(|t| {
                (linear * t.truncate())
                    .normalize_or_zero()
                    .extend(if mirrored { -t.w } else { t.w })
            })
            .collect(),
        indices,
        ..mesh.clone()
    }
}

/// The part of each vertex of a mesh of `count` vertices: the least
/// vertex joined to it by `indices`' triangles.
fn parts(count: usize, indices: &[u32]) -> Vec<u32> {
    let mut part: Vec<u32> = (0..count as u32).collect();
    fn find(part: &mut [u32], mut v: u32) -> u32 {
        while part[v as usize] != v {
            part[v as usize] = part[part[v as usize] as usize];
            v = part[v as usize];
        }
        v
    }
    for t in indices.as_chunks::<3>().0 {
        let mut a = find(&mut part, t[0]);
        for &v in &t[1..] {
            let b = find(&mut part, v);
            part[a.max(b) as usize] = a.min(b);
            a = a.min(b);
        }
    }
    for v in 0..count as u32 {
        part[v as usize] = find(&mut part, v);
    }
    part
}

/// A part is large, and what smaller ones may lie flush on, from this
/// many times the distance across.
const LARGE: f32 = 16.0;

/// `full` without its parts that lie flush on a large one: smaller than
/// [`LARGE`] × `within` across, with every vertex and every triangle's
/// centre within `within` of the large parts' surface.
pub(super) fn without_flush(pos: &[[f32; 3]], full: &[u32], within: f32) -> Vec<u32> {
    let part = parts(pos.len(), full);
    let mut lo = vec![Vec3::splat(f32::MAX); pos.len()];
    let mut hi = vec![Vec3::splat(f32::MIN); pos.len()];
    for &i in full {
        let r = part[i as usize] as usize;
        lo[r] = lo[r].min(Vec3::from(pos[i as usize]));
        hi[r] = hi[r].max(Vec3::from(pos[i as usize]));
    }
    let large = |v: u32| {
        let r = part[v as usize] as usize;
        (hi[r] - lo[r]).length() >= LARGE * within
    };
    let tris = full.as_chunks::<3>().0;
    let corners = |t: &[u32; 3]| t.map(|i| Vec3::from(pos[i as usize]));
    let on: Vec<[Vec3; 3]> = tris.iter().filter(|t| large(t[0])).map(corners).collect();
    if on.is_empty() || on.len() == tris.len() {
        return full.to_vec();
    }
    let bvh = og_bake::bvh::Bvh::new(on);
    let near = |p: Vec3| bvh.nearest(p, within).is_some_and(|h| h.distance <= within);
    // Per part, whether a point of it stands off the large ones.
    let mut off = vec![false; pos.len()];
    for t in tris {
        let r = part[t[0] as usize] as usize;
        if off[r] || large(t[0]) {
            continue;
        }
        let [a, b, c] = corners(t);
        off[r] = ![a, b, c, (a + b + c) / 3.0].into_iter().all(near);
    }
    tris.iter()
        .filter(|t| large(t[0]) || off[part[t[0] as usize] as usize])
        .flatten()
        .copied()
        .collect()
}

/// How far the simplification moved the surface: the farthest a vertex of
/// `full` it removed stands off `kept`'s triangles. A part removed whole
/// (pruned: no vertex of it is kept) counts for no more than its own size,
/// since what it leaves is its absence, not a surface standing where the
/// nearest other part is.
pub(super) fn removed_error(pos: &[[f32; 3]], full: &[u32], kept: &[u32]) -> f32 {
    let part = parts(pos.len(), full);
    let mut is_kept = vec![false; pos.len()];
    for &i in kept {
        is_kept[i as usize] = true;
    }
    let mut part_kept = vec![false; pos.len()];
    let mut part_lo = vec![Vec3::splat(f32::MAX); pos.len()];
    let mut part_hi = vec![Vec3::splat(f32::MIN); pos.len()];
    let mut used = vec![false; pos.len()];
    for &i in full {
        used[i as usize] = true;
    }
    for v in 0..pos.len() as u32 {
        if !used[v as usize] {
            continue;
        }
        let r = part[v as usize] as usize;
        part_kept[r] |= is_kept[v as usize];
        part_lo[r] = part_lo[r].min(Vec3::from(pos[v as usize]));
        part_hi[r] = part_hi[r].max(Vec3::from(pos[v as usize]));
    }
    let bvh = og_bake::bvh::Bvh::new(
        kept.as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| Vec3::from(pos[i as usize])))
            .collect(),
    );
    let mut worst = 0.0f32;
    for v in 0..pos.len() as u32 {
        if !used[v as usize] || is_kept[v as usize] {
            continue;
        }
        let r = part[v as usize] as usize;
        let limit = if part_kept[r] {
            f32::INFINITY
        } else {
            (part_hi[r] - part_lo[r]).length()
        };
        if limit <= worst {
            continue;
        }
        let d = bvh
            .nearest(Vec3::from(pos[v as usize]), limit)
            .map_or(limit, |h| h.distance);
        worst = worst.max(d.min(limit));
    }
    if worst.is_finite() { worst } else { 0.0 }
}

/// The vertices `indices` use, each with the normal of the faces about it
/// that turn less than the crease angle from the corner's own (by area):
/// a vertex on a crease is one vertex per side.
pub(super) fn creased(pos: &[[f32; 3]], indices: &[u32]) -> (Vec<Vec3>, Vec<Vec3>, Vec<u32>) {
    let tris = indices.as_chunks::<3>().0;
    // Each face's normal, its length twice its area.
    let faces: Vec<Vec3> = tris
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| Vec3::from(pos[i as usize]));
            (b - a).cross(c - a)
        })
        .collect();
    let mut first = vec![0u32; pos.len() + 1];
    for t in tris {
        for &v in t {
            first[v as usize + 1] += 1;
        }
    }
    for i in 0..pos.len() {
        first[i + 1] += first[i];
    }
    let mut about = vec![0u32; indices.len()];
    let mut fill = first.clone();
    for (f, t) in tris.iter().enumerate() {
        for &v in t {
            about[fill[v as usize] as usize] = f as u32;
            fill[v as usize] += 1;
        }
    }
    let mut made: std::collections::HashMap<(u32, [i16; 3]), u32> =
        std::collections::HashMap::new();
    let (mut positions, mut normals) = (Vec::new(), Vec::new());
    let mut out = Vec::with_capacity(indices.len());
    for (f, t) in tris.iter().enumerate() {
        let own = faces[f].normalize_or(Vec3::Y);
        for &v in t {
            let mut sum = Vec3::ZERO;
            for &g in &about[first[v as usize] as usize..first[v as usize + 1] as usize] {
                let n = faces[g as usize];
                if n.normalize_or(own).dot(own) >= CREASE_COS {
                    sum += n;
                }
            }
            let normal = sum.normalize_or(own);
            let key = (v, normal.to_array().map(|x| (x * 32767.0) as i16));
            let at = *made.entry(key).or_insert_with(|| {
                positions.push(Vec3::from(pos[v as usize]));
                normals.push(normal);
                positions.len() as u32 - 1
            });
            out.push(at);
        }
    }
    (positions, normals, out)
}
