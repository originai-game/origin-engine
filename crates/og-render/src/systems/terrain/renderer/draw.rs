//! Drawing a terrain's levels.

use super::*;
use crate::gpu::bundle::Encode;

/// Bakes the far albedo of the tiles that need it ([`encode_far`]) and
/// fills each terrain's corner cache for this frame (`terrain_corners.wgsl`):
/// every level's corners, before any pass draws them. Terrains whose inputs
/// did not change since the last frame keep their cached corners.
pub(crate) fn encode_corners(encoder: &mut crate::Encoder, draws: &[TerrainDraw]) {
    if !draws
        .iter()
        .any(|d| d.corners_dirty || d.far_bake.is_some())
    {
        return;
    }
    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
        label: Some("terrain corners"),
        timestamp_writes: None,
    });
    encode_far(&mut pass, draws);
    for d in draws {
        if !d.corners_dirty {
            continue;
        }
        pass.set_pipeline(d.passes.corners.wait());
        pass.set_bind_group(0, &d.corners_write, &[]);
        for l in &d.levels {
            pass.set_bind_group(1, &d.group, &[l.offset]);
            pass.dispatch_workgroups(d.corner_count.div_ceil(64), 1, 1);
        }
    }
}

/// Draws the levels of `draws` that touch `frustum`, each level's blocks
/// culled by their boxes (group 1: the terrain;
/// group 0 bound by the caller, or per level the reflection probe's frame
/// group `probes` picks: probe_select.rs). Returns (draws, triangles).
pub(crate) fn draw_levels(
    pass: &mut impl Encode,
    draws: &[TerrainDraw],
    indices: &wgpu::Buffer,
    which: TerrainPass,
    frustum: &crate::frame::Frustum,
    mut probes: Option<&mut crate::probe_select::Binder>,
) -> (u32, u64) {
    let mut calls = 0;
    let mut triangles = 0;
    for d in draws {
        if matches!(which, TerrainPass::Shadow) && !d.cast_shadows {
            continue;
        }
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        // Each terrain's own pipeline: with the hole test or without.
        let Some(pipeline) = (match which {
            TerrainPass::Lit => d.passes.lit[usize::from(d.mirrored)].get(d.features),
            TerrainPass::Prepass => d.passes.prepass[usize::from(d.mirrored)].get(d.features),
            TerrainPass::Shadow => d.passes.shadow.get(),
        }) else {
            continue;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(2, &d.corners, &[]);
        for l in &d.levels {
            if !frustum.intersects_sphere(l.center, l.radius) {
                continue;
            }
            let runs = visible_ranges(&l.blocks, |lo, hi| frustum.intersects_box(lo, hi));
            if runs.is_empty() {
                continue;
            }
            if let Some(b) = probes.as_deref_mut() {
                b.at(pass, l.center, l.radius);
            }
            pass.set_bind_group(1, &d.group, &[l.offset]);
            for r in runs.into_iter().chain(l.skirt.clone()) {
                triangles += (r.len() / 3) as u64;
                pass.draw_indexed(r, 0, 0..1);
                calls += 1;
            }
        }
        // Its stamps, with its group (the level slot unread) and theirs.
        let Some(stamp_group) = &d.stamp_group else {
            continue;
        };
        // The facing of the stamp pipeline bound, once one is.
        let mut bound = None;
        for st in &d.stamps {
            if (matches!(which, TerrainPass::Shadow) && !st.cast_shadows)
                || !frustum.intersects_sphere(st.center, st.radius)
            {
                continue;
            }
            if bound != Some(st.mirrored) {
                let m = usize::from(st.mirrored);
                let Some(pipeline) = (match which {
                    TerrainPass::Lit => d.passes.stamp_lit[m].get(d.features),
                    TerrainPass::Prepass => d.passes.stamp_prepass[m].get(d.features),
                    TerrainPass::Shadow => d.passes.stamp_shadow.get(),
                }) else {
                    continue;
                };
                pass.set_pipeline(pipeline);
                if bound.is_none() {
                    pass.set_bind_group(1, &d.group, &[0]);
                }
                bound = Some(st.mirrored);
            }
            if let Some(b) = probes.as_deref_mut() {
                b.at(pass, st.center, st.radius);
            }
            pass.set_bind_group(2, stamp_group, &[st.offset]);
            pass.set_vertex_buffer(0, st.vertices.slice(..));
            pass.set_index_buffer(st.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..st.count, 0, 0..1);
            calls += 1;
            triangles += (st.count / 3) as u64;
        }
    }
    if let Some(b) = probes {
        b.reset(pass);
    }
    (calls, triangles)
}
