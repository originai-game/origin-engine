//! Point queries: salt-verified polygon lookup, `DetailMesh` surface heights,
//! 16-bit quantized `BVTree` nearest-polygon search, `ExtLink`-aware wall walk,
//! corridor raycast, and area-weighted random point sampling.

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
    og_core::hash::unit24_of64(og_core::hash::splitmix64_next(rng))
}

#[inline]
fn detail_vert(tile: &Tile, poly: &Poly, dm: DetailMesh, idx: u8) -> Vec3 {
    let n = poly.vert_count as usize;
    let i = idx as usize;
    if i < n {
        tile.verts[poly.verts[i] as usize]
    } else {
        tile.detail_verts[dm.vert_base as usize + (i - n)]
    }
}

/// Evaluates barycentric height interpolation on triangle `(a, b, c)` in XZ
/// (winding-independent). Returns `(outside_metric, interpolated_y)`.
#[inline]
fn tri_height_xz(a: Vec3, b: Vec3, c: Vec3, p: Vec2) -> Option<(f32, f32)> {
    let a2 = Vec2::new(a.x, a.z);
    let b2 = Vec2::new(b.x, b.z);
    let c2 = Vec2::new(c.x, c.z);
    let den = (b2 - a2).perp_dot(c2 - a2);
    if den.abs() < 1e-9 {
        return None;
    }
    let u = (p - a2).perp_dot(c2 - a2) / den;
    let w = (b2 - a2).perp_dot(p - a2) / den;
    let outside = (-u).max(0.0) + (-w).max(0.0) + (u + w - 1.0).max(0.0);
    let y = a.y + (b.y - a.y) * u + (c.y - a.y) * w;
    Some((outside, y))
}

impl NavMesh {
    // ── queries ──────────────────────────────────────────────────────────

    /// Resolves `r` to its tile and polygon, rejecting `NONE`, out-of-bounds
    /// indices, and stale tile salts.
    #[inline]
    pub fn poly(&self, r: PolyRef) -> Option<(&Tile, &Poly)> {
        if r == NONE {
            return None;
        }
        let (salt, t, p) = split_ref(r);
        if self.tile_salts.get(t).copied() != Some(salt) {
            return None;
        }
        let tile = self.tiles.get(t)?;
        Some((tile, tile.polys.get(p)?))
    }

    #[inline]
    pub(in crate::nav::mesh) fn xz(v: Vec3) -> Vec2 {
        Vec2::new(v.x, v.z)
    }

    /// Whether `p` (x, z) is inside a polygon or on its edges.
    pub(in crate::nav::mesh) fn inside(tile: &Tile, poly: &Poly, p: Vec2) -> bool {
        let n = poly.vert_count as usize;
        (0..n).all(|i| {
            let a = Self::xz(tile.verts[poly.verts[i] as usize]);
            let b = Self::xz(tile.verts[poly.verts[(i + 1) % n] as usize]);
            (b - a).perp_dot(p - a) >= -1e-5
        })
    }

    /// Surface height at `(x, z)` using the polygon's `DetailMesh` sub-mesh
    /// when present (Detour `dtNavMesh::getPolyHeight`), falling back to the
    /// polygon's vertex fan if no detail triangles exist.
    pub fn height_at_idx(tile: &Tile, poly_idx: usize, poly: &Poly, p: Vec2) -> f32 {
        if let Some(&dm) = tile.detail_meshes.get(poly_idx)
            && dm.tri_count > 0
        {
            let start = dm.tri_base as usize;
            let end = start + dm.tri_count as usize;
            if let Some(tris) = tile.detail_tris.get(start..end) {
                let mut best = (f32::MAX, tile.verts[poly.verts[0] as usize].y);
                for &[ia, ib, ic] in tris {
                    let a = detail_vert(tile, poly, dm, ia);
                    let b = detail_vert(tile, poly, dm, ib);
                    let c = detail_vert(tile, poly, dm, ic);
                    if let Some((outside, y)) = tri_height_xz(a, b, c, p) {
                        if outside < best.0 {
                            best = (outside, y);
                        }
                        if outside == 0.0 {
                            return y;
                        }
                    }
                }
                if best.0 < f32::MAX {
                    return best.1;
                }
            }
        }
        Self::height_at(tile, poly, p)
    }

    /// Surface height of a polygon at `(x, z)` from its vertex fan.
    pub fn height_at(tile: &Tile, poly: &Poly, p: Vec2) -> f32 {
        let n = poly.vert_count as usize;
        let v = |i: usize| tile.verts[poly.verts[i] as usize];
        let mut best = (f32::MAX, v(0).y);
        for i in 1..n.saturating_sub(1) {
            if let Some((outside, y)) = tri_height_xz(v(0), v(i), v(i + 1), p) {
                if outside < best.0 {
                    best = (outside, y);
                }
                if outside == 0.0 {
                    break;
                }
            }
        }
        best.1
    }

