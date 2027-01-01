use super::GltfSource;
use crate::cook::texture::Image;
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
pub use og_bake::impostor::{ImpostorBake, trim_stamp};
use og_bake::impostor::{Mips, Tri};
use og_render_data::impostor::CardTrim;

/// Frames per side for a model without and with translucent materials,
/// where `impostorGrid` does not say.
const GRID: u32 = 8;
const FOLIAGE_GRID: u32 = 12;

pub(super) fn resolved(mut b: ImpostorBake, src: &GltfSource) -> ImpostorBake {
    if b.grid == 0 {
        let foliage = src.doc.materials().any(|m| translucency(&m) > 0.0);
        b.grid = if foliage { FOLIAGE_GRID } else { GRID };
    }
    b
}

/// How much light a material lets through to its far side (0..1): glTF
/// `KHR_materials_diffuse_transmission`'s factor, else half of
/// `KHR_materials_transmission`'s, else 0.5 for a double-sided alpha-
/// masked material (a leaf card), else 0.
pub fn translucency(m: &gltf::Material) -> f32 {
    if let Some(f) = diffuse_transmission(m) {
        return f;
    }
    if let Some(f) = m
        .extension_value("KHR_materials_transmission")
        .map(|v| v.get("transmissionFactor").and_then(|f| f.as_f64()))
    {
        return (0.5 * f.unwrap_or(0.0) as f32).clamp(0.0, 1.0);
    }
    if m.alpha_mode() == gltf::material::AlphaMode::Mask && m.double_sided() {
        return 0.5;
    }
    0.0
}

/// glTF `KHR_materials_diffuse_transmission`'s factor (0..1) where the
/// material states one: a thin leaf's translucency, which the cooked
/// material draws with.
pub fn diffuse_transmission(m: &gltf::Material) -> Option<f32> {
    let v = m.extension_value("KHR_materials_diffuse_transmission")?;
    let f = v.get("diffuseTransmissionFactor").and_then(|f| f.as_f64());
    Some((f.unwrap_or(0.0) as f32).clamp(0.0, 1.0))
}

/// A baked impostor: the three atlases and the sphere they cover.
pub struct Baked {
    pub albedo: Image,
    pub normal: Image,
    /// Roughness, translucency, metallic or front depth, and sun visibility.
    pub material: Image,
    pub front_depth: bool,
    pub center: Vec3,
    pub radius: f32,
    /// The card's outline: where any view's frames can draw.
    pub trim: CardTrim,
}

/// The default scene's triangles in the model's space, as the rest pose
/// draws them (hidden nodes and their descendants left out, an instanced
/// node at each of its instances), without leaves that come after flowers.
fn triangles(
    src: &GltfSource,
    instanced: &std::collections::BTreeMap<usize, Vec<Mat4>>,
) -> Vec<Tri> {
    let mut out = Vec::new();
    let Some(scene) = src.doc.default_scene().or_else(|| src.doc.scenes().next()) else {
        return out;
    };
    // A skinned mesh is drawn at its bind pose (model.rs `skin_binds`).
    let binds = super::skin_binds(src);
    let mut stack: Vec<(gltf::Node, Mat4)> = scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
    while let Some((node, parent)) = stack.pop() {
        if node
            .extension_value("KHR_node_visibility")
            .and_then(|v| v.get("visible")?.as_bool())
            == Some(false)
        {
            continue;
        }
        let (t, r, s) = node.transform().decomposed();
        let world = parent
            * Mat4::from_scale_rotation_translation(
                Vec3::from(s),
                Quat::from_array(r),
                Vec3::from(t),
            );
        let at: Vec<Mat4> = match (binds.get(&node.index()), instanced.get(&node.index())) {
            (Some(b), _) => vec![*b],
            (None, Some(i)) => i.iter().map(|m| world * *m).collect(),
            (None, None) => vec![world],
        };
        if let Some(mesh) = node.mesh() {
            for prim in mesh
                .primitives()
                .filter(|p| p.mode() == gltf::mesh::Mode::Triangles)
                .filter(|p| !super::ext::leaf_season(&p.material()).after_flowers)
            {
                let reader = prim.reader(|b| Some(&src.buffers[b.index()].0[..]));
                let Some(pos) = reader
                    .read_positions()
                    .map(|p| p.map(Vec3::from).collect::<Vec<_>>())
                else {
                    continue;
                };
                let normals: Option<Vec<Vec3>> =
                    reader.read_normals().map(|n| n.map(Vec3::from).collect());
                let uvs: Option<Vec<Vec2>> = reader
                    .read_tex_coords(0)
                    .map(|t| t.into_f32().map(Vec2::from).collect());
                let colors: Option<Vec<Vec4>> = reader
                    .read_colors(0)
                    .map(|c| c.into_rgba_f32().map(Vec4::from).collect());
                let index: Vec<u32> = match reader.read_indices() {
                    Some(i) => i.into_u32().collect(),
                    None => (0..pos.len() as u32).collect(),
                };
                let m = prim.material();
                let pbr = m.pbr_metallic_roughness();
                let base = Vec4::from(pbr.base_color_factor());
                let texture = pbr
                    .base_color_texture()
                    .filter(|t| t.tex_coord() == 0)
                    .map(|t| t.texture().source().index());
                let mr_texture = pbr
                    .metallic_roughness_texture()
                    .filter(|t| t.tex_coord() == 0)
                    .map(|t| t.texture().source().index());
                let (roughness, metallic) = (pbr.roughness_factor(), pbr.metallic_factor());
                let translucent = translucency(&m);
                // A card is one picture for every heading: the moss of a
                // stem's shaded side lies evenly round it, as much in all.
                const ROUND: f32 = 0.43;
                let moss = Vec3::from(super::primitive::wood_moss(&prim));
                for xf in &at {
                    let normal_m =
                        Mat4::from_mat3(glam::Mat3::from_mat4(*xf).inverse().transpose());
                    for k in index.as_chunks::<3>().0 {
                        let v = |j: usize| k[j] as usize;
                        if (0..3).any(|j| v(j) >= pos.len()) {
                            continue;
                        }
                        let p = [0, 1, 2].map(|j| xf.transform_point3(pos[v(j)]));
                        let flat = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                        let n = [0, 1, 2].map(|j| {
                            normals
                                .as_ref()
                                .and_then(|n| n.get(v(j)))
                                .map(|n| normal_m.transform_vector3(*n).normalize_or(flat))
                                .unwrap_or(flat)
                        });
                        let uv = [0, 1, 2].map(|j| {
                            uvs.as_ref()
                                .and_then(|u| u.get(v(j)))
                                .copied()
                                .unwrap_or_default()
                        });
                        let color = [0, 1, 2].map(|j| {
                            colors.as_ref().and_then(|c| c.get(v(j))).copied().map_or(
                                Vec4::ONE,
                                |c| match moss {
                                    Vec3::ZERO => c,
                                    _ => c.truncate().lerp(moss, ROUND * c.w).extend(1.0),
                                },
                            )
                        });
                        out.push(Tri {
                            p,
                            n,
                            uv,
                            color,
                            base,
                            texture,
                            alpha_cutoff: match m.alpha_mode() {
                                gltf::material::AlphaMode::Mask => {
                                    Some(m.alpha_cutoff().unwrap_or(0.5))
                                }
                                gltf::material::AlphaMode::Opaque => Some(0.0),
                                gltf::material::AlphaMode::Blend => None,
                            },
                            roughness,
                            metallic,
                            mr_texture,
                            translucency: translucent,
                        });
                    }
                }
            }
        }
        for c in node.children() {
            stack.push((c, world));
        }
    }
    out
}

