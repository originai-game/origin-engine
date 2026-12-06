//! Single-source tilemap collision geometry: per-cell polygons, chunk-local
//! planar union outlines, and cell blocking queries. Tile polygons are split
//! at their intersections; edges inside the union are discarded, including
//! shared edges across chunk borders. No triangles or synthetic chunk walls.

use super::*;
use crate::map::FLIP_DIAGONAL;

#[derive(Clone, Debug, PartialEq)]
pub struct MapOutline {
    pub positions: Vec<Vec2>,
    pub segments: Vec<[u32; 2]>,
    pub layers: u32,
    pub mask: u32,
}

fn inside(p: Vec2, polygon: &[Vec2]) -> bool {
    let mut odd = false;
    for (&a, &b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y) {
            odd = !odd;
        }
    }
    odd
}

fn polygon_area2(polygon: &[Vec2]) -> f32 {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(a, b)| a.perp_dot(*b))
        .sum()
}

fn segments_intersect(a: Vec2, b: Vec2, c: Vec2, d: Vec2, eps: f32) -> bool {
    let r = b - a;
    let s = d - c;
    let den = r.perp_dot(s);
    if den.abs() > eps * eps {
        let t = (c - a).perp_dot(s) / den;
        let u = (c - a).perp_dot(r) / den;
        (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)
    } else if (c - a).perp_dot(r).abs() <= eps * r.length().max(eps) {
        let len2 = r.length_squared();
        if len2 <= eps * eps {
            return false;
        }
        let t0 = (c - a).dot(r) / len2;
        let t1 = (d - a).dot(r) / len2;
        t0.min(t1) <= 1.0 && t0.max(t1) >= 0.0
    } else {
        false
    }
}

fn polygons_overlap(a: &[Vec2], b: &[Vec2], eps: f32) -> bool {
    if a.len() < 3 || b.len() < 3 || polygon_area2(b).abs() <= eps * eps {
        return false;
    }
    if a.iter().any(|&p| inside(p, b)) || b.iter().any(|&p| inside(p, a)) {
        return true;
    }
    for (&a0, &a1) in a.iter().zip(a.iter().cycle().skip(1)) {
        for (&b0, &b1) in b.iter().zip(b.iter().cycle().skip(1)) {
            if segments_intersect(a0, a1, b0, b1, eps) {
                return true;
            }
        }
    }
    false
}

/// Collision polygons of cell `(x, y)` on `layer` in map-local world
/// coordinates (including the layer's offset), handling `d.polygons`,
/// `Collision::Full`, `Collision::Rect`, `FLIP_X`, `FLIP_Y` and
/// `FLIP_DIAGONAL` consistently. Does not gate on `layer.collision` so
/// callers querying explicitly named layers (such as navigation) share the
/// exact same geometry.
pub fn cell_polygons(state: &MapState, layer: usize, x: u32, y: u32) -> Vec<Vec<Vec2>> {
    let Some(l) = state.asset.layers.get(layer) else {
        return Vec::new();
    };
    let Some(ts) = state.tileset(layer) else {
        return Vec::new();
    };
    let Some((tile, fx, fy)) = state.tile(layer, x, y) else {
        return Vec::new();
    };
    let size = state.asset.tile_size();
    let px = state.asset.unit / state.asset.tile_width_px.max(1) as f32;
    let (tw, th) = (ts.tile_width as f32, ts.tile_height as f32);
    let ortho = state.asset.orientation == Orientation::Orthogonal;
    // Tileset pixels to world: an orthogonal tile fills its cell, as
    // chunk_quads draws it, whatever its pixel size (a conformed atlas has
    // fewer); off the grid, map pixels.
    let scale = if ortho {
        size / Vec2::new(tw.max(1.0), th.max(1.0))
    } else {
        Vec2::splat(px)
    };
    let centre = cell_center(&state.asset, x, y) + l.offset;
    let mut polys = Vec::new();
    let def = ts.tiles.get(&tile);
    let mut shapes = def.map_or_else(Vec::new, |d| d.polygons.clone());
    match ts.collision(tile) {
        Some(Collision::Full) if !ortho => {
            let corners: &[[f32; 2]] = match state.asset.orientation {
                Orientation::Hexagonal { flat: false } => &[
                    [0.0, 0.5],
                    [-0.5, 0.25],
                    [-0.5, -0.25],
                    [0.0, -0.5],
                    [0.5, -0.25],
                    [0.5, 0.25],
                ],
                Orientation::Hexagonal { flat: true } => &[
                    [0.5, 0.0],
                    [0.25, 0.5],
                    [-0.25, 0.5],
                    [-0.5, 0.0],
                    [-0.25, -0.5],
                    [0.25, -0.5],
                ],
                _ => &[[0.5, 0.0], [0.0, 0.5], [-0.5, 0.0], [0.0, -0.5]],
            };
            polys.push(
                corners
                    .iter()
                    .map(|&p| centre + Vec2::from(p) * size)
                    .collect(),
            );
        }
        Some(Collision::Full) => {
            shapes.push(vec![[0.0, 0.0], [tw, 0.0], [tw, th], [0.0, th]]);
        }
        Some(Collision::Rect { x, y, w, h }) => {
            shapes.push(vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]);
        }
        None => {}
    }
    let diagonal =
        state.layers[layer].resolved[(y * state.asset.width + x) as usize] & FLIP_DIAGONAL != 0;
    let top_left = if ortho {
        Vec2::new(x as f32 * size.x, -(y as f32 * size.y)) + l.offset
    } else {
        centre + Vec2::new(-tw * px * 0.5, -size.y * 0.5 + th * px)
    };
    for shape in shapes {
        let polygon: Vec<Vec2> = shape
            .into_iter()
            .map(|[mut rx, mut ry]| {
                if diagonal {
                    (rx, ry) = (ry * tw / th, rx * th / tw);
                }
                if fx {
                    rx = tw - rx;
                }
                if fy {
                    ry = th - ry;
                }
                top_left + Vec2::new(rx, -ry) * scale
            })
            .collect();
        polys.push(polygon);
    }
    polys
}

