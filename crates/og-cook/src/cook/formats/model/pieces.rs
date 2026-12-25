//! Coarser levels of a cutout aggregate: a scan's needle cards, a hedge's
//! leaves, any alpha-tested primitive made of hundreds of small pieces
//! that share no vertex. An edge collapse cannot reduce such a mesh
//! without merging pieces and changing what they cover, so a level drops
//! whole pieces and draws the kept ones larger about their own centres,
//! covering as much (`thin_leaves` does the same for authored leaves,
//! which name their anchors; here a piece is found by its connectivity).
//! The kept ones are then simplified one by one, within what the level's
//! error is on the screen ([`simplify`]): a scanned needle card is some
//! seventeen triangles that a far crown shows as a few pixels.
//!
//! A level has one error bound for every piece: a piece of radius `r`
//! kept one in `s` grows by `√s` and its farthest vertex moves
//! `r (√s − 1)`, so small pieces thin sooner than large ones and no
//! vertex of the level moves farther than the level's error.
//!
//! An aggregate of more than [`BLOCK_TRIANGLES`] triangles is cooked in
//! blocks ([`blocks`]): a scanned crown's needles stand metres apart, and
//! as one primitive its nearest bough would hold every other at its level.

use super::primitive::FVertex;
use glam::Vec3;
use std::collections::HashMap;

/// The fewest pieces an aggregate has. Dropped pieces are covered by the
/// larger ones beside them only where pieces are many and overlap at
/// random; a few panels side by side are not thinned.
pub(super) const PIECES_MIN: usize = 256;

/// The most triangles of an aggregate that turn levels together: what a
/// block draws finer than its far side needs, at the worst. Every block
/// is a mesh of its own to draw, batch and trace (the probe GI keeps a
/// bottom level per mesh, as fine as its size in the world), so a block is
/// a bough or two and not a twig.
pub(super) const BLOCK_TRIANGLES: usize = 1 << 17;

/// The largest stride of a piece: its kept pieces draw 32 times as large.
const STRIDE_MAX: u32 = 1024;

/// The least share of its area a simplified piece keeps. It draws larger
/// to cover what it lost, and more than this would change its outline.
const AREA_KEPT: f32 = 0.75;

/// How often a piece that lost more than [`AREA_KEPT`] allows is tried
/// again at half the error, before it is drawn as it is.
const TRIES: u32 = 6;

struct Piece {
    centre: Vec3,
    radius: f32,
    triangles: u32,
    /// Its place among the pieces of about its radius, in the order the
    /// mesh draws them: one in `s` of those are kept, evenly, and every
    /// piece a coarser level keeps is one the finer levels keep.
    rank: u32,
}

impl Piece {
    /// The largest power-of-two stride whose growth moves no vertex
    /// farther than `error`.
    fn stride(&self, error: f32) -> u32 {
        let most = (error / self.radius.max(f32::MIN_POSITIVE) + 1.0).powi(2);
        if most >= STRIDE_MAX as f32 {
            return STRIDE_MAX;
        }
        1 << (most.max(1.0) as u32).ilog2()
    }

    fn kept(&self, stride: u32) -> bool {
        self.rank.is_multiple_of(stride)
    }
}

