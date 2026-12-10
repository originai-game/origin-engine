//! Tilemap layer extraction, chunk mesh caching, and planar orthographic
//! viewport chunk culling.

use super::*;

/// A tile layer's chunks as drawn: the map and tileset texture size they
/// were built for, each chunk of the grid with the generation it was built
/// at (`MapState::chunk_version`; `None` empty), and the layer's list of
/// the non-empty ones, made again only when one of them changed.
pub(super) struct TileCache {
    map: Arc<MapAsset>,
    size: (u32, u32),
    chunks: Vec<(Option<u64>, Option<Arc<og_render::TileChunk>>)>,
    drawn: Arc<Vec<Arc<og_render::TileChunk>>>,
    /// Last chunk rectangle drawn (`None` = whole map); avoids rebuilding
    /// `drawn` when neither visible chunks nor chunk versions changed.
    drawn_rect: Option<(u32, u32, u32, u32)>,
}

pub(super) fn tile_layers(
    world: &World,
    rs: &mut RenderState,
    feel: &Feel,
    r: &Records,
    h: &mut Hierarchy,
    now: f64,
    light_masks: &IdMap<u64, u32>,
) {
    let rows = column_rows(world, &r.tilemap.1);
    if rows.is_empty() {
        return;
    }
    let tiles = lock(&feel.tiles);
    let cam = rs.scene.frame.camera.position;
    let RenderState {
        scene,
        feel: fr,
        textures,
        art,
        notes,
        ids,
        ..
    } = rs;
    let mut keep = BTreeSet::new();
    for (e, v) in rows.iter() {
        if !on(&v, &r.slots.tilemap.visible, true) {
            continue;
        }
        let (Some(live), map) = (
            tiles.live.get(&e),
            v.num(&r.slots.tilemap.map).map_or(0, |x| x as u64),
        ) else {
            continue;
        };
        if live.map != map {
            continue;
        }
        let Some(asset) = tiles.maps.get(&map) else {
            continue;
        };
        let matrix = h.world_of(e);
        let axes = [matrix.x_axis.truncate(), matrix.y_axis.truncate()];
        let mut origin = matrix.w_axis.truncate();
        let parallax = v2_of(&v, &r.slots.tilemap.parallax, Vec2::ONE);
        if parallax != Vec2::ONE {
            origin.x += cam.x * (1.0 - parallax.x);
            origin.y += cam.y * (1.0 - parallax.y);
        }
        let tint = rgb_of(&v, &r.slots.tilemap.color, Vec3::ONE);
        let opacity = f(&v, &r.slots.tilemap.opacity, 1.0);
        let base = v.int(&r.slots.tilemap.layer).unwrap_or(-10) as i32;
        // A palette swap of every layer (Tilemap.palette).
        let palette = v
            .num(&r.slots.tilemap.palette)
            .and_then(super::assets::index_of)
            .and_then(|i| textures.get(i).copied());
        let row = v.uint(&r.slots.tilemap.palette_row).unwrap_or(0) as u32;
        let (cw, ch) = live.state.chunks();
        let world_size = asset.asset.world_size();
        for (li, layer) in asset.asset.layers.iter().enumerate() {
            if !layer.visible {
                continue;
            }
            let Some(Some(ti)) = asset.textures.get(layer.tileset as usize) else {
                continue;
            };
            let Some(&texture) = textures.get(*ti) else {
                continue;
            };
            let Some((tw, th)) = scene.texture_size(texture) else {
                continue;
            };
            keep.insert((e, li));
            let n = (cw * ch) as usize;
            let cache = fr.tiles.entry((e, li)).or_insert_with(|| TileCache {
                map: asset.clone(),
                size: (tw, th),
                chunks: Vec::new(),
                drawn: Arc::default(),
                drawn_rect: None,
            });
            // Another map or tileset size: every chunk is built again.
            if !Arc::ptr_eq(&cache.map, asset) || cache.size != (tw, th) || cache.chunks.len() != n
            {
                cache.map = asset.clone();
                cache.size = (tw, th);
                cache.chunks = vec![(None, None); n];
                cache.drawn_rect = None;
            }
            let p = layer.parallax;
            let at = origin
                + axes[0] * layer.offset.x
                + axes[1] * layer.offset.y
                + Vec3::new(cam.x * (1.0 - p.x), cam.y * (1.0 - p.y), 0.0);
            // Viewport chunk culling for planar 2D orthographic non-repeating layers.
            let layer_base =
                origin.truncate() + Vec2::new(cam.x * (1.0 - p.x), cam.y * (1.0 - p.y));
            let cull_rect = if !layer.repeat_x
                && !layer.repeat_y
                && let Some((v_min, v_max)) = ortho_cull_bounds(
                    &scene.frame.camera,
                    scene.frame.shake,
                    fr.last_aspect,
                    axes,
                    layer_base,
                ) {
                let mut rect: Option<(u32, u32, u32, u32)> = None;
                for (cx, cy) in og_tilemap::chunks_in(&live.state, li, v_min, v_max) {
                    rect = Some(match rect {
                        None => (cx, cy, cx, cy),
                        Some((x0, y0, x1, y1)) => (x0.min(cx), y0.min(cy), x1.max(cx), y1.max(cy)),
                    });
                }
                Some(rect)
            } else {
                None
            };
            // Only the visible chunks whose generation moved are built again.
            let mut changed = false;
            match cull_rect {
                Some(None) => {
                    if !cache.drawn.is_empty() || cache.drawn_rect.is_some() {
                        cache.drawn = Arc::default();
                        cache.drawn_rect = None;
                    }
                }
                Some(Some(rect @ (cx0, cy0, cx1, cy1))) => {
                    for cy in cy0..=cy1 {
                        for cx in cx0..=cx1 {
                            let at_idx = (cy * cw + cx) as usize;
                            let version = live.state.chunk_version(li, cx, cy);
                            if cache.chunks[at_idx].0 == Some(version) {
                                continue;
                            }
                            cache.chunks[at_idx] = (
                                Some(version),
                                tile_chunk(&live.state, li, cx, cy, tw, th).map(Arc::new),
                            );
                            changed = true;
                        }
                    }
                    if changed || cache.drawn_rect != Some(rect) {
                        let mut visible = Vec::new();
                        for cy in cy0..=cy1 {
                            for cx in cx0..=cx1 {
                                if let Some(c) = &cache.chunks[(cy * cw + cx) as usize].1 {
                                    visible.push(c.clone());
                                }
                            }
                        }
                        cache.drawn = Arc::new(visible);
                        cache.drawn_rect = Some(rect);
                    }
                }
                None => {
                    for cy in 0..ch {
                        for cx in 0..cw {
                            let at_idx = (cy * cw + cx) as usize;
                            let version = live.state.chunk_version(li, cx, cy);
                            if cache.chunks[at_idx].0 == Some(version) {
                                continue;
                            }
                            cache.chunks[at_idx] = (
                                Some(version),
                                tile_chunk(&live.state, li, cx, cy, tw, th).map(Arc::new),
                            );
                            changed = true;
                        }
                    }
                    if changed || cache.drawn_rect.is_some() {
                        cache.drawn =
                            Arc::new(cache.chunks.iter().filter_map(|c| c.1.clone()).collect());
                        cache.drawn_rect = None;
                    }
                }
            }
            let chunks = cache.drawn.clone();
            let texture = match palette {
                Some(p) => super::art::paletted(scene, (&mut *art, &mut *notes), texture, p, row),
                None => texture,
            };
            ids.tile_layers.push(e);
            scene.sprite.tile_layers.push(og_render::TileLayer {
                texture,
                chunks,
                origin: at,
                axes,
                layer: base + layer.z,
                color: [tint.x, tint.y, tint.z, opacity * layer.opacity],
                repeat: [
                    layer.repeat_x.then_some(world_size.x),
                    layer.repeat_y.then_some(world_size.y),
                ],
                time: now as f32,
                lit: layer.lit,
                light_mask: light_masks.get(&e).copied().unwrap_or(1),
            });
        }
    }
    fr.tiles.retain(|k, _| keep.contains(k));
}

