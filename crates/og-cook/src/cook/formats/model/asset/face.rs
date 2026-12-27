//! One front-facing human, in GLB bind space. Never flatten the scene or
//! renumber an animated node to replace the inside of a face.
use super::{GltfSource, append, json, plain};
use crate::cook::formats::{human_model, model};
use glam::{DVec2, DVec3, Mat4, Vec3};
use image::{Rgba, RgbaImage};
use og_shape::generators::human::graft::{self, Marks, Surface};
use serde_json::Value;
mod view;
mod write;

pub struct ResultFace {
    pub views: Vec<RgbaImage>,
    pub pins: [Vec<[u32; 2]>; 2],
    pub report: Value,
    pub glb: Option<Vec<u8>>,
}

struct Head {
    node: usize,
    mesh: usize,
    primitive: usize,
    origin: DVec3,
    scale: f64,
    surface: Surface,
}

fn find(src: &GltfSource) -> Result<Head, String> {
    let doc = &src.doc;
    let named = |n: &gltf::Node| n.name().unwrap_or("").to_ascii_lowercase();
    let heads: Vec<_> = doc
        .nodes()
        .filter(|n| {
            let s = named(n);
            s.ends_with("head") || s.ends_with("head_01")
        })
        .map(|n| n.index())
        .collect();
    if heads.len() > 1 || doc.skins().count() > 1 {
        return Err("multiple heads or skeletons: supply one person per GLB".into());
    }
    if doc
        .meshes()
        .flat_map(|m| m.primitives())
        .any(|p| p.morph_targets().next().is_some())
        || doc.animations().flat_map(|a| a.channels()).any(|c| {
            let s = named(&c.target().node());
            ["eye", "jaw", "lip", "brow", "tongue", "face"]
                .iter()
                .any(|x| s.contains(x))
        })
    {
        return Err("existing facial animation or morph targets: supply a neutral source before facial rigging".into());
    }
    let mut best = None;
    let mut score = f64::NEG_INFINITY;
    for node in doc.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        let skin = node.skin();
        let head = skin
            .as_ref()
            .and_then(|s| s.joints().position(|n| heads.contains(&n.index())));
        if skin.is_some() && head.is_none() {
            continue;
        }
        let first = skin.as_ref().map_or(1, |s| s.joints().count());
        if first >= 65534 {
            return Err("no space for eye joints".into());
        }
        for prim in mesh.primitives() {
            let mat = prim.material();
            let name = mat.name().unwrap_or("").to_ascii_lowercase();
            if ["mask", "helmet", "veil", "blindfold"]
                .iter()
                .any(|k| name.contains(k))
            {
                return Err(format!(
                    "face occlusion: remove material {name} before fitting"
                ));
            }
            if prim.mode() != gltf::mesh::Mode::Triangles
                || mat.pbr_metallic_roughness().base_color_texture().is_none()
            {
                continue;
            }
            let read = prim.reader(|b| Some(&src.buffers[b.index()].0));
            let Some(tex) = read.read_tex_coords(0) else {
                continue;
            };
            let mut points: Vec<_> = read
                .read_positions()
                .ok_or("missing positions")?
                .map(|p| Vec3::from(p).as_dvec3())
                .collect();
            let n = points.len();
            let uv: Vec<_> = tex.into_f32().map(|v| v.map(f64::from)).collect();
            let joints: Vec<_> = read
                .read_joints(0)
                .map_or_else(|| vec![[0; 4]; n], |j| j.into_u16().collect());
            let weights: Vec<_> = read
                .read_weights(0)
                .map_or_else(|| vec![[1., 0., 0., 0.]; n], |w| w.into_f32().collect());
            if n != uv.len()
                || n != joints.len()
                || n != weights.len()
                || points.iter().any(|p| !p.is_finite())
            {
                return Err("invalid face vertex attributes".into());
            }
            let mut top: Vec<_> = (0..n)
                .filter(|&i| {
                    head.is_none_or(|h| {
                        (0..4).any(|j| joints[i][j] as usize == h && weights[i][j] > 0.5)
                    })
                })
                .map(|i| points[i])
                .collect();
            if top.len() < 40 {
                continue;
            }
            let hi = top.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
            let height = hi - top.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
            let scale = if (0.11..0.42).contains(&height) {
                1.
            } else if height > 0.8 {
                height / 1.7
            } else {
                continue;
            };
            top.retain(|p| p.y > hi - 0.205 * scale && p.y < hi - 0.045 * scale);
            if top.len() < 30 {
                continue;
            }
            top.sort_by(|a, b| a.x.total_cmp(&b.x));
            let mid = top[top.len() / 2].x;
            let Some(&origin) = top
                .iter()
                .filter(|p| (p.x - mid).abs() < 0.026 * scale)
                .max_by(|a, b| a.z.total_cmp(&b.z))
            else {
                continue;
            };
            let rank = origin.z / scale
                + if name.contains("skin") || name.contains("face") {
                    0.1
                } else {
                    0.
                };
            if rank <= score {
                continue;
            }
            let indices: Vec<u32> = read
                .read_indices()
                .map_or_else(|| (0..n as u32).collect(), |i| i.into_u32().collect());
            if indices.iter().any(|&i| i as usize >= n) || !indices.len().is_multiple_of(3) {
                return Err("invalid face indices".into());
            }
            for p in &mut points {
                *p = (*p - origin) / scale;
            }
            let bones = [head.unwrap_or(0) as u16, first as u16, first as u16 + 1];
            best = Some(Head {
                node: node.index(),
                mesh: mesh.index(),
                primitive: prim.index(),
                origin,
                scale,
                surface: Surface {
                    points,
                    uv,
                    joints,
                    weights,
                    bones,
                    triangles: indices.as_chunks().0.to_vec(),
                },
            });
            score = rank;
        }
    }
    let head = best.ok_or("no textured face: supply UV0, embedded base colour, +Y up, +Z forward and a Head joint for a skinned mesh")?;
    if doc
        .nodes()
        .filter(|n| n.mesh().is_some_and(|m| m.index() == head.mesh))
        .count()
        != 1
    {
        return Err("multiple instances of the head mesh: supply one person".into());
    }
    Ok(head)
}