/// The pieces of the mesh `indices` over `positions` (triangles joined
/// through vertices at one position) and each triangle's piece; `None`
/// unless they make an aggregate.
fn pieces(positions: &[[f32; 3]], indices: &[u32]) -> Option<(Vec<Piece>, Vec<u32>)> {
    if indices.len() / 3 < PIECES_MIN {
        return None;
    }
    // Vertices split by a seam (other normals or UVs) still join.
    let mut at: HashMap<[u32; 3], u32> = HashMap::new();
    let mut parent: Vec<u32> = Vec::new();
    let mut node = vec![u32::MAX; positions.len()];
    for &i in indices {
        if node[i as usize] == u32::MAX {
            let next = parent.len() as u32;
            let n = *at
                .entry(positions[i as usize].map(f32::to_bits))
                .or_insert(next);
            if n == next {
                parent.push(next);
            }
            node[i as usize] = n;
        }
    }
    fn find(parent: &mut [u32], mut x: u32) -> u32 {
        while parent[x as usize] != x {
            parent[x as usize] = parent[parent[x as usize] as usize];
            x = parent[x as usize];
        }
        x
    }
    for tri in indices.as_chunks::<3>().0 {
        let a = find(&mut parent, node[tri[0] as usize]);
        for &v in &tri[1..] {
            let b = find(&mut parent, node[v as usize]);
            parent[b as usize] = a;
        }
    }
    let mut piece_of_root: HashMap<u32, u32> = HashMap::new();
    let mut bounds: Vec<(Vec3, Vec3, u32)> = Vec::new();
    let mut of: Vec<u32> = Vec::with_capacity(indices.len() / 3);
    for tri in indices.as_chunks::<3>().0 {
        let root = find(&mut parent, node[tri[0] as usize]);
        let next = bounds.len() as u32;
        let p = *piece_of_root.entry(root).or_insert(next);
        if p == next {
            bounds.push((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN), 0));
        }
        let b = &mut bounds[p as usize];
        for &v in tri {
            let q = Vec3::from(positions[v as usize]);
            b.0 = b.0.min(q);
            b.1 = b.1.max(q);
        }
        b.2 += 1;
        of.push(p);
    }
    if bounds.len() < PIECES_MIN {
        return None;
    }
    let mut out: Vec<Piece> = bounds
        .iter()
        .map(|&(lo, hi, triangles)| Piece {
            centre: (lo + hi) * 0.5,
            radius: 0.0,
            triangles,
            rank: 0,
        })
        .collect();
    for (tri, &p) in indices.as_chunks::<3>().0.iter().zip(&of) {
        let piece = &mut out[p as usize];
        for &v in tri {
            let d = Vec3::from(positions[v as usize]).distance(piece.centre);
            piece.radius = piece.radius.max(d);
        }
    }
    // Rank within a size class (radii within √2 of each other): pieces of
    // one class share a stride or differ by one doubling, so the kept ones
    // stay evenly spread however large and small pieces alternate.
    let mut seen: HashMap<i32, u32> = HashMap::new();
    for piece in &mut out {
        let class = (piece.radius.max(f32::MIN_POSITIVE).log2() * 2.0).floor() as i32;
        let n = seen.entry(class).or_insert(0);
        piece.rank = *n;
        *n += 1;
    }
    Some((out, of))
}

