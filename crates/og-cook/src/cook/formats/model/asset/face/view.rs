//! Orthographic texture transfer and inspection of the *exported* accessors.
use super::*;
use glam::Vec2;

pub(super) struct View {
    pub image: RgbaImage,
    z: Vec<f32>,
    owner: Vec<usize>,
    normals: Vec<Vec3>,
}
impl View {
    // The long triangles across the cut bias the geometric normals, especially
    // at the jaw. Match the original shading on both sides of the join.
    pub fn cheeks(&self, patch: &mut graft::Patch, marks: Marks) {
        let width = (marks[6].x - marks[2].x).abs();
        for part in &mut patch.parts {
            if !matches!(part.name, "outer" | "face") {
                continue;
            }
            for (p, n) in part.mesh.positions.iter().zip(&mut part.mesh.normals) {
                let p = Vec3::from(*p).as_dvec3();
                let d = (p.truncate() - marks[8]) / width;
                let blend = ((d.x.abs() - 0.39) / 0.26).clamp(0., 1.)
                    * ((0.43 - d.y) / 0.22).clamp(0., 1.)
                    * ((d.y + 1.32) / 0.25).clamp(0., 1.);
                if blend == 0. || (self.depth(p) - p.z).abs() > 0.012 {
                    continue;
                }
                let [x, y] = graft::uv(p).map(|v| (v * 768.).clamp(0., 767.) as usize);
                let src = self.normals[y * 768 + x];
                if src.z > 0. && n[2] > 0. {
                    *n = Vec3::from(*n)
                        .lerp(src, blend as f32)
                        .normalize_or_zero()
                        .to_array();
                }
            }
        }
    }

    pub fn depth(&self, p: DVec3) -> f64 {
        let [x, y] = graft::uv(p).map(|v| (v * 768.).clamp(0., 767.) as usize);
        f64::from(self.z[y * 768 + x])
    }
}
struct Piece {
    p: Vec<Vec3>,
    normals: Option<Vec<Vec3>>,
    uv: Vec<Vec2>,
    t: Vec<[u32; 3]>,
    tex: RgbaImage,
    base: Vec3,
    material: usize,
}

fn read(src: &GltfSource, h: &Head, only_face: bool) -> Result<Vec<Piece>, String> {
    let mut pieces = vec![];
    for mesh in src.doc.meshes() {
        for prim in mesh.primitives() {
            if only_face && (mesh.index() != h.mesh || prim.index() != h.primitive) {
                continue;
            }
            let r = prim.reader(|b| Some(&src.buffers[b.index()].0));
            let p: Vec<_> = r
                .read_positions()
                .ok_or("missing positions")?
                .map(|v| ((Vec3::from(v).as_dvec3() - h.origin) / h.scale).as_vec3())
                .collect();
            let uv: Vec<_> = r.read_tex_coords(0).map_or_else(
                || vec![Vec2::ZERO; p.len()],
                |t| t.into_f32().map(Vec2::from).collect(),
            );
            let idx: Vec<_> = r
                .read_indices()
                .map_or_else(|| (0..p.len() as u32).collect(), |r| r.into_u32().collect());
            if uv.len() != p.len() || idx.iter().any(|&i| i as usize >= p.len()) {
                return Err("face preview: invalid UVs or indices".into());
            }
            let mat = prim.material();
            let pbr = mat.pbr_metallic_roughness();
            let tex = if let Some(t) = pbr.base_color_texture() {
                image::load_from_memory(&src.images[t.texture().source().index()])
                    .map_err(|e| format!("base colour: {e}"))?
                    .into_rgba8()
            } else {
                RgbaImage::from_pixel(1, 1, Rgba([255; 4]))
            };
            let [red, g, b, _] = pbr.base_color_factor();
            pieces.push(Piece {
                normals: r
                    .read_normals()
                    .map(|ns| ns.map(Vec3::from).collect())
                    .filter(|v: &Vec<Vec3>| v.len() == p.len()),
                p,
                uv,
                t: idx.as_chunks().0.to_vec(),
                tex,
                base: Vec3::new(red.sqrt(), g.sqrt(), b.sqrt()),
                material: mat.index().unwrap_or(usize::MAX),
            });
        }
    }
    Ok(pieces)
}

