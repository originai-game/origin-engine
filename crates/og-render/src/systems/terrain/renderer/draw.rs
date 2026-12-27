//! Drawing a terrain's levels.

use super::*;
use crate::gpu::bundle::Encode;

/// The prepass attachments a camera drawing these terrains needs.
pub(crate) fn depth_needs(draws: &[TerrainDraw]) -> crate::Caps {
    if draws.first().is_some_and(|d| d.shares_prepass_depth) {
        crate::Caps::MRT
    } else {
        crate::Caps::NONE
    }
}

impl TerrainRenderer {
    /// A camera without a full prepass borrows the same colour attachments
    /// for each face. Only the camera's own depth survives the pass.
    pub(crate) fn depth_colors(
        &self,
        device: &wgpu::Device,
        size: wgpu::Extent3d,
    ) -> [wgpu::TextureView; 4] {
        let mut cache = self.depth_targets.borrow_mut();
        if let Some(views) = cache.as_ref()
            && views[0].texture().size() == size
        {
            return views.clone();
        }
        cache
            .insert(DEPTH_FORMATS.map(|format| {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some("terrain depth scratch"),
                        size,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                            | wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    })
                    .create_view(&Default::default())
            }))
            .clone()
    }
}

/// Bakes the far albedo of the tiles that need it ([`encode_far`]) and
/// fills each terrain's corner cache for this frame (`terrain_corners.wgsl`):
/// every level's corners, before any pass draws them. Terrains whose inputs
/// did not change since the last frame keep their cached corners.
pub(crate) fn encode_corners(
    encoder: &mut crate::Encoder,
    draws: &[TerrainDraw],
    terrain: &mut TerrainRenderer,
) {
    terrain.unwritten = false;
    let passes = &terrain.passes;
    if !draws
        .iter()
        .any(|d| d.corners_dirty_mask != 0 || d.far_bake.is_some())
    {
        return;
    }
    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
        label: Some("terrain corners"),
        timestamp_writes: None,
    });
    encode_far(&mut pass, draws, &terrain.far.pipeline);
    for d in draws {
        if d.corners_dirty_mask == 0 {
            continue;
        }
        pass.set_pipeline(passes.corners.wait());
        pass.set_bind_group(0, &d.corners_write, &[]);
        for (k, l) in d.levels.iter().enumerate() {
            if (d.corners_dirty_mask & (1u32 << k)) == 0 {
                continue;
            }
            pass.set_bind_group(1, &d.group, &[l.offset]);
            pass.dispatch_workgroups(d.corner_count.div_ceil(64), 1, 1);
        }
    }
}

/// Draws the levels of `draws` that touch `frustum`, each level's blocks
/// culled by their boxes (group 1: the terrain; group 0 bound by the
/// caller). Returns (draws, triangles).
pub(crate) fn draw_levels(
    pass: &mut impl Encode,
    draws: &[TerrainDraw],
    passes: &TerrainPasses,
    indices: &wgpu::Buffer,
    which: TerrainPass,
    frustum: &crate::frame::Frustum,
) -> (u32, u64) {
    let mut calls = 0;
    let mut triangles = 0;
    for d in draws {
        if matches!(which, TerrainPass::Shadow) && !d.cast_shadows {
            continue;
        }
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        let h = usize::from(d.has_holes);
        let m = usize::from(d.mirrored);
        let [Some(plain), Some(marked)] = d.features.map(|features| match which {
            TerrainPass::Lit => passes.lit_for(d.has_holes, m).get(features),
            TerrainPass::Prepass => passes.prepass[h][m].get(features),
            TerrainPass::Shadow => passes.shadow[h].get(),
        }) else {
            continue;
        };
        pass.set_pipeline(plain);
        pass.set_bind_group(2, &d.corners, &[]);
        for l in &d.levels {
            if !frustum.intersects_sphere(l.center, l.radius) {
                continue;
            }
            let [runs, pressed] = l
                .blocks
                .each_ref()
                .map(|blocks| visible_ranges(blocks, |lo, hi| frustum.intersects_box(lo, hi)));
            if runs.is_empty() && pressed.is_empty() {
                continue;
            }
            pass.set_bind_group(1, &d.group, &[l.offset]);
            let mut draw = |pass: &mut _, r: std::ops::Range<u32>| {
                triangles += (r.len() / 3) as u64;
                Encode::draw_indexed(pass, r, 0, 0..1);
                calls += 1;
            };
            for r in runs.into_iter().chain(l.skirt.clone()) {
                draw(pass, r);
            }
            if !pressed.is_empty() {
                pass.set_pipeline(marked);
                for r in pressed {
                    draw(pass, r);
                }
                pass.set_pipeline(plain);
            }
        }
        // Its stamps, with its group (the level slot unread) and theirs.
        let Some(stamp_group) = &d.stamp_group else {
            continue;
        };
        // Which stamp pipeline is bound, once one is.
        let mut bound = None;
        for st in &d.stamps {
            if (matches!(which, TerrainPass::Shadow) && !st.cast_shadows)
                || !frustum.intersects_sphere(st.center, st.radius)
            {
                continue;
            }
            let kind = [st.aged, st.mirrored].map(usize::from);
            if bound != Some(kind) {
                let [a, m] = kind;
                let Some(pipeline) = (match which {
                    TerrainPass::Lit => passes.stamp_lit[a][m].get(d.features[0]),
                    TerrainPass::Prepass => passes.stamp_prepass[a][m].get(d.features[0]),
                    TerrainPass::Shadow => passes.stamp_shadow.get(),
                }) else {
                    continue;
                };
                pass.set_pipeline(pipeline);
                if bound.is_none() {
                    pass.set_bind_group(1, &d.group, &[0]);
                }
                bound = Some(kind);
            }
            pass.set_bind_group(2, stamp_group, &[st.offset]);
            pass.set_vertex_buffer(0, st.vertices.slice(..));
            pass.set_index_buffer(st.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..st.count, 0, 0..1);
            calls += 1;
            triangles += (st.count / 3) as u64;
        }
    }
    (calls, triangles)
}
