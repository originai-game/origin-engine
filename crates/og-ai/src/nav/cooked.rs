//! The cooked navmesh (`og.NavMesh`): what og-cook bakes, decoded into
//! this module's [`NavGridMeta`], Detour-grade [`Tile`]s (with `DetailMesh`,
//! 16-bit quantized `BVTree`, and LZ4-compressed `CompactHeightfield` tile
//! layers), baked areas, and off-mesh links.

use og_bundle::format;
use og_bundle::runtime::{Bundle, LoadError, invalid, one, table};
use og_core::glam::Vec3;

/// The navmesh loaders of a cooked bundle: bring it into scope to call
/// them on a [`Bundle`].
pub trait BundleNav {
    /// Decodes a navmesh blob (`og.NavMesh`): the grid metadata and pre-built
    /// Detour tiles (connect cross-tile portals via [`super::NavMesh::from_tiles`]).
    fn navmesh(
        &self,
        id: &str,
        bytes: &[u8],
    ) -> Result<(super::NavGridMeta, Vec<super::Tile>), LoadError>;

    /// A navmesh blob's baked areas (the `areas` section, each a byte area id
    /// then its shape; empty in a blob without areas), re-stamped when an
    /// obstacle rebuilds a tile ([`super::NavMesh::from_tiles_with_areas`]).
    fn navmesh_areas(&self, id: &str, bytes: &[u8]) -> Result<Vec<(super::Shape, u8)>, LoadError>;

    /// A navmesh blob's baked off-mesh links (the `links` section, each a `u32`
    /// id then the link; empty in a blob without links).
    fn navmesh_links(&self, id: &str, bytes: &[u8]) -> Result<Vec<(u32, super::Link)>, LoadError>;
}

#[inline]
fn unpack_u16_pair(v: u32) -> (u16, u16) {
    ((v & 0xffff) as u16, (v >> 16) as u16)
}

