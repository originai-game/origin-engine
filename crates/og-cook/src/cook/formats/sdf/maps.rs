//! A shape's maps, each texel asked of the function where it lies on the
//! surface: its colour and finish from `paint`, its normal from the slope,
//! its occlusion from how near the rest of the shape is. The mesh may so be
//! far coarser than what it shows.

use super::under::{self, LAYER, Under};
use super::{Field, Functions, Made, Program, faces, painted, spread};
use glam::{DVec2, Vec2, Vec3};
use og_core::color::linear_to_srgb8;
use og_shape::generators::{Mesh, creature::Maps};
use og_shape_tools::bake::{dilate, dilation, rasterize};

/// Empty texels round each chart, filled from its rim.
const PADDING: u32 = 4;
/// Directions a texel looks for what shades it, and steps along each.
const LOOKS: usize = 8;
const STEPS: [f32; 3] = [0.15, 0.45, 1.0];
/// Texels painted over a material at once: what one holds is not small.
const AT_ONCE: usize = 1 << 18;

pub(super) fn paint(
    functions: &Functions,
    under: &[Under],
    points: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    side: u32,
    cell: f64,
) -> Result<Made, String> {
    let face = faces(&points, &triangles);
    let mut smooth = vec![Vec3::ZERO; points.len()];
    for (t, f) in triangles.iter().zip(&face) {
        for &i in t {
            smooth[i as usize] += *f;
        }
    }
    let atlas = og_bake::unwrap_with_options(
        &[og_bake::UnwrapMesh {
            positions: points.iter().map(|p| p.to_array()).collect(),
            normals: smooth
                .iter()
                .map(|n| n.normalize_or(Vec3::Y).to_array())
                .collect(),
            indices: triangles.as_flattened().to_vec(),
        }],
        &og_bake::UnwrapSettings {
            max_size: side,
            padding: PADDING,
            ..Default::default()
        },
    )?;
    let charted = &atlas.meshes[0];
    let scale = Vec2::new(atlas.width as f32, atlas.height as f32);
    let mut vertices: Vec<og_render_data::Vertex> = (charted.vertices.iter())
        .map(|v| og_render_data::Vertex {
            position: points[v.xref as usize].to_array(),
            normal: smooth[v.xref as usize].normalize_or(Vec3::Y).to_array(),
            uv: (Vec2::from(v.uv) / scale).to_array(),
            ..Default::default()
        })
        .collect();
    let mut data = og_render_data::MeshData {
        vertices: std::mem::take(&mut vertices),
        indices: charted.indices.clone(),
    };
    data.generate_tangents();

    // Each texel's triangle and place in it. Its rows run from the bottom,
    // glTF's v and an image's rows from the top.
    let corners: Vec<[usize; 3]> = (data.indices.as_chunks::<3>().0.iter())
        .map(|t| t.map(|i| i as usize))
        .collect();
    let uv: Vec<[DVec2; 3]> = corners
        .iter()
        .map(|t| {
            t.map(|i| {
                let [u, v] = data.vertices[i].uv.map(f64::from);
                DVec2::new(u, 1.0 - v)
            })
        })
        .collect();
    let (owner, weights) = rasterize(&uv, side);
    let filled: Vec<usize> = (0..owner.len()).filter(|&k| owner[k] != u32::MAX).collect();
    let mixed = |k: usize, of: &dyn Fn(&og_render_data::Vertex) -> Vec3| -> Vec3 {
        let (t, b) = (corners[owner[k] as usize], weights[k].0);
        (0..3).map(|i| of(&data.vertices[t[i]]) * b[i] as f32).sum()
    };
    let field = Field(&functions.shape);
    let mut place: Vec<Vec3> = filled
        .iter()
        .map(|&k| mixed(k, &|v| Vec3::from(v.position)))
        .collect();
    let flat: Vec<Vec3> = filled
        .iter()
        .map(|&k| mixed(k, &|v| Vec3::from(v.normal)).normalize_or(Vec3::Y))
        .collect();
    // From the mesh onto the surface itself, along the mesh's normal where
    // the slope does not lead there.
    let texel = {
        let area: f64 = face.iter().map(|f| f64::from(f.length()) * 0.5).sum();
        (area / filled.len().max(1) as f64).sqrt()
    };
    let step = (texel * 0.5).clamp(cell * 0.01, cell * 0.5);
    // Two steps: by the slope at the mesh, then by what that left.
    let g = field.slope(&place, step)?;
    for _ in 0..2 {
        let f = field.at(&place)?;
        for ((p, f), g) in place.iter_mut().zip(f).zip(&g) {
            *p -= (g * (f / g.length_squared().max(0.05))).clamp_length_max(cell as f32 * 0.5);
        }
    }
    let normal: Vec<Vec3> = (field.slope(&place, step)?.iter().zip(&flat))
        .map(|(g, &f)| {
            let n = g.normalize_or(f);
            // A face the mesh turns from is another sheet's.
            if n.dot(f) < -0.2 { f } else { n }
        })
        .collect();
    let occlusion = occlusion(&field, &points, &filled, side as usize, &place, &normal)?;
    let look = functions
        .paint
        .as_ref()
        .map(|p| painted(p, place.len(), |i| (place[i], normal[i])))
        .transpose()?;

    let n = side as usize;
    let mut maps = Maps {
        side,
        color: vec![255; n * n * 4],
        normal: [128, 128, 255, 255].repeat(n * n),
        orm: vec![255; n * n * 4],
    };
    // Writes a texel's normal in its triangle's tangent frame; gives the
    // texel's place in the images.
    let face_to = |maps: &mut Maps, i: usize, m: Vec3| -> usize {
        let k = filled[i];
        let tangent = mixed(k, &|v| Vec3::from_slice(&v.tangent[..3]));
        let hand = data.vertices[corners[owner[k] as usize][0]].tangent[3];
        let up = flat[i];
        let along = (tangent - up * up.dot(tangent)).normalize_or(up.any_orthonormal_vector());
        let across = up.cross(along) * hand;
        let local = Vec3::new(m.dot(along), m.dot(across), m.dot(up).max(0.02)).normalize();
        let to = ((n - 1 - k / n) * n + k % n) * 4;
        for (a, x) in local.to_array().into_iter().enumerate() {
            maps.normal[to + a] = (x * 127.5 + 127.5).round() as u8;
        }
        to
    };
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    if let Some(over) = &functions.over {
        let under: Vec<Under> = under.iter().map(|u| u.shrunk(texel)).collect();
        for from in (0..filled.len()).step_by(AT_ONCE) {
            let count = AT_ONCE.min(filled.len() - from);
            let reads = under::reads(functions.texture.as_ref(), &place[from..from + count])?;
            let given =
                |m: usize, i: usize| under[m].at(&reads[i], normal[from + i], flat[from + i]);
            let at = |i: usize| (place[from + i], normal[from + i]);
            let layers = if functions.two {
                layered::<{ 6 + 2 * LAYER }>(over, count, at, |m, i| given(m, i).0)
            } else {
                layered::<{ 6 + LAYER }>(over, count, at, |m, i| given(m, i).0)
            }
            .map_err(|e| format!("`paint`: {e}"))?;
            for (i, l) in layers.iter().enumerate() {
                let at = from + i;
                if l.iter().any(|x| !x.is_finite()) {
                    let p = place[at];
                    return Err(format!("`paint` is not a number at {p}"));
                }
                let m = Vec3::from_slice(&l[5..8]).normalize_or(normal[at]);
                let to = face_to(&mut maps, at, m);
                for a in 0..3 {
                    maps.color[to + a] = linear_to_srgb8(l[a]);
                }
                if under[0].alpha {
                    maps.color[to + 3] = byte(given(0, i).1);
                }
                maps.orm[to] = byte(occlusion[at] * l[8].clamp(0.0, 1.0));
                maps.orm[to + 1] = byte(l[3]);
                maps.orm[to + 2] = byte(l[4]);
            }
        }
    } else {
        for i in 0..filled.len() {
            let to = face_to(&mut maps, i, normal[i]);
            maps.orm[to] = byte(occlusion[i]);
            if let Some(look) = &look {
                let l = look[i];
                for a in 0..3 {
                    maps.color[to + a] = linear_to_srgb8(l[a]);
                }
                maps.orm[to + 1] = byte(l[3]);
                maps.orm[to + 2] = byte(l[4]);
            }
        }
    }
    let full: Vec<bool> = owner.iter().map(|&o| o != u32::MAX).collect();
    let (level, layers) = dilation(&full, n, PADDING * 2);
    for image in [&mut maps.normal, &mut maps.orm, &mut maps.color] {
        dilate(image, n, &level, &layers);
    }

    let v = &data.vertices;
    Ok(Made {
        mesh: Mesh {
            positions: v.iter().map(|v| v.position).collect(),
            normals: v.iter().map(|v| v.normal).collect(),
            uvs: v.iter().map(|v| v.uv).collect(),
            tangents: v.iter().map(|v| v.tangent).collect(),
            colors: Vec::new(),
            indices: data.indices,
        },
        maps: Some(maps),
    })
}