/// Projects the viewport corners of a planar orthographic camera (including
/// camera roll and screen shake) into a tilemap layer's local XY space.
/// Returns `None` for perspective, degenerate, or tilted 3D orthographic
/// cameras so callers fall back to drawing all chunks without aggressive culling.
// Rendering only: viewport chunk culling never feeds back into simulation.
#[allow(clippy::disallowed_methods)]
pub(super) fn ortho_cull_bounds(
    camera: &og_render::Camera,
    shake: og_render::CameraShake,
    aspect: f32,
    axes: [Vec3; 2],
    layer_base: Vec2,
) -> Option<(Vec2, Vec2)> {
    let og_render::Projection::Orthographic { height } = camera.projection else {
        return None;
    };
    if !height.is_finite() || height <= 0.0 {
        return None;
    }
    if axes[0].z.abs() >= 1e-4 || axes[1].z.abs() >= 1e-4 {
        return None;
    }
    let ax0 = axes[0].truncate();
    let ax1 = axes[1].truncate();
    let det = ax0.x * ax1.y - ax0.y * ax1.x;
    if det.abs() <= 1e-6 {
        return None;
    }
    let forward = (camera.target - camera.position).normalize_or(Vec3::NEG_Z);
    let base_right = forward.cross(camera.up).normalize_or(Vec3::X);
    let base_up = base_right.cross(forward).normalize_or(Vec3::Y);
    let roll = Quat::from_axis_angle(forward, shake.roll_degrees.to_radians());
    let cam_rot = glam::Quat::from_mat3(&glam::Mat3::from_cols(
        roll * base_right,
        roll * base_up,
        -forward,
    ));
    if (cam_rot * Vec3::Z).z.abs() <= 0.999 {
        return None;
    }
    let aspect = if aspect > 0.0 && aspect.is_finite() {
        aspect
    } else {
        16.0 / 9.0
    };
    let half_h = height * 0.5;
    let half_w = half_h * aspect;
    let cam_center = (camera.position
        + (base_right * shake.offset.x + base_up * shake.offset.y) * height)
        .truncate();
    let right = (cam_rot * Vec3::X).truncate();
    let up = (cam_rot * Vec3::Y).truncate();
    let inv_det = 1.0 / det;
    let mut v_min = Vec2::splat(f32::INFINITY);
    let mut v_max = Vec2::splat(f32::NEG_INFINITY);
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let corner = cam_center + right * (sx * half_w) + up * (sy * half_h);
        let d = corner - layer_base;
        let local = Vec2::new(
            (d.x * ax1.y - d.y * ax1.x) * inv_det,
            (ax0.x * d.y - ax0.y * d.x) * inv_det,
        );
        v_min = v_min.min(local);
        v_max = v_max.max(local);
    }
    Some((v_min, v_max))
}