impl BundleNav for Bundle {
    fn navmesh(
        &self,
        id: &str,
        bytes: &[u8],
    ) -> Result<(super::NavGridMeta, Vec<super::Tile>), LoadError> {
        let blob = self.blob::<format::NavMesh>(id, bytes)?;
        let m = one::<format::NavMeshMeta>(&blob)?;
        let tiles_rows = table::<format::NavTileRow>(&blob, "tiles")?;
        let verts_rows = table::<format::NavVertRow>(&blob, "verts")?;
        let polys_rows = table::<format::NavPolyRow>(&blob, "polys")?;
        let bv_rows = table::<format::NavBvNodeRow>(&blob, "bv_nodes")?;
        let dv_bytes = blob.raw("detail_verts")?;
        let dt_bytes = blob.raw("detail_tris")?;
        let layers_bytes = blob.raw("tile_layers_lz4")?;

        if dv_bytes.len() % 12 != 0 {
            return Err(invalid(&blob, "detail_verts is not whole Vec3 triples"));
        }
        if dt_bytes.len() % 3 != 0 {
            return Err(invalid(&blob, "detail_tris is not whole u8 triples"));
        }
        let all_detail_verts: Vec<Vec3> = dv_bytes
            .as_chunks::<12>()
            .0
            .iter()
            .map(|c| {
                Vec3::new(
                    f32::from_le_bytes(c[0..4].try_into().unwrap()),
                    f32::from_le_bytes(c[4..8].try_into().unwrap()),
                    f32::from_le_bytes(c[8..12].try_into().unwrap()),
                )
            })
            .collect();
        let all_detail_tris: Vec<[u8; 3]> = dt_bytes.as_chunks::<3>().0.to_vec();

        let params = super::NavParams {
            cell_size: m.cell_size,
            cell_height: m.cell_height,
            agent_height: m.agent_height,
            agent_radius: m.agent_radius,
            agent_climb: m.agent_climb,
            max_slope: m.max_slope,
            tile_size: m.tile_size,
            max_error: m.max_error,
        };
        let meta = super::NavGridMeta {
            params,
            origin: Vec3::new(m.origin_x, m.origin_y, m.origin_z),
            width: m.width,
            depth: m.depth,
            tiles_x: m.tiles_x,
            tiles_z: m.tiles_z,
            border_size: m.border_size as u16,
        };
        if tiles_rows.len() != meta.tile_count() {
            return Err(invalid(
                &blob,
                "tile count does not match tiles_x * tiles_z",
            ));
        }

        let mut out = Vec::with_capacity(tiles_rows.len());
        for t in &tiles_rows {
            let vs = verts_rows
                .get(t.vert_first as usize..(t.vert_first + t.vert_count) as usize)
                .ok_or_else(|| invalid(&blob, "a tile's vertices are out of range"))?;
            let ps = polys_rows
                .get(t.poly_first as usize..(t.poly_first + t.poly_count) as usize)
                .ok_or_else(|| invalid(&blob, "a tile's polygons are out of range"))?;
            let bvs = bv_rows
                .get(t.bv_first as usize..(t.bv_first + t.bv_count) as usize)
                .ok_or_else(|| invalid(&blob, "a tile's bv_nodes are out of range"))?;
            let dvs = all_detail_verts
                .get(
                    t.detail_vert_first as usize
                        ..(t.detail_vert_first + t.detail_vert_count) as usize,
                )
                .ok_or_else(|| invalid(&blob, "a tile's detail_verts are out of range"))?;
            let dts = all_detail_tris
                .get(
                    t.detail_tri_first as usize..(t.detail_tri_first + t.detail_tri_count) as usize,
                )
                .ok_or_else(|| invalid(&blob, "a tile's detail_tris are out of range"))?;
            let layer_lz4 = layers_bytes
                .get(t.layer_offset as usize..(t.layer_offset + t.layer_len) as usize)
                .ok_or_else(|| invalid(&blob, "a tile's layer_lz4 slice is out of range"))?
                .to_vec();

            let verts: Vec<Vec3> = vs.iter().map(|v| Vec3::new(v.x, v.y, v.z)).collect();
            let mut polys = Vec::with_capacity(ps.len());
            let mut detail_meshes = Vec::with_capacity(ps.len());
            for p in ps {
                let (v0, v1) = unpack_u16_pair(p.verts_01);
                let (v2, v3) = unpack_u16_pair(p.verts_23);
                let (v4, v5) = unpack_u16_pair(p.verts_45);
                let (n0, n1) = unpack_u16_pair(p.neis_01);
                let (n2, n3) = unpack_u16_pair(p.neis_23);
                let (n4, n5) = unpack_u16_pair(p.neis_45);
                let vert_count = (p.meta_packed & 0xff) as u8;
                let area = ((p.meta_packed >> 8) & 0xff) as u8;
                let region = (p.meta_packed >> 16) as u16;
                let (dv_cnt, dt_cnt) = unpack_u16_pair(p.detail_counts);
                let v_arr = [v0, v1, v2, v3, v4, v5];
                if (vert_count as usize) < 3
                    || (vert_count as usize) > super::MAX_VERTS
                    || v_arr[..vert_count as usize]
                        .iter()
                        .any(|&vi| vi as usize >= verts.len())
                {
                    return Err(invalid(&blob, "a polygon names a vertex its tile lacks"));
                }
                polys.push(super::Poly {
                    verts: v_arr,
                    neighbors: [n0, n1, n2, n3, n4, n5],
                    vert_count,
                    area,
                    region,
                    first_link: super::mesh::NO_LINK,
                });
                detail_meshes.push(super::DetailMesh {
                    vert_base: p.detail_vert_base,
                    vert_count: dv_cnt,
                    tri_base: p.detail_tri_base,
                    tri_count: dt_cnt,
                });
            }
            let bv_tree = bvs
                .iter()
                .map(|b| {
                    let (bmin_x, bmin_y) = unpack_u16_pair(b.bmin_xy);
                    let (bmin_z, bmax_x) = unpack_u16_pair(b.bmin_z_bmax_x);
                    let (bmax_y, bmax_z) = unpack_u16_pair(b.bmax_yz);
                    super::BvNode {
                        bmin: [bmin_x, bmin_y, bmin_z],
                        bmax: [bmax_x, bmax_y, bmax_z],
                        i: b.index,
                    }
                })
                .collect();

            let (poly_areas, poly_area_prefix) = super::Tile::compute_poly_areas(&verts, &polys);
            out.push(super::Tile {
                verts,
                polys,
                detail_meshes,
                detail_verts: dvs.to_vec(),
                detail_tris: dts.to_vec(),
                bv_tree,
                bmin: Vec3::new(t.bmin_x, t.bmin_y, t.bmin_z),
                bmax: Vec3::new(t.bmax_x, t.bmax_y, t.bmax_z),
                links: Vec::new(),
                layer_lz4,
                poly_areas,
                poly_area_prefix,
            });
        }
        Ok((meta, out))
    }

    fn navmesh_areas(&self, id: &str, bytes: &[u8]) -> Result<Vec<(super::Shape, u8)>, LoadError> {
        let blob = self.blob::<format::NavMesh>(id, bytes)?;
        let mut b = blob.raw_opt("areas").unwrap_or_default();
        let mut out = Vec::new();
        while let Some((&area, rest)) = b.split_first() {
            b = rest;
            let shape = super::Shape::read(&mut b)
                .ok_or_else(|| invalid(&blob, "an area's shape is cut short"))?;
            out.push((shape, area));
        }
        Ok(out)
    }

    fn navmesh_links(&self, id: &str, bytes: &[u8]) -> Result<Vec<(u32, super::Link)>, LoadError> {
        let blob = self.blob::<format::NavMesh>(id, bytes)?;
        let mut b = blob.raw_opt("links").unwrap_or_default();
        let mut out = Vec::new();
        while b.len() >= 4 {
            let link = u32::from_le_bytes(b[..4].try_into().unwrap());
            b = &b[4..];
            let l =
                super::Link::read(&mut b).ok_or_else(|| invalid(&blob, "a link is cut short"))?;
            out.push((link, l));
        }
        if !b.is_empty() {
            return Err(invalid(&blob, "the links section ends inside a link"));
        }
        Ok(out)
    }
}
