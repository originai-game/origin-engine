//! A big mesh's triangles in blocks: a ground's grass, gravel or moss made
//! at run time is one mesh and one instance that reaches past every side of
//! the view, so culling instances draws all of it wherever the camera looks.
//!
//! Its indices are uploaded in the order of a grid's cells over its bounds,
//! a cell's in the order they were given, and the camera's passes draw the
//! ranges of the cells in view ([`Blocks::in_view`]). Every other pass draws
//! the same indices whole. The scene's mesh keeps the order it was given:
//! a raycast names a triangle by it.

use glam::{Mat4, Vec3};
use og_render_data::MeshData;
use std::ops::Range;

/// About how many triangles a block holds.
const TRIANGLES: usize = 1 << 15;
/// A mesh of fewer blocks than this is drawn whole.
const LEAST: usize = 4;
/// (A cell is named in 16 bits.)
const MOST: usize = 1024;

/// A mesh's blocks: each one's range of its uploaded indices and its box in
/// the mesh's space (min, max).
pub(crate) struct Blocks(Vec<(Range<u32>, Vec3, Vec3)>);

/// The blocks of `mesh` and its triangles block by block; none for a mesh
/// too small to gain.
pub(crate) fn cut(mesh: &MeshData) -> Option<(Blocks, Vec<u32>)> {
    let triangles = mesh.indices.as_chunks::<3>().0;
    let wanted = (triangles.len() / TRIANGLES).min(MOST);
    let count = mesh.vertices.len();
    if wanted < LEAST
        || triangles
            .as_flattened()
            .iter()
            .any(|&v| v as usize >= count)
    {
        return None;
    }
    let (lo, hi) = mesh.bounds()?;
    let extent = hi - lo;
    if !extent.is_finite() || extent.max_element() <= 0.0 {
        return None;
    }
    let grid = |edge: f32| (extent / edge).ceil().max(Vec3::ONE).as_usizevec3();
    let mut edge = extent.max_element() / wanted as f32;
    while grid(edge).element_product() > wanted {
        edge *= 1.05;
    }
    let cells = grid(edge);
    let cell = |t: &[u32; 3]| {
        let p = Vec3::from(mesh.vertices[t[0] as usize].position);
        let c = ((p - lo) / edge).as_usizevec3().min(cells - 1);
        (c.z * cells.y + c.y) * cells.x + c.x
    };
    // (Over the lanes: a ground is millions of triangles, met while loading.)
    let parts: Vec<_> = triangles.chunks(TRIANGLES).collect();
    let cell_of = og_lanes::map(og_lanes::Site::Mesh, &parts, 1, |part| {
        part.iter().map(|t| cell(t) as u16).collect::<Vec<_>>()
    });
    let mut start = vec![0u32; cells.element_product() + 1];
    for &c in cell_of.iter().flatten() {
        start[c as usize + 1] += 1;
    }
    for k in 1..start.len() {
        start[k] += start[k - 1];
    }
    let mut next = start.clone();
    let mut order = vec![0u32; triangles.len()];
    for (i, &c) in cell_of.iter().flatten().enumerate() {
        let at = &mut next[c as usize];
        order[*at as usize] = i as u32;
        *at += 1;
    }
    let ranges: Vec<_> = (start.windows(2).map(|w| w[0]..w[1]))
        .filter(|r| !r.is_empty())
        .collect();
    let blocks = og_lanes::map(og_lanes::Site::Mesh, &ranges, 1, |r| {
        let (lo, hi) = order[r.start as usize..r.end as usize]
            .iter()
            .flat_map(|&t| triangles[t as usize])
            .map(|v| Vec3::from(mesh.vertices[v as usize].position))
            .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
        (r.start * 3..r.end * 3, lo, hi)
    });
    Some((Blocks(blocks), order))
}

/// The index ranges of `blocks` whose boxes `visible` admits, neighbours
/// in the buffer merged into one range.
pub(crate) fn visible_ranges(
    blocks: &[(Range<u32>, Vec3, Vec3)],
    visible: impl Fn(Vec3, Vec3) -> bool,
) -> Vec<Range<u32>> {
    let mut out: Vec<Range<u32>> = Vec::new();
    for (r, lo, hi) in blocks {
        if r.is_empty() || !visible(*lo, *hi) {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.end == r.start => last.end = r.end,
            _ => out.push(r.clone()),
        }
    }
    out
}

impl Blocks {
    /// The index ranges that hold every triangle `visible` admits the world
    /// box of, of a mesh drawn at `places`.
    pub(crate) fn in_view(
        &self,
        places: &[Mat4],
        visible: impl Fn(Vec3, Vec3) -> bool,
    ) -> Vec<Range<u32>> {
        visible_ranges(&self.0, |lo, hi| {
            let (centre, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
            places.iter().any(|m| {
                let centre = m.transform_point3(centre);
                let half = m.x_axis.truncate().abs() * half.x
                    + m.y_axis.truncate().abs() * half.y
                    + m.z_axis.truncate().abs() * half.z;
                visible(centre - half, centre + half)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A strip of ground `quads` long, its triangles in a shuffled order.
    fn ground(quads: usize) -> MeshData {
        let mut mesh = MeshData::default();
        for i in 0..quads {
            // Coprime with every length used here, so each place comes once.
            let k = i * 7919 % quads;
            let (x, z) = ((k / 100) as f32 * 0.1, (k % 100) as f32 * 0.1);
            let at = mesh.vertices.len() as u32;
            for (dx, dz) in [(0.0, 0.0), (0.1, 0.0), (0.0, 0.1), (0.1, 0.1)] {
                mesh.vertices.push(og_render_data::Vertex {
                    position: [x + dx, (x * 3.0).sin() * 0.2, z + dz],
                    ..Default::default()
                });
            }
            mesh.indices
                .extend([0, 1, 2, 2, 1, 3].map(|corner| at + corner));
        }
        mesh
    }

    #[test]
    fn a_view_keeps_every_triangle_that_touches_it() {
        assert!(cut(&ground(1000)).is_none());
        let mesh = ground(150_000);
        let (blocks, order) = cut(&mesh).unwrap();
        let mut seen = order.clone();
        seen.sort_unstable();
        assert!(seen.iter().enumerate().all(|(i, &t)| i as u32 == t));

        // Turned a quarter and moved, with a view of a corner of it.
        let place = Mat4::from_translation(Vec3::new(5.0, 1.0, -3.0))
            * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let (from, to) = (Vec3::new(4.0, -9.0, -40.0), Vec3::new(9.0, 9.0, -20.0));
        let touches = |lo: Vec3, hi: Vec3| lo.cmple(to).all() && hi.cmpge(from).all();
        let ranges = blocks.in_view(&[place], touches);
        let drawn = |i: usize| ranges.iter().any(|r| r.contains(&(i as u32 * 3)));
        for (i, &t) in order.iter().enumerate() {
            let corners = [0, 1, 2].map(|c| {
                let v = mesh.indices[t as usize * 3 + c] as usize;
                place.transform_point3(Vec3::from(mesh.vertices[v].position))
            });
            let lo = corners[0].min(corners[1]).min(corners[2]);
            let hi = corners[0].max(corners[1]).max(corners[2]);
            assert!(!touches(lo, hi) || drawn(i), "triangle {t} is missing");
        }
        let kept: u32 = ranges.iter().map(|r| r.end - r.start).sum();
        assert!((kept as usize) < mesh.indices.len() / 2, "{kept} indices");
    }
}
