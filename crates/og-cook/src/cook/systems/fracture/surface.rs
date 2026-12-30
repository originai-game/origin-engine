//! Both sides draw the same triangulation of the contact, even if the two
//! original caps used different diagonals. A chipped rim also splits the skin.
use super::*;
use og_shape::mesh::{Solid, tree::Tree};
use std::sync::OnceLock;

// Only the cut geometry varies with the fracture seed. Identical encoded
// images let the model planner share each texture across the project.
const TILE_SEED: u32 = 4425;

pub(super) struct Tile {
    pub normal: Vec<u8>,
    pub mineral: Option<[Vec<u8>; 2]>,
}

pub(super) fn tile(style: Style) -> Result<&'static Tile, String> {
    static WOOD: OnceLock<Result<Tile, String>> = OnceLock::new();
    static STONE: OnceLock<Result<Tile, String>> = OnceLock::new();
    static CONCRETE: OnceLock<Result<Tile, String>> = OnceLock::new();
    let slot = match style {
        Style::Wood => &WOOD,
        Style::Voronoi => &STONE,
        Style::Concrete => &CONCRETE,
        Style::Glass | Style::Brick => unreachable!("flat cuts have no detail tile"),
    };
    slot.get_or_init(|| {
        use image::ImageEncoder;
        let encode = |tile: image::RgbImage| {
            let mut pixels = Vec::new();
            image::codecs::png::PngEncoder::new(&mut pixels)
                .write_image(
                    &tile,
                    tile.width(),
                    tile.height(),
                    image::ExtendedColorType::Rgb8,
                )
                .map(|()| pixels)
                .map_err(|e| e.to_string())
        };
        if style == Style::Wood {
            return Ok(Tile {
                normal: encode(wood_map())?,
                mineral: None,
            });
        }
        let [normal, color, rough] = mineral_maps(style);
        Ok(Tile {
            normal: encode(normal)?,
            mineral: Some([encode(color)?, encode(rough)?]),
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

fn wood_map() -> image::RgbImage {
    let (u, v) = (3, 42);
    image::RgbImage::from_fn(128, 128, |x, y| {
        let sample = |k: u32| {
            og_core::noise::perlin2_deriv_periodic(
                TILE_SEED,
                x as f32 * (u * k) as f32 / 128.,
                y as f32 * (v * k) as f32 / 128.,
                u * k,
                v * k,
            )
        };
        let [_, a, b] = sample(1);
        let [_, c, d] = sample(2);
        let slope =
            glam::Vec3::new(-(a + 0.55 * c) * u as f32 / v as f32, b + 0.55 * d, 3.2).normalize();
        image::Rgb(slope.to_array().map(|x| ((x + 1.) * 127.5).round() as u8))
    })
}

/// Bake one tile in material space. Derive all three maps from the same
/// inclusions so a dark pit never catches light like a raised pebble.
fn mineral_maps(style: Style) -> [image::RgbImage; 3] {
    use og_core::noise::{perlin2_deriv_periodic, worley2_periodic};
    let concrete = style == Style::Concrete;
    let n = if concrete { 512 } else { 256 };
    let mut height = vec![0.; (n * n) as usize];
    let mut rough = image::RgbImage::new(n, n);
    let color = image::RgbImage::from_fn(n, n, |x, y| {
        let u = x as f32 / n as f32;
        let v = y as f32 / n as f32;
        let noise = |k: u32| perlin2_deriv_periodic(TILE_SEED, u * k as f32, v * k as f32, k, k)[0];
        let cells = |k: u32| worley2_periodic(TILE_SEED, u * k as f32, v * k as f32, k, k);
        // Leave at least four texels across each concrete noise cell.
        let grit = noise(if concrete { n / 4 } else { 106 });
        let (h, tone, finish) = if concrete {
            let mut h = 0.;
            let mut tone = 0.;
            for k in [45, 89, n / 4] {
                let c = cells(k);
                let size = (c.cell & 255) as f32 / 255.;
                let radius = 0.075 + 0.39 * size * size;
                let mask = ((radius - c.f1 + 0.06 * grit) * 10.).clamp(0., 1.);
                let pit = c.cell & 0x700 == 0;
                h += mask * if pit { -0.87 } else { 0.23 };
                tone += mask
                    * if pit {
                        -82.
                    } else if c.cell & 0x700 == 0x100 {
                        80.
                    } else {
                        ((c.cell >> 11) & 63) as f32 - 38.
                    };
            }
            (h, tone, 238. - h * 47.)
        } else {
            // Offset cleavage steps, broken by a second, finer family.
            let mut h = 0.;
            for (k, gain) in [(8, 1.5), (23, 0.55)] {
                let p = u * k as f32 + noise(k) * 0.26;
                let q = v * (2 * k) as f32 + noise(k * 2) * 0.32;
                let c = worley2_periodic(TILE_SEED, p, q, k, k * 2);
                h += gain * ((c.cell & 255) as f32 / 255. - 0.5) * (c.edge() * 5.).min(1.);
            }
            (h, h * 24. + noise(12) * 28., 234. - h * 22.)
        };
        height[(y * n + x) as usize] = h + grit * 0.32;
        rough.put_pixel(x, y, image::Rgb([255, (finish + grit * 24.) as u8, 255]));
        image::Rgb([(221. + tone + grit * 32.) as u8; 3])
    });
    let normal = image::RgbImage::from_fn(n, n, |x, y| {
        let at = |u, v| height[((v % n) * n + u % n) as usize];
        let slope = glam::Vec3::new(
            at(x + n - 1, y) - at(x + 1, y),
            at(x, y + 1) - at(x, y + n - 1),
            1.7,
        )
        .normalize();
        image::Rgb(slope.to_array().map(|x| ((x + 1.) * 127.5).round() as u8))
    });
    [normal, color, rough]
}

// A rim sample may lie on a seam or a junction. Split only inside an
// exterior edge common to both sides. Keep rest coordinates for finding
// later samples on the same edge after the first notch has moved it.
fn chip(
    pieces: &mut [Piece],
    rest: &mut [Vec<DVec3>],
    bond: &fracture::Bond,
    p: DVec3,
    depth: f64,
) -> Option<DVec3> {
    let edge = |i: usize| {
        let piece = &pieces[i];
        for (j, t) in piece.mesh.indices.as_chunks::<3>().0.iter().enumerate() {
            if piece.faces[j].is_some() {
                continue;
            }
            for k in 0..3 {
                let [a, b, c] = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
                let [x, y, z] = [a, b, c].map(|id| rest[i][id as usize]);
                let d = y - x;
                let f = (p - x).dot(d) / d.length_squared();
                if f > 0. && f < 1. && p.distance_squared(x + d * f) < 1e-12 {
                    let normal = d.cross(z - x).normalize_or_zero();
                    let limit =
                        (f.min(1. - f) * d.length()).min(d.normalize().cross(z - x).length());
                    return Some(((i, j, [a, b, c], f as f32), normal, limit));
                }
            }
        }
        None
    };
    let (left, normal, left_limit) = edge(bond.a as usize)?;
    let (right, other, right_limit) = edge(bond.b as usize)?;
    if normal.dot(other) < 0.99 || normal.dot(bond.normal).abs() > 0.8 {
        return None;
    }
    let inward = (bond.normal * normal.dot(bond.normal) - normal).normalize();
    let q = p + inward * depth.min(0.42 * left_limit.min(right_limit));
    for (i, j, [a, b, c], t) in [left, right] {
        let dst = &mut pieces[i];
        let mesh = &mut dst.mesh;
        let id = mesh.positions.len() as u32;
        rest[i].resize(mesh.positions.len(), DVec3::ZERO);
        rest[i].push(p);
        mesh.positions.push(q.as_vec3().to_array());
        let [u, v] = [a, b].map(|k| glam::Vec2::from(mesh.uvs[k as usize]));
        mesh.uvs.push(u.lerp(v, t).to_array());
        let [x, y] = [a, b].map(|k| glam::Vec3::from(mesh.normals[k as usize]));
        mesh.normals.push(x.lerp(y, t).normalize_or(x).to_array());
        mesh.indices[j * 3..j * 3 + 3].copy_from_slice(&[a, id, c]);
        mesh.indices.extend([id, b, c]);
        dst.material.push(dst.material[j]);
        dst.faces.push(None);
    }
    Some(q)
}

pub(super) fn relief(f: &fracture::Fracture, s: &Settings, grain: usize) -> Vec<Piece> {
    if s.relief == 0. || matches!(s.style, Style::Brick | Style::Glass) || f.bonds.is_empty() {
        return Vec::new();
    }
    let mut shell = Solid::default();
    let mut pieces = f.pieces.clone();
    let mut covered = vec![0.; pieces.len()];
    for b in &f.bonds {
        covered[b.a as usize] += b.area;
        covered[b.b as usize] += b.area;
    }
    for ((src, dst), area) in f.pieces.iter().zip(&mut pieces).zip(covered) {
        let start = shell.positions.len() as u32;
        shell.positions.extend(
            src.mesh
                .positions
                .iter()
                .map(|p| DVec3::from_array(p.map(f64::from))),
        );
        dst.mesh.indices.clear();
        dst.material.clear();
        dst.faces.clear();
        let mut cut = 0.;
        for (i, tri) in src.mesh.indices.as_chunks::<3>().0.iter().enumerate() {
            if src.faces[i].is_none() || src.faces[i] == Some(fracture::BOUNDS) {
                dst.mesh.indices.extend(tri);
                dst.material.push(src.material[i]);
                dst.faces.push(src.faces[i]);
                shell.triangles.push(tri.map(|j| start + j));
            } else {
                let [a, b, c] = tri.map(|j| shell.positions[(start + j) as usize]);
                cut += (b - a).cross(c - a).length() * 0.5;
            }
        }
        // CSG can discard tiny slivers. Never replace a cap by a partial
        // contact patch: keep both sides flat if the coverage is incomplete.
        if (cut - area).abs() > 1e-5 * cut {
            return Vec::new();
        }
    }
    let tree = Tree::new(&shell);
    let mut rest: Vec<Vec<_>> = pieces
        .iter()
        .map(|p| {
            p.mesh
                .positions
                .iter()
                .map(|v| DVec3::from_array(v.map(f64::from)))
                .collect()
        })
        .collect();
    for bond in &f.bonds {
        let n = bond.normal;
        let (spacing, amplitude) = match s.style {
            Style::Wood => (0.095, 0.045),
            Style::Concrete => (0.15, 0.044),
            _ => (0.15, 0.06),
        };
        let Some((sites, triangles)) = fracture::resample(bond, spacing) else {
            return Vec::new();
        };
        let points: Vec<_> = sites
            .into_iter()
            .map(|(p, rim)| {
                if rim == 0. {
                    if s.style != Style::Wood && s.chipping > 0. && tree.nearest(p, 1e-6).is_some()
                    {
                        let q = p.as_vec3() * 8.;
                        let amount =
                            (0.38 + og_core::noise::simplex3(s.seed, q.x, q.y, q.z)).clamp(0., 1.);
                        if amount > 0.1 {
                            return chip(
                                &mut pieces,
                                &mut rest,
                                bond,
                                p,
                                s.relief * s.chipping * 0.058 * f64::from(amount),
                            )
                            .unwrap_or(p);
                        }
                    }
                    return p;
                }
                let mut q = p.as_vec3();
                if s.style == Style::Wood {
                    q[grain] *= 0.045;
                }
                let noise = |f| og_core::noise::simplex3(s.seed, q.x * f, q.y * f, q.z * f);
                let height = match s.style {
                    Style::Wood => noise(2.) * 1.6 + noise(4.) * 0.52,
                    _ => noise(1.35) * 1.3,
                };
                let r = (s.relief * amplitude).min(rim * 0.82);
                let depth = tree
                    .nearest(p, 1.5 * r)
                    .map_or(r, |(_, _, d)| d.sqrt() / 1.5);
                p + n * (depth * f64::from(height.clamp(-1., 1.)))
            })
            .collect();
        let mut smooth = vec![DVec3::ZERO; points.len()];
        let normals: Vec<_> = triangles
            .iter()
            .map(|&t| {
                let [a, b, c] = t.map(|i| points[i]);
                let cross = (b - a).cross(c - a);
                for i in t {
                    smooth[i] += cross;
                }
                cross.normalize_or_zero()
            })
            .collect();
        for (index, other, side) in [(bond.a, bond.b, 1.), (bond.b, bond.a, -1.)] {
            let dst = &mut pieces[index as usize];
            let mut shared = vec![None; points.len()];
            for (&[a, b, c], &face) in triangles.iter().zip(&normals) {
                for k in if side < 0. { [a, c, b] } else { [a, b, c] } {
                    let normal = smooth[k].normalize_or(n);
                    let sharp =
                        s.style == Style::Wood && normal.dot(face) < 0.92 && face != DVec3::ZERO;
                    let mut add = |normal: DVec3| {
                        let i = dst.mesh.positions.len() as u32;
                        dst.mesh.positions.push(points[k].as_vec3().to_array());
                        dst.mesh.normals.push((normal * side).as_vec3().to_array());
                        let mut uv = fracture::box_uv(points[k], n, s.interior_scale);
                        if s.style == Style::Wood && s.interior.as_ref().is_none_or(untextured) {
                            let vertical = if n.y.abs() > n.x.abs() && n.y.abs() >= n.z.abs() {
                                2
                            } else {
                                1
                            };
                            if grain == vertical {
                                uv.swap(0, 1);
                            }
                        }
                        dst.mesh.uvs.push(uv);
                        i
                    };
                    let i = if sharp {
                        add(face)
                    } else {
                        *shared[k].get_or_insert_with(|| add(normal))
                    };
                    dst.mesh.indices.push(i);
                }
                dst.material.push(None);
                dst.faces.push(Some(f.pieces[other as usize].cell));
            }
        }
    }
    pieces
}

#[test]
fn neighbouring_caps_match_and_stop_at_the_skin() {
    let mesh = fracture::convex(&[], -DVec3::ONE, DVec3::ONE, 1.).unwrap();
    let cut = fracture::voronoi(
        &mesh,
        &vec![0; mesh.indices.len() / 3],
        &[-DVec3::X * 0.5, DVec3::X * 0.5],
        DVec3::ONE,
        1.,
    )
    .unwrap();
    let mut settings = Settings::from_input(&serde_json::from_str("{}").unwrap()).unwrap();
    for style in [Style::Voronoi, Style::Concrete, Style::Wood] {
        settings.style = style;
        let pieces = relief(&cut, &settings, 1);
        let caps = pieces
            .iter()
            .map(|p| {
                p.mesh
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .zip(&p.material)
                    .filter(|(_, m)| m.is_none())
                    .map(|(t, _)| {
                        let mut points = t.map(|i| p.mesh.positions[i as usize]);
                        for [x, y, z] in points {
                            if y.abs() == 1. || z.abs() == 1. {
                                assert_eq!(x, 0.);
                            }
                        }
                        points.sort_by_key(|p| p.map(f32::to_bits));
                        points
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        assert_eq!(caps[0], caps[1]);
        assert!(caps[0].iter().flatten().any(|p| p[0].abs() > 0.001));
        for piece in &pieces {
            let mut chipped = false;
            for (t, mat) in piece
                .mesh
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .zip(&piece.material)
            {
                if mat.is_none() {
                    continue;
                }
                for point in t.map(|i| piece.mesh.positions[i as usize]) {
                    if point[0] == 0. && point[1].abs().max(point[2].abs()) < 0.999 {
                        assert!(caps[0].iter().flatten().any(|&q| q == point));
                        chipped = true;
                    }
                }
            }
            assert_eq!(chipped, style != Style::Wood);
        }
    }
}