/// Owned cells of chunk `(cx, cy)` on collision `layer` that carry collision
/// polygons, in row-major cell order.
pub fn chunk_cell_polygons(
    state: &MapState,
    layer: usize,
    cx: u32,
    cy: u32,
) -> Vec<(u32, u32, Vec<Vec<Vec2>>)> {
    let Some(l) = state.asset.layers.get(layer) else {
        return Vec::new();
    };
    if !l.collision || state.tileset(layer).is_none() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for y in cy * CHUNK..((cy + 1) * CHUNK).min(state.asset.height) {
        for x in cx * CHUNK..((cx + 1) * CHUNK).min(state.asset.width) {
            let polys = cell_polygons(state, layer, x, y);
            if !polys.is_empty() {
                out.push((x, y, polys));
            }
        }
    }
    out
}

/// Collision polygons in map-local coordinates, in cell order. The bool
/// says this chunk owns the polygon; neighbours in the authored overhang
/// halo participate in boundary unions but do not emit duplicate surfaces.
pub fn chunk_polygons(state: &MapState, layer: usize, cx: u32, cy: u32) -> Vec<(bool, Vec<Vec2>)> {
    let Some(l) = state.asset.layers.get(layer) else {
        return Vec::new();
    };
    if !l.collision {
        return Vec::new();
    }
    let Some(ts) = state.tileset(layer) else {
        return Vec::new();
    };
    let ortho = state.asset.orientation == Orientation::Orthogonal;
    let mut polys = Vec::new();
    // Tiled allows overhangs. Derive the halo from authored bounds instead
    // of scanning the map or assuming every polygon fits within its tile.
    let halo = ts.collision_halo() * if ortho { 1 } else { 2 };
    let (hx, hy) = (halo, halo);
    for y in (cy * CHUNK).saturating_sub(hy)..((cy + 1) * CHUNK + hy).min(state.asset.height) {
        for x in (cx * CHUNK).saturating_sub(hx)..((cx + 1) * CHUNK + hx).min(state.asset.width) {
            let owned = x / CHUNK == cx && y / CHUNK == cy;
            for polygon in cell_polygons(state, layer, x, y) {
                polys.push((owned, polygon));
            }
        }
    }
    polys
}