/// Bakes the impostor of `src`'s default scene into the sphere about its
/// bounds `(min, max)`.
pub fn bake(
    src: &GltfSource,
    instanced: &std::collections::BTreeMap<usize, Vec<Mat4>>,
    (min, max): (Vec3, Vec3),
    b: ImpostorBake,
) -> Result<Baked, String> {
    let b = resolved(b, src);
    if b.columns() * b.frame > 4096 {
        return Err(format!(
            "an impostor of {} × {} frames of {} px makes an atlas {} pixels wide, past 4096: lower impostorSize or impostorGrid{}",
            b.columns(),
            b.grid,
            b.frame,
            b.columns() * b.frame,
            if b.below {
                " (impostorBelow doubles the frames across)"
            } else {
                ""
            }
        ));
    }
    let center = (min + max) * 0.5;
    let radius = ((max - min) * 0.5).length().max(1e-3);
    let tris = triangles(src, instanced);
    // The textures, decoded once with their mips: base colours sRGB,
    // metallic-roughness linear.
    let mut images: std::collections::BTreeMap<(usize, bool), Mips> =
        std::collections::BTreeMap::new();
    for t in &tris {
        for (index, srgb) in [(t.texture, true), (t.mr_texture, false)] {
            if let Some(i) = index
                && !images.contains_key(&(i, srgb))
                && let Some(bytes) = src.images.get(i)
            {
                let img = crate::cook::texture::decode(bytes)?;
                images.insert((i, srgb), Mips::new(img.width, img.height, &img.rgba, srgb));
            }
        }
    }
    let ([albedo, normal, mut material], trim) = og_bake::impostor::bake(
        &tris,
        &images,
        center,
        radius,
        b,
        crate::cook::texture::impostor_threads(),
    );
    let front_depth =
        tris.iter().all(|t| t.metallic == 0.0) && tris.iter().any(|t| t.translucency > 0.0);
    if front_depth {
        bake_front(&albedo, &normal, &mut material, b);
    }
    let image = |rgba| Image {
        width: b.columns() * b.frame,
        height: b.grid * b.frame,
        rgba,
    };
    Ok(Baked {
        albedo: image(albedo),
        normal: image(normal),
        material: image(material),
        front_depth,
        center,
        radius,
        trim,
    })
}

/// One front per sliding gather footprint, addressed by its top-left
/// texel. Never include dilated depths or a neighbouring view's texels.
fn bake_front(albedo: &[u8], normal: &[u8], material: &mut [u8], b: ImpostorBake) {
    let frame = b.frame as usize;
    let width = b.columns() as usize * frame;
    for (i, m) in material.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let dx = usize::from(i % frame != frame - 1);
        let dy = width * usize::from(i / width % frame != frame - 1);
        m[2] = [i, i + dx, i + dy, i + dx + dy]
            .into_iter()
            .filter(|j| albedo[4 * j + 3] >= 128)
            .map(|j| normal[4 * j + 3])
            .max()
            .unwrap_or(0);
    }
}

#[test]
fn front_depth_ignores_dilation_and_other_views() {
    let b = ImpostorBake {
        grid: 2,
        frame: 2,
        below: false,
    };
    let mut albedo = [0; 64];
    let mut normal = [0; 64];
    let mut material = [17; 64];
    for (i, coverage, depth) in [
        (0, 127, 255),
        (1, 128, 50),
        (4, 255, 90),
        (2, 255, 200),
        (8, 255, 220),
    ] {
        albedo[i * 4 + 3] = coverage;
        normal[i * 4 + 3] = depth;
    }
    bake_front(&albedo, &normal, &mut material, b);
    assert_eq!(&material[..8], &[17, 17, 90, 17, 17, 17, 50, 17]);
    assert_eq!(material[4 * 4 + 2], 90);
    assert_eq!(material[5 * 4 + 2], 0);
}