const LABELS: [&str; 13] = [
    "leftOuter",
    "leftInner",
    "leftTop",
    "leftBottom",
    "rightOuter",
    "rightInner",
    "rightTop",
    "rightBottom",
    "nose",
    "lipLeft",
    "lipRight",
    "lipSeal",
    "chin",
];

// Sample the painted eye before removing it from the face texture. Find the
// two iris/sclera transitions on a strip away from the lashes and reflections.
fn iris(img: &RgbaImage, marks: Marks, opening: f64) -> ([u8; 3], [f64; 2]) {
    let mut samples = Vec::new();
    let visible = [0, 4].map(|k| {
        let [top, bottom] =
            [k + 2, k + 3].map(|i| DVec2::from(graft::uv(marks[i].extend(0.))) * 768.);
        let centre = (top + bottom) * 0.5;
        let gap = bottom.y - top.y;
        let pixel = |x: i32, y: i32| {
            let [r, g, b, _] = img
                .get_pixel(
                    (centre.x as i32 + x).clamp(0, 767) as u32,
                    (centre.y as i32 + y).clamp(0, 767) as u32,
                )
                .0;
            [r, g, b]
        };
        let luminance = |[r, g, b]: [u8; 3]| i32::from(r) + 2 * i32::from(g) + i32::from(b);
        let strip = |x| (-3..=3).map(|y| luminance(pixel(x, y))).sum::<i32>();
        let [left, right] = [-1, 1].map(|dir| {
            let (contrast, d) = (10..=28)
                .map(|d| (strip(dir * (d + 3)) - strip(dir * (d - 3)), d))
                .max()
                .unwrap_or_default();
            if contrast > 28 * 22 { d } else { 18 }
        });
        for x in -left..=right {
            let r = f64::from(x.abs()) / f64::from(if x < 0 { left } else { right });
            if (0.38..0.81).contains(&r) {
                for y in -3..=3 {
                    samples.push(pixel(x, y));
                }
            }
        }
        (gap / f64::from(left + right)).clamp(0.28, 0.91) * opening
    });
    samples
        .sort_unstable_by_key(|&rgb| u16::from(rgb[0]) + 2 * u16::from(rgb[1]) + u16::from(rgb[2]));
    (samples[samples.len() / 2], visible)
}

