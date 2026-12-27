//! High-poly native mesh processing backends shared by `og-cook` and `og-cli`:
//!
//! - [`unwrap_solid_xatlas`]: wraps `og_bake::atlas::unwrap_with_options`
//!   (vendored deterministic single-threaded `xatlas`) to unwrap organic and
//!   imported `Solid` meshes with raster-packed charts and high texel
//!   utilization.
//! - [`decimate`] / [`lods`]: on high-poly meshes without chart merging, wrap
//!   `meshopt::ffi::meshopt_simplifyWithAttributes` with vertex protection on
//!   UV, colour and skin-weight seams, preserving per-corner attributes and
//!   skin bindings at high triangle counts.

use std::collections::{BTreeMap, BTreeSet};

use crate::cook::source_schemas::world::model::process::{DecimateBackend, UnwrapBackend};
use og_bake::{UnwrapMesh, UnwrapSettings, unwrap_with_options};
use og_shape::math::{DVec2, DVec3};
use og_shape::mesh::{CornerColors, Skin, Solid, Weights};
use og_shape_tools::{Blocked, Decimate, DecimateReport, Unwrap, Uvs};

fn try_xatlas(
    solid: &mut Solid,
    d: &Unwrap,
    backend: Option<UnwrapBackend>,
) -> Result<Option<Uvs>, String> {
    if backend == Some(UnwrapBackend::Planar)
        || (backend.is_none() && (d.conformal || d.seams || d.shared || d.angle != 0.0))
    {
        return Ok(None);
    }
    let layout = unwrap_solid_xatlas(solid, d)?;
    if backend.is_none()
        && og_shape::scene::uv::overlapping_pairs(
            &layout.corners,
            (0..layout.corners.len() as u32).collect(),
        )
        .next()
        .is_some()
    {
        return Ok(None);
    }
    solid.uvs = Some(layout.corners.clone());
    Ok(Some(layout))
}

/// Use the same UV layout for standalone tools and imported models.
pub fn unwrap(
    solid: &mut Solid,
    d: &Unwrap,
    backend: Option<UnwrapBackend>,
) -> Result<Uvs, String> {
    if let Some(layout) = try_xatlas(solid, d, backend)? {
        Ok(layout)
    } else {
        og_shape_tools::unwrap(solid, d).map_err(|e| e.to_string())
    }
}

/// Pack fresh charts on the bake grid using the same selection as standalone unwrap.
pub fn unwrap_atlas(
    solid: &mut Solid,
    d: &Unwrap,
    backend: Option<UnwrapBackend>,
    atlas: &og_shape_tools::Atlas,
) -> Result<og_shape_tools::AtlasReport, String> {
    let (size, padding) = atlas.resolved();
    let grid = Unwrap {
        resolution: size,
        padding: f64::from(padding),
        ..*d
    };
    if !atlas.no_turns
        && let Some(layout) = try_xatlas(solid, &grid, backend)?
    {
        return Ok(og_shape_tools::AtlasReport {
            size,
            padding,
            places: Vec::new(),
            scale: layout.scale * f64::from(size),
            measures: og_shape_tools::atlas_measures(&[solid], atlas),
        });
    }
    og_shape_tools::unwrap_atlas(solid, d, atlas).map_err(|e| e.to_string())
}

fn use_meshopt(solid: &Solid, d: &Decimate, backend: Option<DecimateBackend>) -> bool {
    backend.map_or(
        d.merge_charts == 0.0
            && solid.triangles.len() >= 2048
            && solid.skin.is_none()
            && solid.morphs.is_none()
            && solid.edge_tags.is_empty(),
        |b| b == DecimateBackend::Meshopt,
    )
}

/// Simplify one mesh with the selected backend, retaining QEM for chart merging.
pub fn decimate(
    solid: &Solid,
    d: &Decimate,
    backend: Option<DecimateBackend>,
) -> Result<(Solid, DecimateReport), String> {
    if use_meshopt(solid, d, backend) {
        decimate_solid_meshopt(solid, d)
    } else {
        og_shape_tools::decimate(solid, d).map_err(|e| e.to_string())
    }
}