    /// Closest point on polygon `poly_idx` to `p` (using `DetailMesh` heights).
    pub fn closest_on_idx(tile: &Tile, poly_idx: usize, poly: &Poly, p: Vec3) -> Vec3 {
        let q = Self::xz(p);
        if Self::inside(tile, poly, q) {
            return Vec3::new(p.x, Self::height_at_idx(tile, poly_idx, poly, q), p.z);
        }
        let n = poly.vert_count as usize;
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

    /// Closest point of a polygon to `p` (vertex-fan height fallback).
    pub fn closest_on(tile: &Tile, poly: &Poly, p: Vec3) -> Vec3 {
        let q = Self::xz(p);
        if Self::inside(tile, poly, q) {
            return Vec3::new(p.x, Self::height_at(tile, poly, q), p.z);
        }
        let n = poly.vert_count as usize;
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

    /// Resolves the neighbour polygon reached by exiting edge `e` of polygon
    /// `(tile_idx, poly)` at edge parameter `s` (`0.0..=1.0`), checking both
    /// intra-tile `neighbors[e]` and cross-tile `ExtLink` portals.
    pub(in crate::nav::mesh) fn edge_target(
        &self,
        tile_idx: usize,
        tile: &Tile,
        poly: &Poly,
        e: usize,
        s: f32,
    ) -> PolyRef {
        let nb = poly.neighbors[e];
        if nb != NO_NEIGHBOR {
            return self.poly_ref(tile_idx, nb as usize);
        }
        let s_clamped = s.clamp(0.0, 1.0);
        let tol = (1.0 / 255.0) + 1e-3;
        let mut best: Option<(f32, PolyRef)> = None;
        let mut cur = poly.first_link;
        while cur != NO_LINK {
            let l = tile.links[cur as usize];
            if l.edge as usize == e {
                let lo = l.bmin as f32 / 255.0;
                let hi = l.bmax as f32 / 255.0;
                if s_clamped >= lo - tol && s_clamped <= hi + tol {
                    let dist = if s_clamped < lo {
                        lo - s_clamped
                    } else if s_clamped > hi {
                        s_clamped - hi
                    } else {
                        0.0
                    };
                    if best.is_none_or(|(bd, _)| dist < bd) {
                        best = Some((dist, l.target));
                    }
                }
            }
            cur = l.next;
        }
        best.map_or(NONE, |(_, r)| r)
    }

    /// The boundary edges (a wall, a drop, or an unlinked T-junction sub-edge)
    /// within `range` of `p` on the plane, found walking out from polygon `from`
    /// through polygons within `range` (at most 64), in that walk's order: what
    /// crowd avoidance keeps clear of.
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
            let (_, ti, _) = split_ref(r);
            let n = poly.vert_count as usize;
            for i in 0..n {
                let a = tile.verts[poly.verts[i] as usize];
                let b = tile.verts[poly.verts[(i + 1) % n] as usize];
                let (a2, b2) = (Self::xz(a), Self::xz(b));
                if (og_core::math::closest_on_segment(q, a2, b2) - q).length_squared() > r2 {
                    continue;
                }
                let nb = poly.neighbors[i];
                if nb != NO_NEIGHBOR {
                    let other = self.poly_ref(ti, nb as usize);
                    if !seen.contains(&other) {
                        seen.push(other);
                    }
                    continue;
                }
                // Check cross-tile ExtLinks on edge `i`.
                let mut intervals: [(u8, u8); 16] = [(0, 0); 16];
                let mut count = 0usize;
                let mut cur = poly.first_link;
                while cur != NO_LINK {
                    let l = tile.links[cur as usize];
                    if l.edge as usize == i {
                        if !seen.contains(&l.target) {
                            seen.push(l.target);
                        }
                        if count < intervals.len() {
                            intervals[count] = (l.bmin, l.bmax);
                            count += 1;
                        }
                    }
                    cur = l.next;
                }
                if count == 0 {
                    out.push((a, b));
                } else {
                    intervals[..count].sort_unstable();
                    let mut covered = 0u8;
                    for &(lo, hi) in &intervals[..count] {
                        if lo > covered.saturating_add(1) {
                            let s0 = covered as f32 / 255.0;
                            let s1 = lo as f32 / 255.0;
                            out.push((a.lerp(b, s0), a.lerp(b, s1)));
                        }
                        covered = covered.max(hi);
                    }
                    if covered < 254 {
                        let s0 = covered as f32 / 255.0;
                        out.push((a.lerp(b, s0), b));
                    }
                }
            }
        }
        out
    }

