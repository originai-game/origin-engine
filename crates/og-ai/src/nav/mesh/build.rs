//! Per-tile Recast polygonization (`rerecast`), LZ4 `CompactHeightfield` tile
//! layer codec, 16-bit quantized `BVTree` construction, and Detour-style
//! cross-tile `ExtLink` portal linking with T-junction clipping.

use super::*;
use rerecast::{
    Aabb3d, AreaType, BuildContoursFlags, CompactCell, CompactHeightfield, CompactSpan,
    DetailNavmesh, PolygonNavmesh, RegionId,
};

const CHF_MAGIC: u32 = 0x4648_4352; // "RCHF"

/// Maps Origin area id (`0` = ground, `1..=63` = custom) to Recast `AreaType`
/// (`255` = default walkable, `1..=63` = custom, `0` = not walkable).
#[inline]
fn origin_to_recast_area(area: u8) -> AreaType {
    if area == 0 {
        AreaType::DEFAULT_WALKABLE
    } else {
        AreaType(area)
    }
}

/// Maps Recast `AreaType` back to Origin area id (`255` -> `0`, `1..=63` -> `a`).
#[inline]
fn recast_to_origin_area(area: AreaType) -> u8 {
    if area == AreaType::DEFAULT_WALKABLE {
        0
    } else {
        area.0
    }
}

/// Encodes a bordered eroded [`CompactHeightfield`] into a compact LZ4 byte buffer.
pub(crate) fn encode_chf_lz4(chf: &CompactHeightfield) -> Vec<u8> {
    let cell_count = chf.cells.len();
    let span_count = chf.spans.len();
    let mut raw = Vec::with_capacity(50 + cell_count + span_count * 7);
    raw.extend_from_slice(&CHF_MAGIC.to_le_bytes());
    raw.extend_from_slice(&chf.width.to_le_bytes());
    raw.extend_from_slice(&chf.height.to_le_bytes());
    raw.extend_from_slice(&chf.walkable_height.to_le_bytes());
    raw.extend_from_slice(&chf.walkable_climb.to_le_bytes());
    raw.extend_from_slice(&chf.border_size.to_le_bytes());
    for f in [
        chf.aabb.min.x,
        chf.aabb.min.y,
        chf.aabb.min.z,
        chf.aabb.max.x,
        chf.aabb.max.y,
        chf.aabb.max.z,
        chf.cell_size,
        chf.cell_height,
    ] {
        raw.extend_from_slice(&f.to_le_bytes());
    }
    raw.extend_from_slice(&(span_count as u32).to_le_bytes());
    for c in &chf.cells {
        raw.push(c.count());
    }
    for (s, a) in chf.spans.iter().zip(&chf.areas) {
        raw.extend_from_slice(&s.y.to_le_bytes());
        raw.extend_from_slice(&s.data.to_le_bytes());
        raw.push(a.0);
    }
    lz4_flex::compress_prepend_size(&raw)
}