fn draw(parts: &[Piece], side: bool, n: usize, shade: bool) -> View {
    let mut image = RgbaImage::from_pixel(n as u32, n as u32, Rgba([77, 80, 86, 255]));
    let mut z = vec![f32::NEG_INFINITY; n * n];
    let mut owner = vec![usize::MAX; n * n];
    let mut field = if !side && !shade && parts.len() == 1 {
        vec![Vec3::ZERO; n * n]
    } else {
        Vec::new()
    };
    for part in parts {
        let mut normals = part
            .normals
            .clone()
            .unwrap_or_else(|| vec![Vec3::ZERO; part.p.len()]);
        if part.normals.is_none() && (shade || !field.is_empty()) {
            for &t in &part.t {
                let [a, b, c] = t.map(|i| part.p[i as usize]);
                let normal = (b - a).cross(c - a);
                for i in t {
                    normals[i as usize] += normal;
                }
            }
        }
        let points: Vec<_> = part
            .p
            .iter()
            .map(|&p| {
                let q = if side {
                    Vec3::new(-p.z - 0.08, p.y, p.x)
                } else {
                    p
                };
                Vec3::new(
                    (0.5 + q.x / 0.256) * n as f32,
                    (0.5 - q.y / 0.256) * n as f32,
                    q.z,
                )
            })
            .collect();
        for &t in &part.t {
            let [a, b, c] = t.map(|i| points[i as usize]);
            let lo = a.min(b).min(c);
            let hi = a.max(b).max(c);
            let u = b - a;
            let v = c - a;
            let det = u.truncate().perp_dot(v.truncate());
            if det.abs() < 1e-7 {
                continue;
            }
            let [ta, tb, tc] = t.map(|i| part.uv[i as usize]);
            let [na, nb, nc] = t.map(|i| normals[i as usize].normalize_or_zero());
            for y in lo.y as usize..(hi.y.ceil() as usize).min(n) {
                for x in lo.x as usize..(hi.x.ceil() as usize).min(n) {
                    let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - a.truncate();
                    let f = d.perp_dot(v.truncate()) / det;
                    let g = u.truncate().perp_dot(d) / det;
                    let k = y * n + x;
                    let depth = a.z + u.z * f + v.z * g;
                    if f < -1e-5 || g < -1e-5 || f + g > 1.00001 || depth <= z[k] {
                        continue;
                    }
                    let uv = ta + (tb - ta) * f + (tc - ta) * g;
                    let index = |v: f32, w: u32| ((v.rem_euclid(1.) * w as f32) as u32).min(w - 1);
                    let [r, green, b, alpha] = part
                        .tex
                        .get_pixel(
                            index(uv.x, part.tex.width()),
                            index(uv.y, part.tex.height()),
                        )
                        .0;
                    if alpha < 100 {
                        continue;
                    }
                    z[k] = depth;
                    owner[k] = part.material;
                    if !field.is_empty() {
                        field[k] = (na + (nb - na) * f + (nc - na) * g).normalize_or_zero();
                    }
                    let light = if shade {
                        0.6 + 0.4
                            * (na + (nb - na) * f + (nc - na) * g)
                                .normalize_or_zero()
                                .dot(Vec3::new(-0.3, 0.5, 0.8))
                                .max(0.)
                    } else {
                        1.
                    };
                    let [r, g, b] =
                        (Vec3::new(r as f32, green as f32, b as f32) * part.base * light)
                            .to_array()
                            .map(|v| v as u8);
                    image.put_pixel(x as u32, y as u32, Rgba([r, g, b, 255]));
                }
            }
        }
    }
    View {
        image,
        z,
        owner,
        normals: field,
    }
}
pub(super) fn source(src: &GltfSource, h: &Head) -> Result<View, String> {
    Ok(draw(&read(src, h, true)?, false, 768, false))
}
pub(super) fn survey(
    src: &GltfSource,
    h: &Head,
    face: &View,
    marks: Marks,
    dry: bool,
) -> Result<Vec<RgbaImage>, String> {
    let parts = read(src, h, false)?;
    let full = draw(&parts, false, 768, false);
    for (i, p) in marks.iter().enumerate() {
        let q = p.extend(0.);
        if full.depth(q) > face.depth(q) + 0.001 {
            return Err(format!(
                "face occlusion at {}: remove covering geometry",
                LABELS[i]
            ));
        }
    }
    Ok(if dry {
        vec![full.image, draw(&parts, true, 768, false).image]
    } else {
        vec![]
    })
}

