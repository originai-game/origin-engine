//! Point queries: the polygon under a point, heights, the nearest point
//! on the mesh and the walls round one.

use super::*;

/// Result of [`NavMesh::raycast`] walking polygons from `from` toward `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavRayHit {
    /// Parametric distance along the segment (`0.0..=1.0`); `1.0` when clear.
    pub t: f32,
    /// Point on the navmesh surface where the ray stopped or arrived.
    pub position: Vec3,
    /// Horizontal inward normal of the wall hit (`Vec3::ZERO` if clear).
    pub normal: Vec3,
    /// The last valid polygon crossed.
    pub poly: PolyRef,
    /// `true` if blocked by a navmesh boundary or excluded area before reaching `to`.
    pub hit_wall: bool,
}

fn next_unit(rng: &mut u64) -> f32 {
    *rng = rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *rng;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    og_core::hash::unit24_of64(z)
}

impl NavMesh {
    // ── queries ──────────────────────────────────────────────────────────

    pub fn poly(&self, r: PolyRef) -> Option<(&Tile, &Poly)> {
        let (t, p) = split_ref(r);
        let tile = self.tiles.get(t)?;
        Some((tile, tile.polys.get(p)?))
    }

    pub(in crate::nav::mesh) fn xz(v: Vec3) -> Vec2 {
        Vec2::new(v.x, v.z)
    }

    /// Whether `p` (x, z) is inside a polygon or on its edges.
    pub(in crate::nav::mesh) fn inside(tile: &Tile, poly: &Poly, p: Vec2) -> bool {
        let n = poly.verts.len();
        (0..n).all(|i| {
            let a = Self::xz(tile.verts[poly.verts[i] as usize]);
            let b = Self::xz(tile.verts[poly.verts[(i + 1) % n] as usize]);
            (b - a).perp_dot(p - a) >= -1e-5
        })
    }

    /// The surface height of a polygon at (x, z): its fan triangle's plane.
    pub fn height_at(tile: &Tile, poly: &Poly, p: Vec2) -> f32 {
        let v = |i: usize| tile.verts[poly.verts[i] as usize];
        let mut best = (f32::MAX, v(0).y);
        for i in 1..poly.verts.len() - 1 {
            let (a, b, c) = (v(0), v(i), v(i + 1));
            let (a2, b2, c2) = (Self::xz(a), Self::xz(b), Self::xz(c));
            let den = (b2 - a2).perp_dot(c2 - a2);
            if den.abs() < 1e-9 {
                continue;
            }
            let u = (p - a2).perp_dot(c2 - a2) / den;
            let w = (b2 - a2).perp_dot(p - a2) / den;
            let outside = (-u).max(0.0) + (-w).max(0.0) + (u + w - 1.0).max(0.0);
            let y = a.y + (b.y - a.y) * u + (c.y - a.y) * w;
            if outside < best.0 {
                best = (outside, y);
            }
            if outside == 0.0 {
                break;
            }
        }
        best.1
    }

    /// The closest point of a polygon to `p` (on its surface when `p` is above or below it).
    pub fn closest_on(tile: &Tile, poly: &Poly, p: Vec3) -> Vec3 {
        let q = Self::xz(p);
        if Self::inside(tile, poly, q) {
            return Vec3::new(p.x, Self::height_at(tile, poly, q), p.z);
        }
        let n = poly.verts.len();
        let mut best = (f32::MAX, Vec3::ZERO);
        for i in 0..n {
            let a = tile.verts[poly.verts[i] as usize];
            let b = tile.verts[poly.verts[(i + 1) % n] as usize];
            let t = og_core::math::segment_t(q, Self::xz(a), Self::xz(b));
            let c = a + (b - a) * t;
            let d = (Self::xz(c) - q).length_squared();
            if d < best.0 {
                best = (d, c);
            }
        }
        best.1
    }

    /// The boundary edges (a wall, a drop: an edge with no polygon across
    /// it) within `range` of `p` on the plane, found walking out from
    /// polygon `from` through polygons within `range` (at most 64), in that
    /// walk's order: what crowd avoidance keeps clear of.
    pub fn walls_near(&self, from: PolyRef, p: Vec3, range: f32) -> Vec<(Vec3, Vec3)> {
        let mut out = Vec::new();
        if self.poly(from).is_none() || range.is_nan() || range < 0.0 {
            return out;
        }
        let q = Self::xz(p);
        let r2 = range * range;
        let mut seen = vec![from];
        let mut next = 0;
        while next < seen.len() && seen.len() <= 64 {
            let r = seen[next];
            next += 1;
            let Some((tile, poly)) = self.poly(r) else {
                continue;
            };
            let n = poly.verts.len();
            for i in 0..n {
                let a = tile.verts[poly.verts[i] as usize];
                let b = tile.verts[poly.verts[(i + 1) % n] as usize];
                let (a2, b2) = (Self::xz(a), Self::xz(b));
                if (og_core::math::closest_on_segment(q, a2, b2) - q).length_squared() > r2 {
                    continue;
                }
                match poly.links[i] {
                    NONE => out.push((a, b)),
                    other if !seen.contains(&other) => seen.push(other),
                    _ => {}
                }
            }
        }
        out
    }