/// Decodes an LZ4-compressed [`CompactHeightfield`] tile layer.
pub(in crate::nav::mesh) fn decode_chf_lz4(lz4: &[u8]) -> Option<CompactHeightfield> {
    if lz4.is_empty() {
        return None;
    }
    let raw = lz4_flex::decompress_size_prepended(lz4).ok()?;
    if raw.len() < 50 {
        return None;
    }
    let u16_at = |off: usize| u16::from_le_bytes(raw[off..off + 2].try_into().unwrap());
    let u32_at = |off: usize| u32::from_le_bytes(raw[off..off + 4].try_into().unwrap());
    let f32_at = |off: usize| f32::from_le_bytes(raw[off..off + 4].try_into().unwrap());
    if u32_at(0) != CHF_MAGIC {
        return None;
    }
    let width = u16_at(4);
    let height = u16_at(6);
    let walkable_height = u16_at(8);
    let walkable_climb = u16_at(10);
    let border_size = u16_at(12);
    let aabb = Aabb3d {
        min: glam_recast::Vec3::new(f32_at(14), f32_at(18), f32_at(22)),
        max: glam_recast::Vec3::new(f32_at(26), f32_at(30), f32_at(34)),
    };
    let cell_size = f32_at(38);
    let cell_height = f32_at(42);
    let span_count = u32_at(46) as usize;
    let cell_count = width as usize * height as usize;
    let spans_off = 50 + cell_count;
    if raw.len() != spans_off + span_count * 7 {
        return None;
    }
    let mut cells = Vec::with_capacity(cell_count);
    let mut cursor = 0u32;
    for &cnt in &raw[50..spans_off] {
        let mut cell = CompactCell::default();
        cell.set_index(cursor);
        cell.set_count(cnt);
        cursor += u32::from(cnt);
        cells.push(cell);
    }
    if cursor as usize != span_count {
        return None;
    }
    let mut spans = Vec::with_capacity(span_count);
    let mut areas = Vec::with_capacity(span_count);
    for chunk in raw[spans_off..].as_chunks::<7>().0 {
        let y = u16::from_le_bytes([chunk[0], chunk[1]]);
        let data = u32::from_le_bytes([chunk[2], chunk[3], chunk[4], chunk[5]]);
        spans.push(CompactSpan {
            y,
            region: RegionId::NONE,
            data,
        });
        areas.push(AreaType(chunk[6]));
    }
    Some(CompactHeightfield {
        width,
        height,
        walkable_height,
        walkable_climb,
        border_size,
        max_distance: 0,
        max_region: RegionId::NONE,
        aabb,
        cell_size,
        cell_height,
        cells,
        spans,
        dist: Vec::new(),
        areas,
    })
}

/// Builds a bordered [`CompactHeightfield`] for one tile of a flat procedural floor.
pub(in crate::nav::mesh) fn build_flat_chf(
    meta: &NavGridMeta,
    tx: u32,
    tz: u32,
    blocked: &[bool],
) -> CompactHeightfield {
    let p = meta.params;
    let ts = p.tile_size.max(4);
    let border = meta.border_size as i32;
    let x0 = (tx * ts) as i32;
    let z0 = (tz * ts) as i32;
    let tw = (meta.width - tx * ts).min(ts) as i32;
    let td = (meta.depth - tz * ts).min(ts) as i32;
    let w = (tw + 2 * border) as u16;
    let h = (td + 2 * border) as u16;
    let cs = p.cell_size;
    let ch = p.cell_height;
    let pad = border as f32 * cs;
    let aabb = Aabb3d {
        min: glam_recast::Vec3::new(
            meta.origin.x + x0 as f32 * cs - pad,
            meta.origin.y,
            meta.origin.z + z0 as f32 * cs - pad,
        ),
        max: glam_recast::Vec3::new(
            meta.origin.x + (x0 + tw) as f32 * cs + pad,
            meta.origin.y + p.agent_height + ch * 2.0,
            meta.origin.z + (z0 + td) as f32 * cs + pad,
        ),
    };
    let mut cells = vec![CompactCell::default(); w as usize * h as usize];
    let mut spans = Vec::new();
    let mut areas = Vec::new();
    for lz in 0..h as i32 {
        let gz = z0 - border + lz;
        for lx in 0..w as i32 {
            let gx = x0 - border + lx;
            let ci = (lz as usize) * (w as usize) + (lx as usize);
            cells[ci].set_index(spans.len() as u32);
            if gx >= 0
                && gz >= 0
                && gx < meta.width as i32
                && gz < meta.depth as i32
                && !blocked[(gz as u32 * meta.width + gx as u32) as usize]
            {
                let mut sp = CompactSpan {
                    y: 0,
                    region: RegionId::NONE,
                    data: 0,
                };
                sp.set_height(u8::MAX);
                for dir in 0..4u8 {
                    sp.set_con(dir, None);
                }
                spans.push(sp);
                areas.push(AreaType::DEFAULT_WALKABLE);
                cells[ci].set_count(1);
            }
        }
    }
    // Wire 4-way cardinal connections (rerecast directions: 0=(-1,0), 1=(0,1), 2=(1,0), 3=(0,-1)).
    const DIRS: [(i32, i32); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];
    for lz in 0..h as i32 {
        for lx in 0..w as i32 {
            let ci = (lz as usize) * (w as usize) + (lx as usize);
            if cells[ci].count() == 0 {
                continue;
            }
            let si = cells[ci].index() as usize;
            for (dir, &(dx, dz)) in DIRS.iter().enumerate() {
                let nx = lx + dx;
                let nz = lz + dz;
                if nx >= 0 && nz >= 0 && nx < w as i32 && nz < h as i32 {
                    let nci = (nz as usize) * (w as usize) + (nx as usize);
                    if cells[nci].count() > 0 {
                        spans[si].set_con(dir as u8, Some(0));
                    }
                }
            }
        }
    }
    CompactHeightfield {
        width: w,
        height: h,
        walkable_height: p.height_cells().clamp(1, 254) as u16,
        walkable_climb: p.climb_cells().min(u16::MAX as u32) as u16,
        border_size: meta.border_size,
        max_distance: 0,
        max_region: RegionId::NONE,
        aabb,
        cell_size: cs,
        cell_height: ch,
        cells,
        spans,
        dist: Vec::new(),
        areas,
    }
}