/// `over` at `count` places and normals, each with the layers it takes there.
fn layered<const IN: usize>(
    over: &Program,
    count: usize,
    at: impl Fn(usize) -> (Vec3, Vec3) + Sync,
    given: impl Fn(usize, usize) -> [f32; LAYER] + Sync,
) -> Result<Vec<[f32; LAYER]>, String> {
    spread::<IN, LAYER>(over, count, |i| {
        let mut row = [0.0; IN];
        let (p, n) = at(i);
        row[..3].copy_from_slice(&p.to_array());
        row[3..6].copy_from_slice(&n.to_array());
        for (m, to) in row[6..].as_chunks_mut().0.iter_mut().enumerate() {
            *to = given(m, i);
        }
        row
    })
}

/// How open each texel is to the sky over it, 1 with nothing near. It changes
/// slowly, so one of each two by two texels is asked and gives it to the rest.
fn occlusion(
    field: &Field<'_>,
    points: &[Vec3],
    filled: &[usize],
    side: usize,
    place: &[Vec3],
    normal: &[Vec3],
) -> Result<Vec<f32>, String> {
    const EACH: usize = LOOKS * STEPS.len();
    let block = |k: usize| k / side / 2 * side.div_ceil(2) + k % side / 2;
    let mut asker = vec![u32::MAX; side.div_ceil(2).pow(2)];
    let mut askers: Vec<usize> = Vec::new();
    for (i, &k) in filled.iter().enumerate() {
        let a = &mut asker[block(k)];
        if *a == u32::MAX {
            *a = askers.len() as u32;
            askers.push(i);
        }
    }
    let (low, high) = (points.iter()).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |b, p| {
        (b.0.min(*p), b.1.max(*p))
    });
    let far = (high - low).max_element() * 0.12;
    let looks = looks();
    let near = field.through(askers.len() * EACH, |i| {
        let (a, i) = (askers[i / EACH], i % EACH);
        let way = about(normal[a], looks[i / STEPS.len()]);
        place[a] + way * (far * STEPS[i % STEPS.len()])
    })?;
    let open: Vec<f32> = (near.as_chunks::<EACH>().0.iter())
        .map(|v| {
            let look = |v: &[f32; STEPS.len()]| {
                // A cone's width clear at each step is an open look.
                (v.iter().zip(STEPS))
                    .map(|(f, s)| (f / (far * s) * 2.5).clamp(0.0, 1.0))
                    .fold(1.0, f32::min)
            };
            v.as_chunks().0.iter().map(look).sum::<f32>() / LOOKS as f32
        })
        .collect();
    Ok(filled
        .iter()
        .map(|&k| open[asker[block(k)] as usize])
        .collect())
}

/// Directions over the half space about +Z, thicker towards it as light
/// falls on a face.
fn looks() -> [Vec3; LOOKS] {
    core::array::from_fn(|i| {
        let r = ((i as f32 + 0.5) / LOOKS as f32).sqrt();
        let (s, c) = og_core::math::sin_cos(i as f32 * 2.399_963_2);
        Vec3::new(r * c, r * s, (1.0 - r * r).sqrt())
    })
}

/// `d` turned from +Z to `n`.
fn about(n: Vec3, d: Vec3) -> Vec3 {
    let (a, b) = n.any_orthonormal_pair();
    a * d.x + b * d.y + n * d.z
}