pub fn process(
    bytes: &[u8],
    points: Option<&[u8]>,
    dry: bool,
    opening: f64,
    colour: Option<&str>,
) -> Result<ResultFace, String> {
    let override_rgb = colour
        .map(|s| {
            let hex = s.strip_prefix('#').unwrap_or(s);
            if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("--iris expects six sRGB hex digits");
            }
            let [_, r, g, b] = u32::from_str_radix(hex, 16)
                .map_err(|_| "invalid --iris")?
                .to_be_bytes();
            Ok([r, g, b])
        })
        .transpose()?;
    if !(0.5..=1.2).contains(&opening) {
        return Err("--opening must be between 0.5 and 1.2".into());
    }
    if !bytes.starts_with(b"glTF") {
        return Err("expected a binary GLB".into());
    }
    let embedded = |s: &str| Err(format!("embed {s} in the GLB"));
    let src = model::load_source(bytes, &embedded)?;
    let head = find(&src)?;
    let front = view::source(&src, &head)?;
    let hash = crate::cook::materials::hash(bytes);
    let mut candidates = json!({"source":hash,"points":{}});
    let initial = [
        [-44, 29],
        [-15, 30],
        [-30, 35],
        [-30, 26],
        [44, 29],
        [15, 30],
        [30, 35],
        [30, 26],
        [0, 0],
        [-23, -37],
        [23, -37],
        [0, -35],
        [0, -74],
    ];
    for (i, [x, y]) in initial.into_iter().enumerate() {
        candidates["points"][format!("{}-{}", i + 1, LABELS[i])] =
            json!([384 + x * 3, 384 - y * 3]);
    }
    if let Some(bytes) = points {
        candidates = serde_json::from_slice(bytes).map_err(|e| format!("landmarks JSON: {e}"))?;
        if candidates["source"] != hash {
            return Err("landmarks belong to another GLB; run --dry-run again".into());
        }
    }
    let mut marks: Marks = [DVec2::ZERO; 13];
    let mut pins = [Vec::new(), Vec::new()];
    for (i, p) in marks.iter_mut().enumerate() {
        let key = format!("{}-{}", i + 1, LABELS[i]);
        let [x, y]: [f64; 2] = serde_json::from_value(candidates["points"][&key].clone())
            .map_err(|_| format!("{key}: expected [x,y] in front pixels"))?;
        if !(0.0..768.).contains(&x) || !(0.0..768.).contains(&y) {
            return Err(format!("{key} outside front image"));
        }
        *p = DVec2::new(x - 384., 384. - y) / 3000.;
        pins[0].push([x as u32, y as u32]);
        let z = front.depth(p.extend(0.));
        pins[1].push([(384. - (z + 0.08) * 3000.) as u32, y as u32]);
    }
    let mut report = json!({"candidates":candidates,"mesh":head.mesh,"primitive":head.primitive});
    let views = view::survey(&src, &head, &front, marks, dry)?;
    if dry {
        return Ok(ResultFace {
            views,
            pins,
            report,
            glb: None,
        });
    }
    let seal = marks[11];
    let lip = |dy: f64| front.depth((seal + DVec2::Y * dy).extend(0.));
    if !(marks[9].x..marks[10].x).contains(&seal.x)
        || [9, 10].iter().any(|&i| (marks[i].y - seal.y).abs() > 0.006)
        || lip(0.) < lip(0.004).min(lip(-0.004)) - 0.006
    {
        return Err(
            "open or non-neutral mouth: supply closed relaxed lips and check lip landmarks".into(),
        );
    }
    report["opening"] = json!(opening);
    let (sample, visible) = iris(&front.image, marks, opening);
    let rgb = override_rgb.unwrap_or(sample);
    report["iris"] = json!(rgb);
    report["visibleIris"] = json!(visible);
    let mut patch = graft::fit(human_model::model()?, &head.surface, marks, visible, |q| {
        front.depth(q)
    })?;
    front.cheeks(&mut patch, marks);
    let glb = write::assemble(&src, &head, &patch, front.image, marks, rgb)?;
    let result = model::load_source(&glb, &embedded)?;
    if result.json["animations"] != src.json["animations"] {
        return Err("animation channels changed; refusing output".into());
    }
    let views = view::check(&src, &result, &head, &patch, marks, &mut report)?;
    report["animations"] = json!(result.doc.animations().count());
    report["eyeClearanceMm"] = json!(patch.clearance * 1000.);
    report["targets"] = json!(patch.names);
    Ok(ResultFace {
        views,
        pins,
        report,
        glb: Some(glb),
    })
}