/// Planar union boundary of `polys`. Polygons with `owned == false`
/// participate in interior-edge cancellation without emitting edges of
/// their own.
pub fn polygon_outline(
    polys: &[(bool, Vec<Vec2>)],
    eps: f32,
    layers: u32,
    mask: u32,
) -> MapOutline {
    let mut out = MapOutline {
        positions: Vec::new(),
        segments: Vec::new(),
        layers,
        mask,
    };
    let mut emitted = std::collections::BTreeSet::new();
    for (owned, poly) in polys {
        for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
            let d = b - a;
            let len = d.length();
            if len <= eps {
                continue;
            }
            let mut cuts = vec![0.0, 1.0];
            for (_, q) in polys {
                for (&c, &e) in q.iter().zip(q.iter().cycle().skip(1)) {
                    let v = e - c;
                    let den = d.perp_dot(v);
                    if den.abs() > eps * eps {
                        let t = (c - a).perp_dot(v) / den;
                        let u = (c - a).perp_dot(d) / den;
                        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                            cuts.push(t);
                        }
                    } else if (c - a).perp_dot(d).abs() <= eps * len {
                        for p in [c, e] {
                            let t = (p - a).dot(d) / d.length_squared();
                            if (0.0..=1.0).contains(&t) {
                                cuts.push(t);
                            }
                        }
                    }
                }
            }
            cuts.sort_by(f32::total_cmp);
            cuts.dedup();
            let normal = Vec2::new(-d.y, d.x) * (eps / len);
            for t in cuts.windows(2) {
                let mid = a + d * ((t[0] + t[1]) * 0.5);
                let left = polys.iter().any(|(_, p)| inside(mid + normal, p));
                let right = polys.iter().any(|(_, p)| inside(mid - normal, p));
                if left == right {
                    continue;
                }
                let (p, q) = if right {
                    (a + d * t[0], a + d * t[1])
                } else {
                    (a + d * t[1], a + d * t[0])
                };
                if p.distance_squared(q) <= eps * eps {
                    continue;
                }
                let key = (
                    p.to_array().map(f32::to_bits),
                    q.to_array().map(f32::to_bits),
                );
                if !emitted.insert(key) {
                    continue;
                }
                if !owned {
                    continue;
                }
                let n = out.positions.len() as u32;
                out.positions.extend([p, q]);
                out.segments.push([n, n + 1]);
            }
        }
    }
    out
}

/// Map collision owned by this chunk. Other chunks' polygons participate
/// in the union but never add edges here. No triangulation round trip.
pub fn chunk_outline(
    state: &MapState,
    layer: usize,
    cx: u32,
    cy: u32,
    default_layers: u32,
) -> MapOutline {
    let l = &state.asset.layers[layer];
    let layers = if l.collider_layers == 0 {
        default_layers
    } else {
        l.collider_layers
    };
    let mask = if l.collider_mask == 0 {
        u32::MAX
    } else {
        l.collider_mask
    };
    let polys = chunk_polygons(state, layer, cx, cy);
    let size = state.asset.tile_size();
    let eps = size.min_element() * 1e-5;
    polygon_outline(&polys, eps, layers, mask)
}