    /// The polygon nearest `p` within `extent` (half sizes) and the nearest
    /// point on it, traversing each overlapping tile's 16-bit quantized `BVTree`
    /// iteratively with zero heap allocation.
    pub fn nearest(&self, p: Vec3, extent: Vec3) -> Option<(PolyRef, Vec3)> {
        let qmin_w = p - extent;
        let qmax_w = p + extent;
        let (x0, z0, x1, z1) = self.cells_of(qmin_w, qmax_w);
        if x0 >= x1 || z0 >= z1 {
            return None;
        }
        let ts = self.meta.params.tile_size.max(4) as i32;
        let tx0 = (x0 / ts).max(0);
        let tz0 = (z0 / ts).max(0);
        let tx1 = ((x1 - 1) / ts).min(self.tiles_x as i32 - 1);
        let tz1 = ((z1 - 1) / ts).min(self.tiles_z as i32 - 1);
        let mut best: Option<(f32, PolyRef, Vec3)> = None;

        for tz in tz0..=tz1 {
            for tx in tx0..=tx1 {
                let t = (tz as u32 * self.tiles_x + tx as u32) as usize;
                let tile = &self.tiles[t];
                if tile.polys.is_empty() {
                    continue;
                }
                if qmax_w.x < tile.bmin.x
                    || qmin_w.x > tile.bmax.x
                    || qmax_w.y < tile.bmin.y
                    || qmin_w.y > tile.bmax.y
                    || qmax_w.z < tile.bmin.z
                    || qmin_w.z > tile.bmax.z
                {
                    continue;
                }
                let salt = self.tile_salts[t];
                if !tile.bv_tree.is_empty() {
                    let span = (tile.bmax - tile.bmin).max(Vec3::splat(1e-4));
                    let q = Vec3::splat(65535.0) / span;
                    let qmin = [
                        ((qmin_w.x - tile.bmin.x) * q.x).clamp(0.0, 65535.0).floor() as u16,
                        ((qmin_w.y - tile.bmin.y) * q.y).clamp(0.0, 65535.0).floor() as u16,
                        ((qmin_w.z - tile.bmin.z) * q.z).clamp(0.0, 65535.0).floor() as u16,
                    ];
                    let qmax = [
                        ((qmax_w.x - tile.bmin.x) * q.x).clamp(0.0, 65535.0).ceil() as u16,
                        ((qmax_w.y - tile.bmin.y) * q.y).clamp(0.0, 65535.0).ceil() as u16,
                        ((qmax_w.z - tile.bmin.z) * q.z).clamp(0.0, 65535.0).ceil() as u16,
                    ];
                    let mut idx = 0usize;
                    let nodes = &tile.bv_tree;
                    while idx < nodes.len() {
                        let node = nodes[idx];
                        let overlap = qmin[0] <= node.bmax[0]
                            && qmax[0] >= node.bmin[0]
                            && qmin[1] <= node.bmax[1]
                            && qmax[1] >= node.bmin[1]
                            && qmin[2] <= node.bmax[2]
                            && qmax[2] >= node.bmin[2];
                        if overlap {
                            if node.i >= 0 {
                                let pi = node.i as usize;
                                let poly = &tile.polys[pi];
                                let c = Self::closest_on_idx(tile, pi, poly, p);
                                let d = c - p;
                                if d.x.abs() <= extent.x
                                    && d.y.abs() <= extent.y
                                    && d.z.abs() <= extent.z
                                {
                                    let score = d.length_squared();
                                    let r = poly_ref_with_salt(salt, t, pi);
                                    if best.is_none_or(|(bs, br, _)| {
                                        score < bs || (score == bs && r < br)
                                    }) {
                                        best = Some((score, r, c));
                                    }
                                }
                            }
                            idx += 1;
                        } else if node.i < 0 {
                            idx += (-node.i) as usize;
                        } else {
                            idx += 1;
                        }
                    }
                } else {
                    for (pi, poly) in tile.polys.iter().enumerate() {
                        let c = Self::closest_on_idx(tile, pi, poly, p);
                        let d = c - p;
                        if d.x.abs() > extent.x || d.y.abs() > extent.y || d.z.abs() > extent.z {
                            continue;
                        }
                        let score = d.length_squared();
                        let r = poly_ref_with_salt(salt, t, pi);
                        if best.is_none_or(|(bs, br, _)| score < bs || (score == bs && r < br)) {
                            best = Some((score, r, c));
                        }
                    }
                }
            }
        }
        best.map(|(_, r, c)| (r, c))
    }