    /// The polygon nearest `p` within `extent` (half sizes) and the nearest
    /// point on it: polygons under or over `p` first, by height difference.
    pub fn nearest(&self, p: Vec3, extent: Vec3) -> Option<(PolyRef, Vec3)> {
        let (x0, z0, x1, z1) = self.cells_of(p - extent, p + extent);
        let ts = self.field.params.tile_size.max(4) as i32;
        let mut best: Option<(f32, PolyRef, Vec3)> = None;
        for tz in (z0 / ts)..=((z1 - 1).max(0) / ts) {
            for tx in (x0 / ts)..=((x1 - 1).max(0) / ts) {
                if tx < 0 || tz < 0 || tx >= self.tiles_x as i32 || tz >= self.tiles_z as i32 {
                    continue;
                }
                let t = (tz as u32 * self.tiles_x + tx as u32) as usize;
                let tile = &self.tiles[t];
                for (pi, poly) in tile.polys.iter().enumerate() {
                    let c = Self::closest_on(tile, poly, p);
                    let d = c - p;
                    if d.x.abs() > extent.x || d.y.abs() > extent.y || d.z.abs() > extent.z {
                        continue;
                    }
                    let score = d.length_squared();
                    let r = poly_ref(t, pi);
                    if best.is_none_or(|(bs, br, _)| score < bs || (score == bs && r < br)) {
                        best = Some((score, r, c));
                    }
                }
            }
        }
        best.map(|(_, r, c)| (r, c))
    }

    pub(in crate::nav::mesh) fn edge(&self, r: PolyRef, e: usize) -> (Vec3, Vec3) {
        let (tile, poly) = self.poly(r).expect("a live polygon");
        let n = poly.verts.len();
        (
            tile.verts[poly.verts[e] as usize],
            tile.verts[poly.verts[(e + 1) % n] as usize],
        )
    }

    /// Walks a straight ray along the navmesh polygon corridor from `from` to
    /// `to`, stopping at the first boundary edge or area excluded by `filter`.
    /// Returns `None` if `from` does not lie near any walkable polygon.
    pub fn raycast(&self, from: Vec3, to: Vec3, filter: &Filter) -> Option<NavRayHit> {
        let extent = Vec3::new(1.0, self.field.params.agent_height.max(1.0), 1.0);
        let (mut cur, start_pt) = self.nearest(from, extent)?;
        let (_, start_poly) = self.poly(cur)?;
        if filter.excludes(start_poly.area) {
            return None;
        }
        let a0 = Self::xz(start_pt);
        let b = Self::xz(to);
        let seg = b - a0;
        let seg_len_sq = seg.length_squared();
        if seg_len_sq < 1e-10 {
            return Some(NavRayHit {
                t: 1.0,
                position: start_pt,
                normal: Vec3::ZERO,
                poly: cur,
                hit_wall: false,
            });
        }
        let mut a = a0;
        let mut prev = NONE;
        for _ in 0..256 {
            let (tile, poly) = self.poly(cur)?;
            if Self::inside(tile, poly, b) {
                let y = Self::height_at(tile, poly, b);
                return Some(NavRayHit {
                    t: 1.0,
                    position: Vec3::new(b.x, y, b.y),
                    normal: Vec3::ZERO,
                    poly: cur,
                    hit_wall: false,
                });
            }
            let n = poly.verts.len();
            let d = b - a;
            let mut exit: Option<(bool, f32, usize)> = None;
            for e in 0..n {
                let p = Self::xz(tile.verts[poly.verts[e] as usize]);
                let q = Self::xz(tile.verts[poly.verts[(e + 1) % n] as usize]);
                let edge = q - p;
                if edge.perp_dot(b - p) >= 0.0 {
                    continue;
                }
                let den = edge.perp_dot(d);
                if den.abs() <= 1e-12 {
                    continue;
                }
                let t = (-edge.perp_dot(a - p) / den).clamp(0.0, 1.0);
                let hit = a + d * t;
                let len2 = edge.length_squared();
                let s = if len2 > 0.0 {
                    (hit - p).dot(edge) / len2
                } else {
                    0.0
                };
                let on = (-1e-4..=1.0 + 1e-4).contains(&s);
                let better = match exit {
                    None => true,
                    Some((bon, bt, _)) => (on && !bon) || (on == bon && t < bt),
                };
                if better {
                    exit = Some((on, t, e));
                }
            }
            let Some((_, local_t, e)) = exit else {
                let y = Self::height_at(tile, poly, a);
                let total_t = ((a - a0).dot(seg) / seg_len_sq).clamp(0.0, 1.0);
                return Some(NavRayHit {
                    t: total_t,
                    position: Vec3::new(a.x, y, a.y),
                    normal: Vec3::ZERO,
                    poly: cur,
                    hit_wall: true,
                });
            };
            let hit = a + d * local_t;
            let link = poly.links[e];
            let blocked = link == NONE
                || link == prev
                || self
                    .poly(link)
                    .is_none_or(|(_, np)| filter.excludes(np.area));
            if blocked {
                let p = Self::xz(tile.verts[poly.verts[e] as usize]);
                let q = Self::xz(tile.verts[poly.verts[(e + 1) % n] as usize]);
                let along = (q - p).normalize_or_zero();
                // Counter-clockwise polygon: inward normal is (-along.y, along.x).
                let normal = Vec3::new(-along.y, 0.0, along.x);
                let y = Self::height_at(tile, poly, hit);
                let total_t = ((hit - a0).dot(seg) / seg_len_sq).clamp(0.0, 1.0);
                return Some(NavRayHit {
                    t: total_t,
                    position: Vec3::new(hit.x, y, hit.y),
                    normal,
                    poly: cur,
                    hit_wall: true,
                });
            }
            prev = cur;
            cur = link;
            a = hit;
        }
        let (tile, poly) = self.poly(cur)?;
        let y = Self::height_at(tile, poly, a);
        let total_t = ((a - a0).dot(seg) / seg_len_sq).clamp(0.0, 1.0);
        Some(NavRayHit {
            t: total_t,
            position: Vec3::new(a.x, y, a.y),
            normal: Vec3::ZERO,
            poly: cur,
            hit_wall: true,
        })
    }