/// Builds a 16-bit quantized BVTree (Detour escape-index layout) for one tile.
pub(in crate::nav::mesh) fn build_bv_tree(
    verts: &[Vec3],
    polys: &[Poly],
    detail_meshes: &[DetailMesh],
    detail_verts: &[Vec3],
) -> (Vec3, Vec3, Vec<BvNode>) {
    if polys.is_empty() {
        return (Vec3::ZERO, Vec3::ZERO, Vec::new());
    }
    let mut bmin = Vec3::splat(f32::MAX);
    let mut bmax = Vec3::splat(f32::MIN);
    for &v in verts {
        bmin = bmin.min(v);
        bmax = bmax.max(v);
    }
    for &v in detail_verts {
        bmin = bmin.min(v);
        bmax = bmax.max(v);
    }
    let span = (bmax - bmin).max(Vec3::splat(1e-4));
    let q = Vec3::splat(65535.0) / span;
    let quant = |v: Vec3, ceil: bool| -> [u16; 3] {
        let f = |a: f32, lo: f32, s: f32| {
            let x = ((a - lo) * s).clamp(0.0, 65535.0);
            if ceil {
                x.ceil() as u16
            } else {
                x.floor() as u16
            }
        };
        [
            f(v.x, bmin.x, q.x),
            f(v.y, bmin.y, q.y),
            f(v.z, bmin.z, q.z),
        ]
    };

    #[derive(Clone, Copy)]
    struct Item {
        bmin: [u16; 3],
        bmax: [u16; 3],
        poly: i32,
    }

    let mut items: Vec<Item> = Vec::with_capacity(polys.len());
    for (pi, poly) in polys.iter().enumerate() {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for &vi in poly.vert_slice() {
            let v = verts[vi as usize];
            lo = lo.min(v);
            hi = hi.max(v);
        }
        if let Some(dm) = detail_meshes.get(pi) {
            let start = dm.vert_base as usize;
            let end = start + dm.vert_count as usize;
            if let Some(slice) = detail_verts.get(start..end) {
                for &v in slice {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
        }
        items.push(Item {
            bmin: quant(lo, false),
            bmax: quant(hi, true),
            poly: pi as i32,
        });
    }

    fn subdivide(items: &mut [Item], out: &mut Vec<BvNode>) {
        let cur = out.len();
        out.push(BvNode::default());
        if items.len() == 1 {
            out[cur] = BvNode {
                bmin: items[0].bmin,
                bmax: items[0].bmax,
                i: items[0].poly,
            };
            return;
        }
        let mut lo = [u16::MAX; 3];
        let mut hi = [0u16; 3];
        for it in items.iter() {
            for a in 0..3 {
                lo[a] = lo[a].min(it.bmin[a]);
                hi[a] = hi[a].max(it.bmax[a]);
            }
        }
        let dx = hi[0] - lo[0];
        let dy = hi[1] - lo[1];
        let dz = hi[2] - lo[2];
        let axis = if dx >= dy && dx >= dz {
            0
        } else if dy >= dz {
            1
        } else {
            2
        };
        items.sort_unstable_by_key(|it| (it.bmin[axis], it.poly));
        let mid = items.len() / 2;
        let (left, right) = items.split_at_mut(mid);
        subdivide(left, out);
        subdivide(right, out);
        let escape = (out.len() - cur) as i32;
        out[cur] = BvNode {
            bmin: lo,
            bmax: hi,
            i: -escape,
        };
    }

    let mut nodes = Vec::with_capacity(polys.len() * 2);
    subdivide(&mut items, &mut nodes);
    (bmin, bmax, nodes)
}

impl NavMesh {
    /// Decompresses `layer_lz4`, stamps baked/runtime areas and runtime
    /// obstacles, and builds one tile independently via `rerecast`.
    pub(in crate::nav::mesh) fn build_tile_from_lz4(&self, _t: usize, layer_lz4: Vec<u8>) -> Tile {
        let Some(mut chf) = decode_chf_lz4(&layer_lz4) else {
            return Tile {
                layer_lz4,
                ..Tile::default()
            };
        };
        self.stamp_areas_and_obstacles(&mut chf);
        let mut tile = build_tile_from_chf(&chf, &self.meta.params);
        tile.layer_lz4 = layer_lz4;
        tile
    }

    /// Stamps baked areas, runtime areas, and runtime obstacles onto a tile's
    /// working copy of its bordered [`CompactHeightfield`].
    fn stamp_areas_and_obstacles(&self, chf: &mut CompactHeightfield) {
        let p = self.meta.params;
        let cs = chf.cell_size;
        let ch = chf.cell_height;
        let orig = chf.aabb.min;
        let w = chf.width as i32;
        let h = chf.height as i32;

        // 1. Baked areas, then runtime areas (later wins).
        for (shape, area) in self.base_areas.iter().chain(self.areas.values()) {
            let (min, max) = shape.bounds();
            let x0 = (((min.x - orig.x) / cs).floor() as i32).clamp(0, w);
            let z0 = (((min.z - orig.z) / cs).floor() as i32).clamp(0, h);
            let x1 = (((max.x - orig.x) / cs).ceil() as i32).clamp(0, w);
            let z1 = (((max.z - orig.z) / cs).ceil() as i32).clamp(0, h);
            if x0 >= x1 || z0 >= z1 {
                continue;
            }
            let r_area = origin_to_recast_area(*area);
            for lz in z0..z1 {
                let cz = orig.z + (lz as f32 + 0.5) * cs;
                for lx in x0..x1 {
                    let cx = orig.x + (lx as f32 + 0.5) * cs;
                    if !shape.covers(cx, cz, 0.0) {
                        continue;
                    }
                    let cell = chf.cell_at(lx as u16, lz as u16);
                    for si in cell.index_range() {
                        if !chf.areas[si].is_walkable() {
                            continue;
                        }
                        let y = orig.y + chf.spans[si].y as f32 * ch;
                        if y >= min.y - p.agent_climb && y <= max.y {
                            chf.areas[si] = r_area;
                        }
                    }
                }
            }
        }

        // 2. Runtime obstacles (grown by agent_radius; marked NOT_WALKABLE).
        let r = p.agent_radius;
        let grow = Vec3::new(r, 0.0, r);
        for o in self.obstacles.values() {
            let (min, max) = o.bounds();
            let gmin = min - grow;
            let gmax = max + grow;
            let x0 = (((gmin.x - orig.x) / cs).floor() as i32).clamp(0, w);
            let z0 = (((gmin.z - orig.z) / cs).floor() as i32).clamp(0, h);
            let x1 = (((gmax.x - orig.x) / cs).ceil() as i32).clamp(0, w);
            let z1 = (((gmax.z - orig.z) / cs).ceil() as i32).clamp(0, h);
            if x0 >= x1 || z0 >= z1 {
                continue;
            }
            for lz in z0..z1 {
                let cz = orig.z + (lz as f32 + 0.5) * cs;
                for lx in x0..x1 {
                    if !matches!(o, Shape::Box { .. }) {
                        let cx = orig.x + (lx as f32 + 0.5) * cs;
                        if !o.covers(cx, cz, r) {
                            continue;
                        }
                    }
                    let cell = chf.cell_at(lx as u16, lz as u16);
                    for si in cell.index_range() {
                        if !chf.areas[si].is_walkable() {
                            continue;
                        }
                        let y = orig.y + chf.spans[si].y as f32 * ch;
                        if y + p.agent_height >= min.y && y <= max.y + p.agent_climb {
                            chf.areas[si] = AreaType::NOT_WALKABLE;
                        }
                    }
                }
            }
        }
    }

    // ── Detour-style cross-tile ExtLink portal linking ───────────────────

    /// Rebuilds all cross-tile `ExtLink`s across the entire navmesh.
    pub(in crate::nav::mesh) fn link_all_tiles(&mut self) {
        for tile in &mut self.tiles {
            tile.links.clear();
            for poly in &mut tile.polys {
                poly.first_link = NO_LINK;
            }
        }
        let n = self.tiles.len();
        for t in 0..n {
            self.connect_tile_to_neighbors(t);
        }
    }

    /// Rebuilds cross-tile `ExtLink`s ONLY for `dirty` tiles and their 4 cardinal
    /// neighbours, leaving all other tiles untouched.
    pub(in crate::nav::mesh) fn relink_dirty_tiles(&mut self, dirty: &[usize]) {
        if dirty.is_empty() {
            return;
        }
        let mut affected = dirty.to_vec();
        for &t in dirty {
            let (tx, tz) = (
                (t as u32 % self.tiles_x) as i32,
                (t as u32 / self.tiles_x) as i32,
            );
            for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (nx, nz) = (tx + dx, tz + dz);
                if nx >= 0 && nz >= 0 && nx < self.tiles_x as i32 && nz < self.tiles_z as i32 {
                    let nt = (nz as u32 * self.tiles_x + nx as u32) as usize;
                    if !affected.contains(&nt) {
                        affected.push(nt);
                    }
                }
            }
        }
        affected.sort_unstable();
        for &t in &affected {
            self.tiles[t].links.clear();
            for poly in &mut self.tiles[t].polys {
                poly.first_link = NO_LINK;
            }
        }
        for &t in &affected {
            self.connect_tile_to_neighbors(t);
        }
    }

    /// Connects all border edges of tile `t` to its 4 cardinal neighbour tiles
    /// using 1D slab overlap + quantized `[bmin, bmax]` (`0..=255`) T-junction clipping.
    fn connect_tile_to_neighbors(&mut self, t: usize) {
        if self.tiles[t].polys.is_empty() {
            return;
        }
        let tx = (t as u32 % self.tiles_x) as i32;
        let tz = (t as u32 / self.tiles_x) as i32;
        let (x0, z0, x1, z1) = self.tile_rect(t);
        let cs = self.meta.params.cell_size;
        let ch = self.meta.params.cell_height;
        let orig = self.meta.origin;
        let b_x0 = orig.x + x0 as f32 * cs;
        let b_x1 = orig.x + x1 as f32 * cs;
        let b_z0 = orig.z + z0 as f32 * cs;
        let b_z1 = orig.z + z1 as f32 * cs;
        let eps = cs * 0.05;
        let min_overlap = cs * 0.05;
        let climb_tol = self.meta.params.agent_climb + ch * 2.0 + 1e-3;

        // Sides: (dx, dz, is_x_border, border_coord, neighbor_border_coord)
        let sides = [
            (-1, 0, true, b_x0),
            (1, 0, true, b_x1),
            (0, -1, false, b_z0),
            (0, 1, false, b_z1),
        ];

        let mut new_links: Vec<(usize, ExtLink)> = Vec::new();
        for &(dx, dz, is_x, border_val) in &sides {
            let (nx, nz) = (tx + dx, tz + dz);
            if nx < 0 || nz < 0 || nx >= self.tiles_x as i32 || nz >= self.tiles_z as i32 {
                continue;
            }
            let nt = (nz as u32 * self.tiles_x + nx as u32) as usize;
            let ntile = &self.tiles[nt];
            if ntile.polys.is_empty() {
                continue;
            }
            let nsalt = self.tile_salts[nt];
            let tile = &self.tiles[t];

            // Collect neighbor border edges lying on the shared seam `border_val`.
            struct SeamEdge {
                poly: usize,
                a: Vec3,
                b: Vec3,
                smin: f32,
                smax: f32,
            }
            let coord = |v: Vec3| if is_x { v.z } else { v.x };
            let perp = |v: Vec3| if is_x { v.x } else { v.z };
            let mut n_edges: Vec<SeamEdge> = Vec::new();
            for (npi, npoly) in ntile.polys.iter().enumerate() {
                let nn = npoly.vert_count as usize;
                for ne in 0..nn {
                    if npoly.neighbors[ne] != NO_NEIGHBOR {
                        continue;
                    }
                    let na = ntile.verts[npoly.verts[ne] as usize];
                    let nb = ntile.verts[npoly.verts[(ne + 1) % nn] as usize];
                    if (perp(na) - border_val).abs() <= eps && (perp(nb) - border_val).abs() <= eps
                    {
                        let ca = coord(na);
                        let cb = coord(nb);
                        let (smin, smax) = if ca <= cb { (ca, cb) } else { (cb, ca) };
                        if smax - smin > min_overlap {
                            n_edges.push(SeamEdge {
                                poly: npi,
                                a: na,
                                b: nb,
                                smin,
                                smax,
                            });
                        }
                    }
                }
            }
            if n_edges.is_empty() {
                continue;
            }

            // Match each border edge of tile `t` against overlapping neighbor seam edges.
            for (pi, poly) in tile.polys.iter().enumerate() {
                let n = poly.vert_count as usize;
                for e in 0..n {
                    if poly.neighbors[e] != NO_NEIGHBOR {
                        continue;
                    }
                    let a = tile.verts[poly.verts[e] as usize];
                    let b = tile.verts[poly.verts[(e + 1) % n] as usize];
                    if (perp(a) - border_val).abs() > eps || (perp(b) - border_val).abs() > eps {
                        continue;
                    }
                    let ca = coord(a);
                    let cb = coord(b);
                    let span = cb - ca;
                    if span.abs() <= min_overlap {
                        continue;
                    }
                    let (smin, smax) = if ca <= cb { (ca, cb) } else { (cb, ca) };
                    for ne in &n_edges {
                        let omin = smin.max(ne.smin);
                        let omax = smax.min(ne.smax);
                        if omax - omin <= min_overlap {
                            continue;
                        }
                        // Compare heights at both overlap endpoints to handle ramps & multi-story decks.
                        let y_on = |p0: Vec3, p1: Vec3, c0: f32, c1: f32, c: f32| -> f32 {
                            let u = ((c - c0) / (c1 - c0)).clamp(0.0, 1.0);
                            p0.y + (p1.y - p0.y) * u
                        };
                        let nca = coord(ne.a);
                        let ncb = coord(ne.b);
                        let y_a0 = y_on(a, b, ca, cb, omin);
                        let y_b0 = y_on(ne.a, ne.b, nca, ncb, omin);
                        let y_a1 = y_on(a, b, ca, cb, omax);
                        let y_b1 = y_on(ne.a, ne.b, nca, ncb, omax);
                        if (y_a0 - y_b0).abs() > climb_tol && (y_a1 - y_b1).abs() > climb_tol {
                            continue;
                        }
                        let t0 = ((omin - ca) / span).clamp(0.0, 1.0);
                        let t1 = ((omax - ca) / span).clamp(0.0, 1.0);
                        let (lo, hi) = if t0 <= t1 { (t0, t1) } else { (t1, t0) };
                        let bmin = (lo * 255.0).round().clamp(0.0, 255.0) as u8;
                        let bmax = (hi * 255.0).round().clamp(0.0, 255.0) as u8;
                        if bmax <= bmin {
                            continue;
                        }
                        new_links.push((
                            pi,
                            ExtLink {
                                target: poly_ref_with_salt(nsalt, nt, ne.poly),
                                next: NO_LINK,
                                edge: e as u8,
                                bmin,
                                bmax,
                            },
                        ));
                    }
                }
            }
        }

        // Deterministic ascending order per polygon: (poly, edge, bmin, target).
        // Insert in reverse so traversing `first_link -> next` visits in ascending order.
        new_links.sort_unstable_by_key(|&(pi, l)| (pi, l.edge, l.bmin, l.target));
        let tile = &mut self.tiles[t];
        for (pi, mut link) in new_links.into_iter().rev() {
            link.next = tile.polys[pi].first_link;
            let idx = tile.links.len() as u32;
            tile.links.push(link);
            tile.polys[pi].first_link = idx;
        }
    }
}

/// Runs `rerecast`'s watershed region builder, contour simplifier, convex
/// polygon mesh builder (`MAX_VERTS = 6`), and `DetailNavmesh` builder on one
/// tile's [`CompactHeightfield`], converting to Origin's CCW winding and
/// building the tile's 16-bit quantized `BVTree`.
fn build_tile_from_chf(chf_in: &CompactHeightfield, params: &NavParams) -> Tile {
    if chf_in.spans.is_empty() || !chf_in.areas.iter().any(AreaType::is_walkable) {
        return Tile::default();
    }
    let mut chf = chf_in.clone();
    let border_size = chf.border_size;
    chf.build_distance_field();
    if chf.build_regions(border_size, 4, 20).is_err() {
        return Tile::default();
    }
    let max_edge_len = ((12.0 / params.cell_size).round().clamp(4.0, 64.0)) as u16;
    let cset = chf.build_contours(
        params.max_error,
        max_edge_len,
        BuildContoursFlags::TESSELLATE_SOLID_WALL_EDGES,
    );
    let Ok(pmesh) = cset.into_polygon_mesh(MAX_VERTS as u16) else {
        return Tile::default();
    };
    let npolys = pmesh.polygon_count();
    if npolys == 0 || pmesh.vertices.is_empty() {
        return Tile::default();
    }
    let sample_dist = (params.cell_size * 6.0).max(0.9);
    let sample_max_error = params.cell_height.max(0.05);
    let dmesh = DetailNavmesh::new(&pmesh, &chf, sample_dist, sample_max_error).ok();

    let cs = pmesh.cell_size;
    let ch = pmesh.cell_height;
    let orig = pmesh.aabb.min;
    let verts: Vec<Vec3> = pmesh
        .vertices
        .iter()
        .map(|v| {
            Vec3::new(
                orig.x + v.x as f32 * cs,
                orig.y + v.y as f32 * ch,
                orig.z + v.z as f32 * cs,
            )
        })
        .collect();

    let nvp = pmesh.max_vertices_per_polygon as usize;
    let mut polys = Vec::with_capacity(npolys);
    let mut detail_meshes = Vec::with_capacity(npolys);
    let mut detail_verts = Vec::new();
    let mut detail_tris = Vec::new();

    for pi in 0..npolys {
        let pv = &pmesh.polygons[pi * nvp..(pi + 1) * nvp];
        let pn = &pmesh.polygon_neighbors[pi * nvp..(pi + 1) * nvp];
        let n = pv
            .iter()
            .position(|&v| v == PolygonNavmesh::NO_INDEX)
            .unwrap_or(nvp)
            .min(MAX_VERTS);
        if n < 3 {
            continue;
        }
        // Reverse winding from rerecast (`area2 < 0` inside) to Origin's CCW
        // convention (`(b - a).perp_dot(p - a) >= 0` inside):
        //   new_v[k]  = old_v[n - 1 - k]
        //   new_nb[k] = old_nb[(n - 2 - k + n) % n]
        let mut v_arr = [0u16; MAX_VERTS];
        let mut nb_arr = [NO_NEIGHBOR; MAX_VERTS];
        for k in 0..n {
            v_arr[k] = pv[n - 1 - k];
            let old_edge = (2 * n - 2 - k) % n;
            let nb = pn[old_edge];
            nb_arr[k] = if nb == PolygonNavmesh::NO_CONNECTION
                || (nb & RegionId::BORDER_REGION.bits()) != 0
            {
                NO_NEIGHBOR
            } else {
                nb
            };
        }
        let area = recast_to_origin_area(pmesh.areas[pi]);
        let region = pmesh.regions[pi].bits();

        // Extract DetailMesh sub-mesh, storing ONLY extra vertices beyond `n`
        // and remapping polygon vertex indices `< n` via `n - 1 - idx`.
        let mut dm = DetailMesh::default();
        if let Some(ref d) = dmesh
            && let Some(sub) = d.meshes.get(pi)
        {
            let vbase = sub.base_vertex_index as usize;
            let vcnt = sub.vertex_count as usize;
            let tbase = sub.base_triangle_index as usize;
            let tcnt = sub.triangle_count as usize;
            let extra_start = detail_verts.len() as u32;
            let extra_count = vcnt.saturating_sub(n);
            if extra_count > 0
                && let Some(slice) = d.vertices.get(vbase + n..vbase + vcnt)
            {
                for v in slice {
                    // Undo Recast's `+cell_height` debug-lift so detail vertices
                    // sit in the exact same vertical frame as polygon vertices.
                    detail_verts.push(Vec3::new(v.x, v.y - ch, v.z));
                }
            }
            let tri_start = detail_tris.len() as u32;
            let remap = |idx: u8| -> u8 {
                if (idx as usize) < n {
                    (n - 1 - idx as usize) as u8
                } else {
                    idx
                }
            };
            if let Some(tslice) = d.triangles.get(tbase..tbase + tcnt) {
                for &[a, b, c] in tslice {
                    detail_tris.push([remap(a), remap(b), remap(c)]);
                }
            }
            dm = DetailMesh {
                vert_base: extra_start,
                vert_count: extra_count as u16,
                tri_base: tri_start,
                tri_count: (detail_tris.len() as u32 - tri_start) as u16,
            };
        }

        polys.push(Poly {
            verts: v_arr,
            neighbors: nb_arr,
            vert_count: n as u8,
            area,
            region,
            first_link: NO_LINK,
        });
        detail_meshes.push(dm);
    }

    let (bmin, bmax, bv_tree) = build_bv_tree(&verts, &polys, &detail_meshes, &detail_verts);
    let (poly_areas, poly_area_prefix) = Tile::compute_poly_areas(&verts, &polys);
    Tile {
        verts,
        polys,
        detail_meshes,
        detail_verts,
        detail_tris,
        bv_tree,
        bmin,
        bmax,
        links: Vec::new(),
        layer_lz4: Vec::new(),
        poly_areas,
        poly_area_prefix,
    }
}