/// Computes a candidate using `og-bake`'s vendored deterministic `xatlas`
/// charter and raster packer, returning [`Uvs`] compatible with
/// `og_shape_tools::measure` and CLI/cook reports.
fn unwrap_solid_xatlas(solid: &Solid, d: &Unwrap) -> Result<Uvs, String> {
    if solid.triangles.is_empty() {
        return Err("xatlas unwrap: solid has no triangles".into());
    }
    let resolution = if d.resolution == 0 {
        1024
    } else {
        d.resolution.clamp(64, 8192)
    };
    let padding = if d.padding == 0.0 {
        2
    } else {
        d.padding.round().clamp(1.0, 64.0) as u32
    };

    // Build crease-split vertex positions + smooth normals so xatlas places
    // seams cleanly along hard surface edges without duplicating flat faces.
    let (groups, group_normals) = og_shape_tools::surface::corner_normals(solid);
    let mut vert_map: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::with_capacity(solid.triangles.len() * 3);
    for (ti, tri) in solid.triangles.iter().enumerate() {
        let g = groups[ti];
        for k in 0..3 {
            let vi = tri[k];
            let gi = g[k];
            let out_idx = *vert_map.entry((vi, gi)).or_insert_with(|| {
                let id = positions.len() as u32;
                let p = solid.positions[vi as usize];
                let n = group_normals[gi as usize];
                positions.push([p.x as f32, p.y as f32, p.z as f32]);
                normals.push([n.x as f32, n.y as f32, n.z as f32]);
                id
            });
            indices.push(out_idx);
        }
    }

    let settings = UnwrapSettings {
        texels_per_unit: 0.0,
        max_size: resolution,
        padding,
        chart_iterations: 1,
        rotate_charts: true,
        single_page: true,
        ..Default::default()
    };
    let mesh = UnwrapMesh {
        positions,
        normals,
        indices,
    };
    let atlas = unwrap_with_options(std::slice::from_ref(&mesh), &settings)?;
    let am = &atlas.meshes[0];
    if am.indices.len() != solid.triangles.len() * 3 {
        return Err(format!(
            "xatlas unwrap: expected {} indices, got {}",
            solid.triangles.len() * 3,
            am.indices.len()
        ));
    }

    let inv_w = 1.0 / (atlas.width.max(1) as f64);
    let inv_h = 1.0 / (atlas.height.max(1) as f64);
    let mut corners: Vec<[DVec2; 3]> = Vec::with_capacity(solid.triangles.len());
    let mut uv_area = 0.0f64;
    let mut world_area = 0.0f64;

    let mut raw_to_chart: BTreeMap<u32, u32> = BTreeMap::new();
    let mut charts: Vec<u32> = Vec::with_capacity(solid.triangles.len());
    for (ti, tri) in solid.triangles.iter().enumerate() {
        let i0 = am.indices[ti * 3];
        let i1 = am.indices[ti * 3 + 1];
        let i2 = am.indices[ti * 3 + 2];
        let raw_chart = am.vertices[i0 as usize].chart;
        let next = raw_to_chart.len() as u32;
        let cid = *raw_to_chart.entry(raw_chart).or_insert(next);
        charts.push(cid);
        let to_uv = |idx: u32| {
            let v = am.vertices[idx as usize].uv;
            // Solid UVs use bottom-left origin; flip v from top-left atlas texels.
            DVec2::new(
                (f64::from(v[0]) * inv_w).clamp(0.0, 1.0),
                (1.0 - f64::from(v[1]) * inv_h).clamp(0.0, 1.0),
            )
        };
        let c = [to_uv(i0), to_uv(i1), to_uv(i2)];
        uv_area += (c[1] - c[0]).perp_dot(c[2] - c[0]).abs() * 0.5;
        let [p0, p1, p2] = tri.map(|v| solid.positions[v as usize]);
        world_area += (p1 - p0).cross(p2 - p0).length() * 0.5;
        corners.push(c);
    }
    let chart_count = raw_to_chart.len();
    let scale = if world_area > 0.0 && uv_area > 0.0 {
        (uv_area / world_area).sqrt()
    } else {
        0.0
    };

    Ok(Uvs {
        corners,
        charts,
        chart_count,
        scale,
    })
}