/// Whether cell `(x, y)` is overlapped by any collision polygon of `layer`
/// (including custom `d.polygons`, `FLIP_DIAGONAL`, layer offsets and
/// overhanging neighbour shapes). Shared boundary edges with neighbouring
/// cells do not falsely block an open cell.
pub fn cell_blocked(state: &MapState, layer: usize, x: u32, y: u32) -> bool {
    let Some(l) = state.asset.layers.get(layer) else {
        return false;
    };
    let Some(ts) = state.tileset(layer) else {
        return false;
    };
    if x >= state.asset.width || y >= state.asset.height {
        return false;
    }
    let size = state.asset.tile_size();
    let margin = size.min_element() * 1e-3;
    let eps = size.min_element() * 1e-5;
    let centre = cell_center(&state.asset, x, y);
    let ortho = state.asset.orientation == Orientation::Orthogonal;
    let cell_poly: Vec<Vec2> = if ortho {
        let half = size * 0.5 - Vec2::splat(margin);
        vec![
            centre + Vec2::new(-half.x, -half.y),
            centre + Vec2::new(half.x, -half.y),
            centre + Vec2::new(half.x, half.y),
            centre + Vec2::new(-half.x, half.y),
        ]
    } else {
        let corners: &[[f32; 2]] = match state.asset.orientation {
            Orientation::Hexagonal { flat: false } => &[
                [0.0, 0.5],
                [-0.5, 0.25],
                [-0.5, -0.25],
                [0.0, -0.5],
                [0.5, -0.25],
                [0.5, 0.25],
            ],
            Orientation::Hexagonal { flat: true } => &[
                [0.5, 0.0],
                [0.25, 0.5],
                [-0.25, 0.5],
                [-0.5, 0.0],
                [-0.25, -0.5],
                [0.25, -0.5],
            ],
            _ => &[[0.5, 0.0], [0.0, 0.5], [-0.5, 0.0], [0.0, -0.5]],
        };
        let shrink = 1.0 - 1e-3;
        corners
            .iter()
            .map(|&p| centre + Vec2::from(p) * size * shrink)
            .collect()
    };
    let halo = ts.collision_halo() * if ortho { 1 } else { 2 };
    if l.offset == Vec2::ZERO && halo == 0 {
        return cell_polygons(state, layer, x, y)
            .iter()
            .any(|p| polygons_overlap(&cell_poly, p, eps));
    }
    // Account for layer offset and overhanging polygons from neighbouring cells.
    let shifted = centre - l.offset;
    let (ox, oy) = match crate::map::world_to_cell(&state.asset, shifted) {
        Some((cx, cy)) => (cx as i32, cy as i32),
        None => (
            x as i32 - (l.offset.x / size.x.max(1e-6)).round() as i32,
            y as i32 + (l.offset.y / size.y.max(1e-6)).round() as i32,
        ),
    };
    let pad = halo as i32 + 1;
    let x0 = (ox - pad).max(0) as u32;
    let x1 = (ox + pad + 1).clamp(0, state.asset.width as i32) as u32;
    let y0 = (oy - pad).max(0) as u32;
    let y1 = (oy + pad + 1).clamp(0, state.asset.height as i32) as u32;
    for ny in y0..y1 {
        for nx in x0..x1 {
            if cell_polygons(state, layer, nx, ny)
                .iter()
                .any(|p| polygons_overlap(&cell_poly, p, eps))
            {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{Layer, TilesetRef};
    use crate::tileset::{Filter, TileDef};

    #[test]
    fn cell_polygons_handles_flip_diagonal_consistently() {
        let mut ts = Tileset {
            texture: "t.png".into(),
            tile_width: 16,
            tile_height: 16,
            columns: 4,
            rows: 4,
            margin: 0,
            spacing: 0,
            filter: Filter::Nearest,
            tiles: Default::default(),
            terrains: Vec::new(),
        };
        ts.tiles.insert(
            0,
            TileDef {
                collision: None,
                polygons: vec![vec![[0.0, 0.0], [16.0, 0.0], [0.0, 8.0]]],
                ..Default::default()
            },
        );
        ts.tiles.insert(
            1,
            TileDef {
                collision: Some(Collision::Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 16.0,
                    h: 4.0,
                }),
                ..Default::default()
            },
        );
        let ts = Arc::new(ts);
        let mut layer = Layer::new("floor", 4, 2, 0);
        layer.collision = true;
        let asset = TilemapAsset {
            orientation: Orientation::Orthogonal,
            width: 4,
            height: 2,
            tile_width_px: 16,
            tile_height_px: 16,
            unit: 1.0,
            tilesets: vec![TilesetRef::Embedded((*ts).clone())],
            layers: vec![layer],
            objects: Vec::new(),
        };
        let mut s = MapState::new(&asset, &[ts]).unwrap();
        s.layers[0].resolved[0] = 1;
        s.layers[0].resolved[1] = 1 | FLIP_DIAGONAL;
        s.layers[0].resolved[2] = 2 | FLIP_DIAGONAL;

        let p0 = &cell_polygons(&s, 0, 0, 0)[0];
        let p1 = &cell_polygons(&s, 0, 1, 0)[0];
        assert!((p0[1] - Vec2::new(1.0, 0.0)).length() < 1e-5);
        assert!((p0[2] - Vec2::new(0.0, -0.5)).length() < 1e-5);
        assert!((p1[1] - Vec2::new(1.0, -1.0)).length() < 1e-5);
        assert!((p1[2] - Vec2::new(1.5, 0.0)).length() < 1e-5);

        let r_diag = &cell_polygons(&s, 0, 2, 0)[0];
        let max_x = r_diag.iter().map(|v| v.x).fold(f32::NEG_INFINITY, f32::max);
        let min_y = r_diag.iter().map(|v| v.y).fold(f32::INFINITY, f32::min);
        assert!((max_x - 2.25).abs() < 1e-5);
        assert!((min_y - (-1.0)).abs() < 1e-5);

        assert!(cell_blocked(&s, 0, 0, 0));
        assert!(cell_blocked(&s, 0, 1, 0));
        assert!(cell_blocked(&s, 0, 2, 0));
        assert!(!cell_blocked(&s, 0, 3, 0));
    }
}