/// Chunk (cx, cy) of `state`'s layer `layer` as drawn from a tileset
/// texture of `tw` x `th` texels (`None` when it has no tiles).
fn tile_chunk(
    state: &og_tilemap::MapState,
    layer: usize,
    cx: u32,
    cy: u32,
    tw: u32,
    th: u32,
) -> Option<og_render::TileChunk> {
    let q = og_tilemap::chunk_quads(state, layer, cx, cy, tw, th);
    if q.quads.is_empty() {
        return None;
    }
    let mut min = Vec2::splat(f32::MAX);
    let mut max = Vec2::splat(f32::MIN);
    for t in &q.quads {
        min = min.min(t.min);
        max = max.max(t.min + t.size);
    }
    Some(og_render::TileChunk {
        min,
        max,
        quads: q
            .quads
            .iter()
            .map(|t| og_render::TileQuad {
                min: t.min,
                size: t.size,
                uv: t.uv,
                diagonal: t.diagonal,
            })
            .collect(),
        animated: q
            .animated
            .iter()
            .map(|a| og_render::TileAnimation {
                quad: a.quad,
                uvs: a.frames.clone(),
                durations: a.durations.clone(),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ortho_cull_bounds_handles_unrotated_rotated_and_tilted_cameras() {
        let axes = [Vec3::X, Vec3::Y];
        let cam = og_render::Camera::orthographic_2d(Vec2::ZERO, 10.0);

        // Unrotated 2D orthographic camera (aspect 2.0 -> half_w = 10, half_h = 5).
        let (lo, hi) = ortho_cull_bounds(
            &cam,
            og_render::CameraShake::default(),
            2.0,
            axes,
            Vec2::ZERO,
        )
        .expect("planar ortho should cull");
        assert!((lo - Vec2::new(-10.0, -5.0)).length() < 1e-4, "lo={lo:?}");
        assert!((hi - Vec2::new(10.0, 5.0)).length() < 1e-4, "hi={hi:?}");

        // 45-degree rolled 2D camera (via shake roll): rotated viewport corners
        // extend to (half_w + half_h) * cos(45°) = 15 / sqrt(2) ~= 10.6066 on both axes.
        let shake = og_render::CameraShake {
            offset: Vec2::new(0.1, 0.0), // +1.0 in X (0.1 * height=10)
            roll_degrees: 45.0,
        };
        let (rlo, rhi) = ortho_cull_bounds(&cam, shake, 2.0, axes, Vec2::ZERO)
            .expect("rolled planar ortho should cull");
        let reach = 15.0 * std::f32::consts::FRAC_1_SQRT_2;
        assert!(
            (rlo - Vec2::new(1.0 - reach, -reach)).length() < 1e-3,
            "rlo={rlo:?}"
        );
        assert!(
            (rhi - Vec2::new(1.0 + reach, reach)).length() < 1e-3,
            "rhi={rhi:?}"
        );

        // 90-degree rolled camera via camera.up = Vec3::X swaps width and height.
        let mut rolled_cam = cam;
        rolled_cam.up = Vec3::X;
        let (qlo, qhi) = ortho_cull_bounds(
            &rolled_cam,
            og_render::CameraShake::default(),
            2.0,
            axes,
            Vec2::ZERO,
        )
        .expect("90-deg rolled planar ortho should cull");
        assert!(
            (qlo - Vec2::new(-5.0, -10.0)).length() < 1e-4,
            "qlo={qlo:?}"
        );
        assert!((qhi - Vec2::new(5.0, 10.0)).length() < 1e-4, "qhi={qhi:?}");

        // Tilted 3D orthographic camera must fall back to None (no aggressive cull).
        let tilted = og_render::Camera {
            position: Vec3::new(10.0, 10.0, 10.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            projection: og_render::Projection::Orthographic { height: 10.0 },
            ..og_render::Camera::default()
        };
        assert!(
            ortho_cull_bounds(
                &tilted,
                og_render::CameraShake::default(),
                2.0,
                axes,
                Vec2::ZERO,
            )
            .is_none(),
            "tilted 3D ortho camera must not aggressively cull"
        );
    }
}