    /// Samples a uniformly distributed random point over all walkable polygons
    /// not excluded by `filter`, weighted by polygon surface area on XZ.
    /// `rng` is mutated deterministically via splitmix64.
    pub fn random_point(&self, rng: &mut u64, filter: &Filter) -> Option<Vec3> {
        let mut prefix: Vec<(f32, usize, usize)> = Vec::new();
        let mut total = 0.0f32;
        for (ti, tile) in self.tiles.iter().enumerate() {
            for (pi, poly) in tile.polys.iter().enumerate() {
                if poly.verts.len() < 3 || filter.excludes(poly.area) {
                    continue;
                }
                let a = Self::xz(tile.verts[poly.verts[0] as usize]);
                let mut area = 0.0f32;
                for i in 1..poly.verts.len() - 1 {
                    let b = Self::xz(tile.verts[poly.verts[i] as usize]);
                    let c = Self::xz(tile.verts[poly.verts[i + 1] as usize]);
                    area += 0.5 * (b - a).perp_dot(c - a).abs();
                }
                if area > 1e-8 {
                    total += area;
                    prefix.push((total, ti, pi));
                }
            }
        }
        if prefix.is_empty() || total <= 0.0 {
            return None;
        }
        let r_poly = next_unit(rng) * total;
        let idx = prefix
            .partition_point(|&(acc, _, _)| acc < r_poly)
            .min(prefix.len() - 1);
        let (_, ti, pi) = prefix[idx];
        let tile = &self.tiles[ti];
        let poly = &tile.polys[pi];
        let v0 = tile.verts[poly.verts[0] as usize];
        let a2 = Self::xz(v0);
        let mut tri_prefix: Vec<(f32, usize)> = Vec::with_capacity(poly.verts.len() - 2);
        let mut tri_total = 0.0f32;
        for i in 1..poly.verts.len() - 1 {
            let b2 = Self::xz(tile.verts[poly.verts[i] as usize]);
            let c2 = Self::xz(tile.verts[poly.verts[i + 1] as usize]);
            tri_total += 0.5 * (b2 - a2).perp_dot(c2 - a2).abs();
            tri_prefix.push((tri_total, i));
        }
        let r_tri = next_unit(rng) * tri_total;
        let t_idx = tri_prefix
            .partition_point(|&(acc, _)| acc < r_tri)
            .min(tri_prefix.len() - 1);
        let i = tri_prefix[t_idx].1;
        let v1 = tile.verts[poly.verts[i] as usize];
        let v2 = tile.verts[poly.verts[i + 1] as usize];
        let mut u = next_unit(rng);
        let mut v = next_unit(rng);
        if u + v > 1.0 {
            u = 1.0 - u;
            v = 1.0 - v;
        }
        Some(v0 + (v1 - v0) * u + (v2 - v0) * v)
    }
}