/// Simplifies `solid` using `meshopt_simplifyWithAttributes` with vertex
/// protection on UV, colour, surface and skin-weight boundaries, returning a
/// canonical [`Solid`] and a [`DecimateReport`].
fn decimate_solid_meshopt(solid: &Solid, d: &Decimate) -> Result<(Solid, DecimateReport), String> {
    let tris_before = solid.triangles.len();
    if tris_before == 0 {
        return Err("meshopt decimate: solid has no triangles".into());
    }
    if !(d.ratio.is_finite() && (0.0..=1.0).contains(&d.ratio)) {
        return Err("meshopt decimate: ratio must be in 0..=1".into());
    }
    if !(d.max_error.is_finite() && d.max_error >= 0.0) {
        return Err("meshopt decimate: max_error must be non-negative".into());
    }
    let target_tris = if d.target > 0 && d.ratio > 0.0 {
        d.target
            .min(((tris_before as f64) * d.ratio).round() as usize)
    } else if d.target > 0 {
        d.target
    } else if d.ratio > 0.0 {
        ((tris_before as f64) * d.ratio).round() as usize
    } else {
        return Err("meshopt decimate: give target or ratio".into());
    }
    .max(4)
    .min(tris_before);

    if target_tris >= tris_before {
        let mut out = solid.clone();
        let _ = out.canonicalize();
        return Ok((
            out,
            DecimateReport {
                triangles_before: tris_before,
                triangles: tris_before,
                target: target_tris,
                error: 0.0,
                uv_islands: 0,
                uv_charts: 0,
                folds_refused: 0,
                blocked: Blocked::default(),
            },
        ));
    }

    // Compute bounding-box diagonal (mm) for relative meshopt error conversion.
    let mut lo = DVec3::splat(f64::INFINITY);
    let mut hi = DVec3::splat(f64::NEG_INFINITY);
    for &p in &solid.positions {
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let diag = (hi - lo).length().max(1e-6);
    let target_error = if d.max_error > 0.0 {
        (d.max_error / diag).clamp(1e-5, 1.0) as f32
    } else {
        1.0f32
    };

    // Build attribute-split vertex stream so seams across normals, UVs, colours
    // and surfaces are represented as distinct wedges and protected.
    let (groups, group_normals) = og_shape_tools::surface::corner_normals(solid);
    let has_uvs = solid.uvs.is_some();
    let has_colors = solid.colors.is_some();

    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    struct VKey {
        pos: u32,
        norm: u32,
        uv: [u32; 2],
        col: [u32; 4],
        surface: u32,
    }

    struct VData {
        src_pos: u32,
        pos: [f32; 3],
        attrs: [f32; 9], // nx, ny, nz, u, v, r, g, b, a
        uv: DVec2,
        color: [f32; 4],
        surface: u32,
    }

    let mut map: BTreeMap<VKey, u32> = BTreeMap::new();
    let mut verts: Vec<VData> = Vec::new();
    let mut indices: Vec<u32> = Vec::with_capacity(tris_before * 3);
    let mut pos_wedges: BTreeMap<u32, u32> = BTreeMap::new();

    for (ti, tri) in solid.triangles.iter().enumerate() {
        let g = groups[ti];
        let surf = solid.surfaces[ti];
        for k in 0..3 {
            let vi = tri[k];
            let gi = g[k];
            let uv = solid.uvs.as_ref().map_or(DVec2::ZERO, |u| u[ti][k]);
            let col = solid
                .colors
                .as_ref()
                .map_or(og_shape::mesh::WHITE, |c| c[ti][k]);
            let key = VKey {
                pos: vi,
                norm: gi,
                uv: if has_uvs {
                    [(uv.x as f32 + 0.0).to_bits(), (uv.y as f32 + 0.0).to_bits()]
                } else {
                    [0, 0]
                },
                col: if has_colors && !d.cross_color_borders {
                    col.map(|c| (c + 0.0).to_bits())
                } else {
                    [0; 4]
                },
                surface: surf,
            };
            let id = *map.entry(key).or_insert_with(|| {
                let id = verts.len() as u32;
                let p = solid.positions[vi as usize];
                let n = group_normals[gi as usize];
                verts.push(VData {
                    src_pos: vi,
                    pos: [p.x as f32, p.y as f32, p.z as f32],
                    attrs: [
                        n.x as f32,
                        n.y as f32,
                        n.z as f32,
                        uv.x as f32,
                        uv.y as f32,
                        col[0],
                        col[1],
                        col[2],
                        col[3],
                    ],
                    uv,
                    color: col,
                    surface: surf,
                });
                *pos_wedges.entry(vi).or_insert(0) += 1;
                id
            });
            indices.push(id);
        }
    }

    let pos_buf: Vec<[f32; 3]> = verts.iter().map(|v| v.pos).collect();
    let attr_buf: Vec<[f32; 9]> = verts.iter().map(|v| v.attrs).collect();
    let mut locked: Vec<u8> = vec![0; verts.len()];
    // Protect seam wedges (meshopt_SimplifyVertex_Protect = 2) so UV/surface seams
    // preserve attribute continuity without locking them completely.
    for (i, v) in verts.iter().enumerate() {
        if pos_wedges.get(&v.src_pos).copied().unwrap_or(0) > 1 {
            locked[i] |= 2;
        }
    }
    if d.lock_border {
        let mut edge_counts: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for tri in solid.triangles.iter() {
            for k in 0..3 {
                let a = tri[k];
                let b = tri[(k + 1) % 3];
                *edge_counts.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        let mut border_pos: BTreeSet<u32> = BTreeSet::new();
        for ((a, b), c) in edge_counts {
            if c == 1 {
                border_pos.insert(a);
                border_pos.insert(b);
            }
        }
        for (i, v) in verts.iter().enumerate() {
            if border_pos.contains(&v.src_pos) {
                locked[i] |= 1;
            }
        }
    }

    let weights: [f32; 9] = [
        0.5,
        0.5,
        0.5,
        if has_uvs { 1.0 } else { 0.0 },
        if has_uvs { 1.0 } else { 0.0 },
        if has_colors { 0.5 } else { 0.0 },
        if has_colors { 0.5 } else { 0.0 },
        if has_colors { 0.5 } else { 0.0 },
        if has_colors { 0.25 } else { 0.0 },
    ];
    let mut options = meshopt::SimplifyOptions::Permissive | meshopt::SimplifyOptions::Sparse;
    if d.lock_border {
        options |= meshopt::SimplifyOptions::LockBorder;
    }

    let mut out_indices = vec![0u32; indices.len()];
    let mut achieved_error = 0.0f32;
    // SAFETY: `out_indices` has length `indices.len()`, `pos_buf`, `attr_buf`,
    // and `locked` all have length `verts.len()`, and `weights` has 9 f32s
    // matching `attr_buf`'s stride of `size_of::<[f32; 9]>()`.
    let out_count = unsafe {
        meshopt::ffi::meshopt_simplifyWithAttributes(
            out_indices.as_mut_ptr(),
            indices.as_ptr(),
            indices.len(),
            pos_buf.as_ptr().cast(),
            verts.len(),
            std::mem::size_of::<[f32; 3]>(),
            attr_buf.as_ptr().cast(),
            std::mem::size_of::<[f32; 9]>(),
            weights.as_ptr(),
            weights.len(),
            locked.as_ptr(),
            target_tris * 3,
            target_error,
            options.bits(),
            &mut achieved_error,
        )
    };
    out_indices.truncate(out_count);

    // Reconstruct Solid from surviving attribute-indexed triangles.
    let mut out = Solid {
        names: solid.names.clone(),
        ..Default::default()
    };
    let mut src_to_new_pos: BTreeMap<u32, u32> = BTreeMap::new();
    let mut new_weights: Vec<Weights> = Vec::new();
    let mut out_uvs: Vec<[DVec2; 3]> = Vec::new();
    let mut out_colors: Vec<CornerColors> = Vec::new();

    // The names a triangle takes: those the first face of its surface at its
    // first corner had. (Another surface that meets it there has its own.)
    let mut tags_at: BTreeMap<(u32, u32), &og_shape::mesh::Tags> = BTreeMap::new();
    for (ti, tri) in solid.triangles.iter().enumerate() {
        let tags = &solid.face_tags[ti];
        if !tags.is_empty() {
            for &vi in tri {
                tags_at.entry((vi, solid.surfaces[ti])).or_insert(tags);
            }
        }
    }

    for tri in out_indices.as_chunks::<3>().0 {
        let [a, b, c] = *tri;
        let va = &verts[a as usize];
        let vb = &verts[b as usize];
        let vc = &verts[c as usize];
        if va.src_pos == vb.src_pos || vb.src_pos == vc.src_pos || vc.src_pos == va.src_pos {
            continue;
        }
        let mut map_pos = |src_vi: u32| -> u32 {
            *src_to_new_pos.entry(src_vi).or_insert_with(|| {
                let id = out.positions.len() as u32;
                out.positions.push(solid.positions[src_vi as usize]);
                if let Some(skin) = &solid.skin {
                    new_weights.push(skin.weights[src_vi as usize]);
                }
                id
            })
        };
        let na = map_pos(va.src_pos);
        let nb = map_pos(vb.src_pos);
        let nc = map_pos(vc.src_pos);
        out.triangles.push([na, nb, nc]);
        out.surfaces.push(va.surface);
        let tags = tags_at.get(&(va.src_pos, va.surface));
        out.face_tags
            .push(tags.map_or_else(Default::default, |t| (*t).clone()));
        if has_uvs {
            out_uvs.push([va.uv, vb.uv, vc.uv]);
        }
        if has_colors {
            out_colors.push([va.color, vb.color, vc.color]);
        }
    }

    if out.triangles.is_empty() {
        return Err("meshopt decimate: produced an empty mesh".into());
    }
    if let Some(morphs) = &solid.morphs {
        let mut remap = vec![u32::MAX; solid.positions.len()];
        for (src, dst) in src_to_new_pos {
            remap[src as usize] = dst;
        }
        out.morphs = Some(morphs.remapped(&remap, out.positions.len()));
    }
    if has_uvs {
        out.uvs = Some(out_uvs);
    }
    if has_colors {
        out.colors = Some(out_colors);
    }
    if let Some(skin) = &solid.skin {
        out.skin = Some(Skin {
            bones: skin.bones.clone(),
            weights: new_weights,
        });
    }
    let _ = out.canonicalize();
    let tris_after = out.triangles.len();
    Ok((
        out,
        DecimateReport {
            triangles_before: tris_before,
            triangles: tris_after,
            target: target_tris,
            error: f64::from(achieved_error) * diag,
            uv_islands: 0,
            uv_charts: 0,
            folds_refused: 0,
            blocked: Blocked::default(),
        },
    ))
}

/// Select once from the original mesh so later levels don't switch algorithms.
pub fn lods(
    solid: &Solid,
    levels: &[Decimate],
    backend: Option<DecimateBackend>,
) -> Result<Vec<(Solid, DecimateReport)>, String> {
    if let Some(first) = levels.first()
        && !use_meshopt(solid, first, backend)
    {
        return og_shape_tools::lods(solid, levels).map_err(|e| e.to_string());
    }
    let total_in = solid.triangles.len();
    let mut out: Vec<(Solid, DecimateReport)> = Vec::with_capacity(levels.len());
    for d in levels {
        let target = if d.target > 0 {
            d.target
        } else {
            ((total_in as f64) * d.ratio).round() as usize
        }
        .max(4);
        let step = Decimate {
            target,
            ratio: 0.0,
            ..*d
        };
        let current = out.last().map_or(solid, |level| &level.0);
        let (next, mut report) = decimate_solid_meshopt(current, &step)?;
        report.triangles_before = total_in;
        out.push((next, report));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sphere(radius: f64) -> Solid {
        let mesh = og_shape::generators::icosahedron(radius, 8);
        let points: Vec<_> = mesh
            .positions
            .into_iter()
            .map(|p| DVec3::from(p.map(f64::from)))
            .collect();
        let mut sphere = og_shape::generators::hull::convex_hull(&points).expect("sphere");
        // The hull names each facet separately; a sphere has one smooth surface.
        sphere.surfaces.fill(0);
        sphere
    }

    #[test]
    fn xatlas_unwraps_sphere_with_bounded_uvs_and_high_coverage() {
        let mut s = sphere(100.0);
        let uvs = unwrap(
            &mut s,
            &Unwrap {
                resolution: 512,
                padding: 2.0,
                ..Default::default()
            },
            Some(UnwrapBackend::Xatlas),
        )
        .expect("xatlas unwrap");
        assert!(uvs.chart_count >= 1);
        assert_eq!(uvs.corners.len(), s.triangles.len());
        let m = og_shape_tools::measure(&s, &og_shape_tools::Measure::default());
        let uv_m = m.uv.expect("uv measures");
        assert_eq!(uv_m.outside, 0, "all xatlas UVs must stay inside [0, 1]^2");
        assert!(
            uv_m.coverage > 0.35,
            "xatlas coverage on sphere should be high, got {}",
            uv_m.coverage
        );
    }

    #[test]
    fn meshopt_decimates_sphere_preserving_uvs_and_reaching_target() {
        let mut s = sphere(100.0);
        unwrap(&mut s, &Unwrap::default(), Some(UnwrapBackend::Xatlas)).expect("unwrap");
        s.morphs = Some(og_shape::mesh::Morphs {
            targets: vec![og_shape::mesh::Morph {
                name: "expand".into(),
                deltas: s.positions.clone(),
                weight: 0.2,
            }],
        });
        let before = s.triangles.len();
        assert!(before > 1000);
        let (low, rep) = decimate_solid_meshopt(
            &s,
            &Decimate {
                ratio: 0.25,
                ..Default::default()
            },
        )
        .expect("meshopt decimate");
        assert_eq!(rep.triangles_before, before);
        assert!(
            low.triangles.len() < before / 2,
            "expected significant reduction: {} -> {}",
            before,
            low.triangles.len()
        );
        assert_eq!(low.uvs.as_ref().map(Vec::len), Some(low.triangles.len()));
        assert_eq!(low.morphs.unwrap().targets[0].deltas, low.positions);
    }
}