    /// Walks a straight ray along the navmesh polygon corridor from `from` to
    /// `to`, stopping at the first boundary edge or area excluded by `filter`.
    /// Returns `None` if `from` does not lie near any walkable polygon.
    pub fn raycast(&self, from: Vec3, to: Vec3, filter: &Filter) -> Option<NavRayHit> {
        let extent = Vec3::new(1.0, self.meta.params.agent_height.max(1.0), 1.0);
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
            let (_, ti, pi) = split_ref(cur);
            if Self::inside(tile, poly, b) {
                let y = Self::height_at_idx(tile, pi, poly, b);
                return Some(NavRayHit {
                    t: 1.0,
                    position: Vec3::new(b.x, y, b.y),
                    normal: Vec3::ZERO,
                    poly: cur,
                    hit_wall: false,
                });
            }
            let n = poly.vert_count as usize;
            let d = b - a;
            let mut exit: Option<(bool, f32, f32, usize)> = None;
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
                    Some((bon, bt, _, _)) => (on && !bon) || (on == bon && t < bt),
                };
                if better {
                    exit = Some((on, t, s, e));
                }
            }
            let Some((_, local_t, s, e)) = exit else {
                let y = Self::height_at_idx(tile, pi, poly, a);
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
            let link = self.edge_target(ti, tile, poly, e, s);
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
                let y = Self::height_at_idx(tile, pi, poly, hit);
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
        let (_, _, pi) = split_ref(cur);
        let y = Self::height_at_idx(tile, pi, poly, a);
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
        let (ti, pi) = if filter.excluded == 0 {
            let mut total = 0.0f32;
            for tile in &self.tiles {
                if let Some(&t_area) = tile.poly_area_prefix.last() {
                    total += t_area;
                }
            }
            if total <= 0.0 {
                return None;
            }
            let r_poly = next_unit(rng) * total;
            let mut base = 0.0f32;
            let mut picked = None;
            for (ti, tile) in self.tiles.iter().enumerate() {
                let t_area = tile.poly_area_prefix.last().copied().unwrap_or(0.0);
                if t_area <= 0.0 {
                    continue;
                }
                if base + t_area >= r_poly {
                    let local_r = (r_poly - base).max(0.0);
                    let pi = tile
                        .poly_area_prefix
                        .partition_point(|&acc| acc < local_r)
                        .min(tile.polys.len() - 1);
                    picked = Some((ti, pi));
                    break;
                }
                base += t_area;
            }
            picked.or_else(|| {
                self.tiles.iter().enumerate().rev().find_map(|(ti, tile)| {
                    tile.poly_areas
                        .iter()
                        .rposition(|&a| a > 0.0)
                        .map(|pi| (ti, pi))
                })
            })?
        } else {
            let mut prefix: Vec<(f32, usize, usize)> = Vec::new();
            let mut total = 0.0f32;
            for (ti, tile) in self.tiles.iter().enumerate() {
                for (pi, (poly, &area)) in tile.polys.iter().zip(&tile.poly_areas).enumerate() {
                    if area <= 0.0 || filter.excludes(poly.area) {
                        continue;
                    }
                    total += area;
                    prefix.push((total, ti, pi));
                }
            }
            if prefix.is_empty() || total <= 0.0 {
                return None;
            }
            let r_poly = next_unit(rng) * total;
            let idx = prefix
                .partition_point(|&(acc, _, _)| acc < r_poly)
                .min(prefix.len() - 1);
            (prefix[idx].1, prefix[idx].2)
        };
        let tile = &self.tiles[ti];
        let poly = &tile.polys[pi];
        let n = poly.vert_count as usize;
        let v0 = tile.verts[poly.verts[0] as usize];
        let a2 = Self::xz(v0);
        let mut tri_prefix = [(0.0f32, 0usize); MAX_VERTS];
        let mut tri_count = 0usize;
        let mut tri_total = 0.0f32;
        for i in 1..n - 1 {
            let b2 = Self::xz(tile.verts[poly.verts[i] as usize]);
            let c2 = Self::xz(tile.verts[poly.verts[i + 1] as usize]);
            tri_total += 0.5 * (b2 - a2).perp_dot(c2 - a2).abs();
            tri_prefix[tri_count] = (tri_total, i);
            tri_count += 1;
        }
        let tri_slice = &tri_prefix[..tri_count];
        let r_tri = next_unit(rng) * tri_total;
        let t_idx = tri_slice
            .partition_point(|&(acc, _)| acc < r_tri)
            .min(tri_count - 1);
        let i = tri_slice[t_idx].1;
        let v1 = tile.verts[poly.verts[i] as usize];
        let v2 = tile.verts[poly.verts[i + 1] as usize];
        let mut u = next_unit(rng);
        let mut v = next_unit(rng);
        if u + v > 1.0 {
            u = 1.0 - u;
            v = 1.0 - v;
        }
        let pt = v0 + (v1 - v0) * u + (v2 - v0) * v;
        let y = Self::height_at_idx(tile, pi, poly, Self::xz(pt));
        Some(Vec3::new(pt.x, y, pt.z))
    }
}