pub(super) fn check(
    src: &GltfSource,
    result: &GltfSource,
    h: &Head,
    patch: &graft::Patch,
    marks: Marks,
    report: &mut Value,
) -> Result<Vec<RgbaImage>, String> {
    let old = read(src, h, false)?;
    let mut pieces = read(result, h, false)?;
    let mut views = vec![draw(&old, false, 384, true).image];
    let base: Vec<_> = pieces
        .iter()
        .map(|p| (p.p.clone(), p.normals.clone()))
        .collect();
    let material = |name: &str| {
        result
            .doc
            .materials()
            .find(|m| m.name() == Some(name))
            .and_then(|m| m.index())
            .ok_or_else(|| format!("missing {name}"))
    };
    let eye = material("face.eyes")?;
    let tongue = material("face.tongue")?;
    let wall = material("face.lining")?;
    for pose in 0..6 {
        for ((prim, p), rest) in result
            .doc
            .meshes()
            .flat_map(|m| m.primitives())
            .zip(&mut pieces)
            .zip(&base)
        {
            p.p.clone_from(&rest.0);
            p.normals.clone_from(&rest.1);
            let reader = prim.reader(|b| Some(&result.buffers[b.index()].0));
            for (i, (delta, normal, _)) in reader.read_morph_targets().enumerate() {
                let w = match (pose, patch.names[i].as_str()) {
                    (1, "eyes_closed_l" | "eyes_closed_r") => 1.,
                    (2, "jaw_drop") => 0.65,
                    (2, "lips_part") => 0.23,
                    _ => continue,
                };
                for (q, v) in
                    p.p.iter_mut()
                        .zip(delta.ok_or("missing expression deltas")?)
                {
                    *q += Vec3::from(v) * (w / h.scale as f32)
                }
                if let (Some(ns), Some(delta)) = (&mut p.normals, normal) {
                    for (n, v) in ns.iter_mut().zip(delta) {
                        *n += Vec3::from(v) * w;
                    }
                }
            }
            if p.material == eye && (pose == 3 || pose == 4) {
                let yaw = glam::Quat::from_rotation_y(if pose == 3 { 0.30 } else { -0.30 });
                for (q, j) in p.p.iter_mut().zip(
                    reader
                        .read_joints(0)
                        .ok_or("eyes have no joints")?
                        .into_u16(),
                ) {
                    let c = patch.eyes[usize::from(j[0] == h.surface.bones[2])].as_vec3();
                    *q = c + yaw * (*q - c);
                }
            }
        }
        let v = draw(&pieces, pose == 5, 768, true);
        let eyes = v.owner.iter().filter(|&&m| m == eye).count();
        if pose == 1 {
            report["closedEyePixels"] = json!(eyes);
        }
        if pose == 1 && eyes > 0 {
            return Err(format!(
                "closed lids expose {eyes} eye pixels; correct lid landmarks"
            ));
        }
        if matches!(pose, 0 | 3 | 4)
            && patch.eyes.iter().any(|&p| {
                let [x, y] = graft::uv(p).map(|v| (v * 768.) as usize);
                !v.owner
                    .as_chunks::<768>()
                    .0
                    .iter()
                    .skip(y.saturating_sub(45))
                    .take(90)
                    .any(|row| {
                        row.iter()
                            .skip(x.saturating_sub(55))
                            .take(110)
                            .any(|&m| m == eye)
                    })
            })
        {
            return Err("eyes occluded in the exported face".into());
        }
        if pose == 2 && (!v.owner.contains(&wall) || !v.owner.contains(&tongue)) {
            return Err("open mouth: lining or tongue not visible".into());
        }
        if pose == 2 {
            report["mouthInteriorPixels"] = json!(
                v.owner
                    .iter()
                    .filter(|&&m| m == tongue || m == wall)
                    .count()
            );
            let [left, right, seal] =
                [9, 10, 11].map(|i| DVec2::from(graft::uv(marks[i].extend(0.))) * 768.);
            for (i, &z) in v.z.iter().enumerate() {
                let x = (i % 768) as f64;
                let y = (i / 768) as f64;
                if (left.x..right.x).contains(&x)
                    && (seal.y - 15. ..seal.y + 78.).contains(&y)
                    && (!z.is_finite() || z < -0.105)
                {
                    return Err("open mouth: missing interior depth".into());
                }
            }
        }
        if pose == 5 {
            views.push(draw(&old, true, 384, true).image)
        }
        views.push(image::imageops::resize(
            &v.image,
            384,
            384,
            image::imageops::FilterType::Triangle,
        ));
    }
    Ok(views)
}