/// An aggregate of more than `most` triangles ([`BLOCK_TRIANGLES`]), in
/// blocks: each the triangles of the pieces in one box, in the mesh's
/// order, for a primitive of its own with its own levels and bounds. A
/// block is halved across its longest side, where half its triangles lie,
/// while it holds more than that and both halves stay aggregates. `None`
/// when the mesh is not an aggregate or is one block.
pub(super) fn blocks(
    positions: &[[f32; 3]],
    indices: &[u32],
    most: usize,
) -> Option<Vec<Vec<u32>>> {
    if indices.len() / 3 <= most {
        return None;
    }
    let (pieces, of) = pieces(positions, indices)?;
    let mut open: Vec<Vec<u32>> = vec![(0..pieces.len() as u32).collect()];
    let mut block = vec![0u32; pieces.len()];
    let mut blocks = 0;
    while let Some(mut ids) = open.pop() {
        let triangles = |ids: &[u32]| -> usize {
            ids.iter()
                .map(|&p| pieces[p as usize].triangles as usize)
                .sum()
        };
        let all = triangles(&ids);
        if all > most {
            let (lo, hi) = ids.iter().fold(
                (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                |(lo, hi), &p| {
                    let c = pieces[p as usize].centre;
                    (lo.min(c), hi.max(c))
                },
            );
            let axis = (hi - lo).max_position();
            ids.sort_by(|&a, &b| {
                pieces[a as usize].centre[axis].total_cmp(&pieces[b as usize].centre[axis])
            });
            let mut near = 0;
            let cut = ids
                .iter()
                .position(|&p| {
                    near += pieces[p as usize].triangles as usize;
                    near * 2 >= all
                })
                .map_or(ids.len(), |i| i + 1);
            if cut >= PIECES_MIN && ids.len() - cut >= PIECES_MIN {
                let far = ids.split_off(cut);
                open.push(far);
                open.push(ids);
                continue;
            }
        }
        for p in ids {
            block[p as usize] = blocks;
        }
        blocks += 1;
    }
    if blocks < 2 {
        return None;
    }
    let mut out = vec![Vec::new(); blocks as usize];
    for (tri, &p) in indices.as_chunks::<3>().0.iter().zip(&of) {
        out[block[p as usize] as usize].extend_from_slice(tri);
    }
    Some(out)
}

/// Simplifies one piece, the triangles `corners` (places in the full mesh
/// `indices`), as a level draws it, `scale` times its size, moving its
/// surface no farther than `error`. Returns its corners and its size: at
/// least [`AREA_KEPT`] of its area stays, and it grows by what it lost.
/// Alone and about its own centre: beside pieces metres away, a millimetre
/// is lost in the simplifier's rounding.
fn simplify(
    verts: &[FVertex],
    indices: &[u32],
    centre: Vec3,
    corners: &[u32],
    scale: f32,
    error: f32,
) -> (Vec<u32>, f32) {
    let mut corner_of: Vec<u32> = Vec::new();
    let mut used: Vec<u32> = Vec::new();
    let mut local: HashMap<u32, u32> = HashMap::new();
    let triangles: Vec<u32> = corners
        .iter()
        .map(|&c| {
            let i = indices[c as usize];
            *local.entry(i).or_insert_with(|| {
                used.push(i);
                corner_of.push(c);
                used.len() as u32 - 1
            })
        })
        .collect();
    let points: Vec<[f32; 3]> = used
        .iter()
        .map(|&i| ((Vec3::from(verts[i as usize].p) - centre) * scale).to_array())
        .collect();
    let attributes: Vec<[f32; 9]> = used
        .iter()
        .map(|&i| {
            let v = &verts[i as usize];
            [
                v.n[0], v.n[1], v.n[2], v.uv[0], v.uv[1], v.c[0], v.c[1], v.c[2], v.c[3],
            ]
        })
        .collect();
    let area = |triangles: &[u32]| -> f32 {
        (triangles.as_chunks::<3>().0.iter())
            .map(|t| {
                let [a, b, c] = t.map(|v| Vec3::from(points[v as usize]));
                (b - a).cross(c - a).length() * 0.5
            })
            .sum()
    };
    let chart: f32 = (triangles.as_chunks::<3>().0.iter())
        .map(|t| {
            let [a, b, c] = t.map(|v| glam::Vec2::from(verts[used[v as usize] as usize].uv));
            (b - a).perp_dot(c - a).abs() * 0.5
        })
        .sum();
    let full = area(&triangles);
    // A texel sliding over the surface counts as far as it slides.
    let metres_per_uv = if chart > 0.0 {
        (full / chart).sqrt()
    } else {
        0.0
    };
    let adapter = meshopt::VertexDataAdapter::new(bytemuck::cast_slice(&points), 12, 0)
        .expect("12-byte positions");
    let mut tolerance = error;
    for _ in 0..TRIES {
        // A normal or a colour a third of the way to its opposite counts
        // as the whole error.
        let mut weights = [3.0 * tolerance; 9];
        weights[3..5].fill(metres_per_uv);
        let simple = meshopt::simplify_with_attributes_and_locks(
            &triangles,
            &adapter,
            bytemuck::cast_slice(&attributes),
            &weights,
            std::mem::size_of::<[f32; 9]>(),
            &vec![false; points.len()],
            0,
            tolerance,
            meshopt::SimplifyOptions::ErrorAbsolute,
            None,
        );
        let left = area(&simple);
        if left > 0.0 && left >= AREA_KEPT * full {
            let corners = simple.iter().map(|&v| corner_of[v as usize]).collect();
            return (corners, scale * (full / left).sqrt().max(1.0));
        }
        tolerance *= 0.5;
    }
    (corners.to_vec(), scale)
}

/// One thinned level.
struct Level {
    /// How far its farthest vertex stands from where the full mesh has it.
    moved: f32,
    /// Its triangles' corners, each a place in the full mesh's indices.
    corners: Vec<u32>,
    /// How many times its size each piece is drawn.
    scale: Vec<f32>,
}

/// An aggregate's thinned levels, decided from its welded full mesh and
/// made once its vertices are quantised ([`Thinned::level`]): a level's
/// kept pieces draw copies of their vertices, moved to where the level
/// draws them.
pub(super) struct Thinned {
    pieces: Vec<Piece>,
    /// Each triangle's piece, in the full mesh's order.
    of: Vec<u32>,
    levels: Vec<Level>,
}

impl Thinned {
    /// The thinned levels of the aggregate `indices` (the full mesh): for
    /// each of `fractions` after the first (the level's share of the full
    /// mesh's triangles), the smallest error bound that draws no more,
    /// its pieces then simplified. A level that would keep too few pieces
    /// ends the list. `None` when the mesh is not an aggregate or has no
    /// such level.
    pub(super) fn plan(verts: &[FVertex], indices: &[u32], fractions: &[f32]) -> Option<Self> {
        let positions: Vec<[f32; 3]> = verts.iter().map(|v| v.p).collect();
        let (pieces, of) = pieces(&positions, indices)?;
        let total = indices.len() / 3;
        let mut corners_of: Vec<Vec<u32>> = vec![Vec::new(); pieces.len()];
        for (c, &piece) in of.iter().enumerate() {
            let c = 3 * c as u32;
            corners_of[piece as usize].extend([c, c + 1, c + 2]);
        }
        // The triangles and pieces that stay with this error bound.
        let cost = |error: f32| {
            pieces
                .iter()
                .filter(|p| p.kept(p.stride(error)))
                .fold((0usize, 0usize), |(triangles, kept), p| {
                    (triangles + p.triangles as usize, kept + 1)
                })
        };
        let widest = pieces.iter().map(|p| p.radius).fold(0.0f32, f32::max);
        // Past this every piece is at the largest stride.
        let most = widest * ((STRIDE_MAX as f32).sqrt() - 1.0);
        let mut levels: Vec<Level> = Vec::new();
        let mut thinnest = total;
        let mut previous = total;
        for &fraction in fractions.iter().skip(1) {
            if !(fraction > 0.0 && fraction < 1.0) {
                continue;
            }
            let target = (total as f64 * fraction as f64) as usize;
            if cost(most).0 > target {
                break;
            }
            let (mut lo, mut hi) = (0.0f32, most);
            for _ in 0..32 {
                let mid = (lo + hi) * 0.5;
                if cost(mid).0 > target {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let (triangles, kept) = cost(hi);
            if kept < super::primitive::THIN_LEAVES_MIN || triangles >= thinnest {
                break;
            }
            thinnest = triangles;
            let mut scale: Vec<f32> = pieces
                .iter()
                .map(|p| {
                    let stride = p.stride(hi);
                    if p.kept(stride) {
                        (stride as f32).sqrt()
                    } else {
                        0.0
                    }
                })
                .collect();
            let farthest = |scale: &[f32]| {
                pieces
                    .iter()
                    .zip(scale)
                    .map(|(p, s)| p.radius * (s - 1.0))
                    .fold(0.0f32, f32::max)
            };
            let error = farthest(&scale) / og_render_data::lod::LOD_THINNED_PIXELS;
            let mut corners = Vec::new();
            for ((piece, own), scale) in pieces.iter().zip(&corners_of).zip(&mut scale) {
                if *scale > 0.0 {
                    let simple = simplify(verts, indices, piece.centre, own, *scale, error);
                    corners.extend(simple.0);
                    *scale = simple.1;
                }
            }
            if corners.len() / 3 >= previous {
                continue;
            }
            previous = corners.len() / 3;
            let finer = levels.last().map_or(0.0, |l| l.moved);
            levels.push(Level {
                moved: farthest(&scale).max(finer),
                corners,
                scale,
            });
        }
        (!levels.is_empty()).then_some(Thinned { pieces, of, levels })
    }

    /// How many levels after the full mesh.
    pub(super) fn levels(&self) -> usize {
        self.levels.len()
    }

    /// How far level `k`'s farthest vertex stands from where the full
    /// mesh has it: the level's error.
    pub(super) fn error(&self, k: usize) -> f32 {
        self.levels[k].moved
    }

    /// The box of everything the levels draw: a kept piece reaches past
    /// the full mesh's own.
    pub(super) fn bounds(&self) -> (Vec3, Vec3) {
        let mut out = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for (i, p) in self.pieces.iter().enumerate() {
            let scale = self.levels.iter().map(|l| l.scale[i]).fold(1.0, f32::max);
            let reach = Vec3::splat(p.radius * scale);
            out = (out.0.min(p.centre - reach), out.1.max(p.centre + reach));
        }
        out
    }

    /// Level `k`'s triangles. `full` is the full mesh's indices in the
    /// order [`Thinned::plan`] saw its triangles (welding keeps it);
    /// `copy` makes a vertex drawn `scale` times as far from `centre` and
    /// returns its index.
    pub(super) fn level(
        &self,
        k: usize,
        full: &[u32],
        mut copy: impl FnMut(u32, Vec3, f32) -> u32,
    ) -> Vec<u32> {
        let level = &self.levels[k];
        let mut made: HashMap<u32, u32> = HashMap::new();
        level
            .corners
            .iter()
            .map(|&c| {
                let piece = self.of[c as usize / 3] as usize;
                let i = full[c as usize];
                *made
                    .entry(i)
                    .or_insert_with(|| copy(i, self.pieces[piece].centre, level.scale[piece]))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `count` cards of `size` at scattered places, each two triangles on
    /// four vertices of its own.
    fn cards(count: usize, size: impl Fn(usize) -> f32) -> (Vec<FVertex>, Vec<u32>) {
        let (mut verts, mut indices) = (Vec::new(), Vec::new());
        for i in 0..count {
            let at = Vec3::new((i % 32) as f32, (i / 32) as f32, (i * 5 % 11) as f32) * 2.0;
            let s = size(i);
            let base = verts.len() as u32;
            for (x, y) in [(0.0, 0.0), (s, 0.0), (s, s), (0.0, s)] {
                verts.push(FVertex {
                    p: (at + Vec3::new(x, y, 0.0)).to_array(),
                    ..Default::default()
                });
            }
            indices.extend([0, 1, 2, 2, 3, 0].map(|v| v + base));
        }
        (verts, indices)
    }

    fn area(verts: &[FVertex], indices: &[u32]) -> f32 {
        indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| Vec3::from(verts[i as usize].p));
                (b - a).cross(c - a).length() * 0.5
            })
            .sum()
    }

    /// Every level of the cards' plan for `fractions`, its vertices copied
    /// into `verts` (`sources`: the vertex each came from), with its error.
    fn thin(
        verts: &mut Vec<FVertex>,
        indices: &[u32],
        sources: &mut Vec<u32>,
        fractions: &[f32],
    ) -> Vec<(Vec<u32>, f32)> {
        let Some(plan) = Thinned::plan(verts, indices, fractions) else {
            return Vec::new();
        };
        (0..plan.levels())
            .map(|k| {
                let level = plan.level(k, indices, |i, centre, scale| {
                    let mut v = verts[i as usize];
                    v.p = (centre + (Vec3::from(v.p) - centre) * scale).to_array();
                    verts.push(v);
                    sources.push(sources[i as usize]);
                    verts.len() as u32 - 1
                });
                let (lo, hi) = plan.bounds();
                for &i in &level {
                    let p = Vec3::from(verts[i as usize].p);
                    assert!(p.cmpge(lo).all() && p.cmple(hi).all());
                }
                (level, plan.error(k))
            })
            .collect()
    }

    #[test]
    fn a_level_keeps_whole_pieces_and_the_area_they_covered() {
        let (mut verts, indices) = cards(1024, |_| 0.1);
        let mut sources: Vec<u32> = (0..verts.len() as u32).collect();
        let whole = area(&verts, &indices);
        let levels = thin(&mut verts, &indices, &mut sources, &[1.0, 0.5, 0.125]);
        assert_eq!(levels.len(), 2);
        for ((level, error), (share, stride)) in levels.iter().zip([(0.5, 2.0f32), (0.125, 8.0)]) {
            // Every kept card is whole: two triangles on four vertices.
            assert_eq!(level.len(), (1024.0 * share) as usize * 6);
            let mut used: Vec<u32> = level.to_vec();
            used.sort_unstable();
            used.dedup();
            assert_eq!(used.len(), level.len() / 6 * 4);
            assert!((area(&verts, level) / whole - 1.0).abs() < 1e-3);
            // A card's corner is half its diagonal from its centre.
            let moved = 0.1 * 0.5f32.sqrt() * (stride.sqrt() - 1.0);
            assert!((error - moved).abs() < 1e-4, "{error} {moved}");
        }
        // The coarser level's cards are among the finer level's.
        let first = |level: &[u32]| -> Vec<u32> {
            level
                .iter()
                .step_by(6)
                .map(|&i| sources[i as usize])
                .collect()
        };
        let finer = first(&levels[0].0);
        assert!(first(&levels[1].0).iter().all(|c| finer.contains(c)));
    }

    #[test]
    fn a_level_simplifies_the_pieces_it_keeps() {
        // Flat cards of 4 x 4 quads, every other two bent to a tent whose
        // ridge (as high as a quarter of its width) a level must keep.
        let (mut verts, mut indices) = (Vec::new(), Vec::new());
        for i in 0..1024usize {
            let at = Vec3::new((i % 32) as f32, (i / 32) as f32, (i * 5 % 11) as f32) * 2.0;
            let base = verts.len() as u32;
            for k in 0..25 {
                let (x, y) = ((k % 5) as f32 / 4.0, (k / 5) as f32 / 4.0);
                let z = if i / 2 % 2 == 0 {
                    0.0
                } else {
                    0.25 - (x - 0.5).abs() * 0.5
                };
                verts.push(FVertex {
                    p: (at + Vec3::new(x, y, z) * 0.1).to_array(),
                    n: [0.0, 0.0, 1.0],
                    uv: [x, y],
                    ..Default::default()
                });
            }
            for q in (0..20).filter(|q| q % 5 != 4) {
                indices.extend([q, q + 1, q + 6, q + 6, q + 5, q].map(|v| v + base));
            }
        }
        let whole = area(&verts, &indices);
        let mut sources: Vec<u32> = (0..verts.len() as u32).collect();
        let levels = thin(&mut verts, &indices, &mut sources, &[1.0, 0.5]);
        let level = &levels[0].0;
        // 512 cards stay: a flat one takes two triangles, a tent four.
        let of = |bent: usize| {
            (level.iter().step_by(3))
                .filter(|&&i| sources[i as usize] as usize / 50 % 2 == bent)
                .count()
        };
        assert_eq!((of(0), of(1)), (256 * 2, 256 * 4));
        assert!((area(&verts, level) / whole - 1.0).abs() < 1e-3);
    }

    #[test]
    fn small_pieces_thin_before_large_ones() {
        // One card in eight is ten times as large as the others.
        let (mut verts, indices) = cards(2048, |i| if i % 8 == 0 { 1.0 } else { 0.1 });
        let mut sources: Vec<u32> = (0..verts.len() as u32).collect();
        let levels = thin(&mut verts, &indices, &mut sources, &[1.0, 0.5]);
        let large = levels[0]
            .0
            .iter()
            .step_by(6)
            .filter(|&&i| sources[i as usize] / 4 % 8 == 0)
            .count();
        // All 256 large cards stay; the level's error is a small card's.
        assert_eq!(large, 256);
        assert!(levels[0].1 < 0.1);
    }

    #[test]
    fn a_large_aggregate_is_cooked_in_blocks_of_whole_pieces() {
        // 5 000 cards, 10 000 triangles: more than two blocks of 4 096 hold.
        let most = 4096;
        let (verts, indices) = cards(5000, |_| 0.1);
        let positions: Vec<[f32; 3]> = verts.iter().map(|v| v.p).collect();
        let blocks = blocks(&positions, &indices, most).unwrap();
        assert!(blocks.len() >= 3);
        // Every triangle is in one block, in the mesh's order, and no
        // card is shared: a block's vertices are its own.
        let mut owner = vec![usize::MAX; verts.len()];
        let mut seen = 0;
        for (b, block) in blocks.iter().enumerate() {
            assert!(block.len() / 3 <= most);
            assert!(block.len() / 6 >= PIECES_MIN);
            let first: Vec<u32> = block.iter().step_by(3).copied().collect();
            assert!(first.is_sorted());
            for &i in block {
                assert!(owner[i as usize] == usize::MAX || owner[i as usize] == b);
                owner[i as usize] = b;
            }
            seen += block.len();
        }
        assert_eq!(seen, indices.len());
        // A block is a place: together its cards span less than the mesh.
        let span = |block: &[u32]| {
            let (lo, hi) = block.iter().fold(
                (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                |(lo, hi), &i| {
                    let p = Vec3::from(positions[i as usize]);
                    (lo.min(p), hi.max(p))
                },
            );
            (hi - lo).max_element()
        };
        let whole = span(&indices);
        assert!(blocks.iter().all(|b| span(b) < 0.6 * whole));
        // As many triangles as one block holds are one primitive.
        let (verts, indices) = cards(most / 2, |_| 0.1);
        let positions: Vec<[f32; 3]> = verts.iter().map(|v| v.p).collect();
        assert!(super::blocks(&positions, &indices, most).is_none());
    }

    #[test]
    fn a_few_panels_or_one_surface_are_not_thinned() {
        let (verts, indices) = cards(PIECES_MIN - 1, |_| 0.1);
        assert!(Thinned::plan(&verts, &indices, &[1.0, 0.5]).is_none());
        // A strip of as many triangles, every one sharing an edge.
        let verts: Vec<FVertex> = (0..2 * PIECES_MIN as u32 + 2)
            .map(|i| FVertex {
                p: [(i / 2) as f32, (i % 2) as f32, 0.0],
                ..Default::default()
            })
            .collect();
        let indices: Vec<u32> = (0..2 * PIECES_MIN as u32)
            .flat_map(|i| [i, i + 1, i + 2])
            .collect();
        assert!(Thinned::plan(&verts, &indices, &[1.0, 0.5]).is_none());
    }
}
