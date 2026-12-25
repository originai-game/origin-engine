//! Leaf-cluster cards: a crown's leaves as a few hundred textured quads,
//! each standing for a cluster of neighbouring leaves (Garcia, Sbert and
//! Szirmay-Kalos 2005, *Leaf cluster impostors for tree rendering with
//! parallax*; Décoret et al. 2003's billboard clouds).
//!
//! A cluster is a run of leaves along one last-level limb (near cards) or
//! every leaf of the limbs that leave one parent (far cards). Its card
//! lies in the plane that faces out of the crown across its limb (its
//! leaves' mean face turned that way), along the limb, and a second plane
//! crosses it; both are sized to cover the area its leaves do, seen from
//! all round. A dozen of the clusters (spread over their
//! sizes and shapes) are templates: each is drawn into a tile of one
//! atlas, its whole leaf set projected onto its plane, nearest leaf on
//! top, three by three samples a texel; every card then takes the template
//! nearest its own shape at its own size and is tinted to its own
//! leaves' mean colour, so a crown of thousands of leaves keeps its
//! silhouette, its gaps, its colour drift and its shade with one texture.

use super::crown::Envelope;
use super::desc::Plant;
use super::grow::{Leaf, Skeleton};
use super::leaves::{DOME, FoliageSpans};
use super::raster::{Corner, Cut, Seen, Target};
use super::textures::{botanical_maps, leaf_texture, srgb, unorm};
use super::{LeafKind, PlantMesh, wind_of};
use crate::generators::Mesh;

use glam::DVec3;
use og_core::math::double;

/// The atlas's side in tiles and a tile's side in texels.
pub const ATLAS_TILES: u32 = 4;
pub const ATLAS_TILE: u32 = 256;
/// The atlas's side in texels.
pub const ATLAS_TEXELS: u32 = ATLAS_TILES * ATLAS_TILE;
/// Tiles for near cards (the atlas's first three rows) and far cards (its
/// last row but one tile), and that tile: the leaves' own texture (a
/// blade, a tuft's needles or opaque white), so the full level's leaves read the
/// same atlas and one material draws every level.
const NEAR_TEMPLATES: usize = 12;
const FAR_TEMPLATES: usize = 3;
const OWN_TILE: usize = 15;
/// How much of a limb a near card stands for (m), however many small
/// leaves grow along it.
const RUN: f64 = 0.35;
/// Samples along each side of a texel.
const SUPER: usize = 3;
/// The tile's margin in texels, so filtering never reads a neighbour.
const MARGIN: f64 = 4.0;

/// One cluster: its leaves, any flowers on the same limbs, and the card's frame.
struct Cluster {
    leaves: Vec<usize>,
    flowers: Vec<usize>,
    centre: DVec3,
    /// The card's face, its along (the limb's way) and its up.
    n: DVec3,
    x: DVec3,
    y: DVec3,
    /// Its pieces' extent in the card's plane, about its centre.
    rect: [f64; 4],
    /// Its pieces' thickness along `n`, about its centre.
    depth: [f64; 2],
    /// Its pieces' mean colour (the leaves mesh's, shade included).
    color: [f64; 3],
}

impl Cluster {
    fn size(&self) -> [f64; 2] {
        [
            (self.rect[1] - self.rect[0]).max(1e-4),
            (self.rect[3] - self.rect[2]).max(1e-4),
        ]
    }
    fn aspect(&self) -> f64 {
        let [w, h] = self.size();
        w / h
    }
    fn piece_count(&self) -> usize {
        self.leaves.len() + self.flowers.len()
    }
}

/// The two card levels' leaves, and the atlas they read.
pub(super) struct Cards {
    pub near: PlantMesh,
    pub far: PlantMesh,
    /// The middle size of what one far card stands for (m).
    pub bough: f64,
    pub atlas: Vec<u8>,
    /// Where the leaves' own texture lies in the atlas: (u0, v0, u1, v1).
    pub own: [f32; 4],
}

/// A crown's cards (see the module's doc), from its skeleton and its full
/// leaves (`spans` each leaf's and flower's place in `mesh`).
/// `None` with too few leaves to be worth a card.
pub(super) fn cards(
    sk: &Skeleton,
    spans: &FoliageSpans,
    mesh: &Mesh,
    plant: &Plant,
) -> Option<Cards> {
    if spans.leaves.len() < 48 {
        return None;
    }
    let env = sk.envelope.as_ref();
    let texture = if plant.botanical {
        // Their own colours are painted over the atlas afterwards: only
        // the outline cuts them here.
        let (side, mut rgba, ..) = botanical_maps(plant, None);
        for texel in rgba.as_chunks_mut::<4>().0 {
            texel[..3].fill(255);
        }
        Some((side, rgba))
    } else {
        leaf_texture(plant)
    };
    let cut = texture.as_ref().map(|(side, rgba)| Cut {
        side: *side as usize,
        rgba,
    });
    // Near: runs of leaves along each limb, of about a dozen or [`RUN`]
    // metres where they stand closer, carrying any flowers
    // attached to that segment of the limb.
    let mut by_limb: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for (i, l) in sk.leaves.iter().enumerate() {
        by_limb.entry(l.limb).or_default().push(i);
    }
    let mut flowers_by_limb: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for (i, f) in sk.flowers.iter().enumerate() {
        flowers_by_limb.entry(f.limb).or_default().push(i);
    }
    let mut near_groups: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
    for (&limb, leaves) in &by_limb {
        let mut leaves = leaves.clone();
        leaves.sort_by(|a, b| sk.leaves[*a].at.total_cmp(&sk.leaves[*b].at).then(a.cmp(b)));
        let sections = &sk.limbs[limb].sections;
        let length: f64 = (sections.windows(2))
            .map(|w| w[0].origin.distance(w[1].origin))
            .sum();
        let by_length = (length / RUN).ceil().max(1.0) as usize;
        let runs = leaves.len().div_ceil(12).min(by_length).max(1);
        let per = leaves.len().div_ceil(runs);
        let chunks: Vec<Vec<usize>> = leaves.chunks(per).map(<[usize]>::to_vec).collect();
        let mut chunk_flowers: Vec<Vec<usize>> = vec![Vec::new(); chunks.len()];
        if let Some(fls) = flowers_by_limb.get(&limb) {
            for &fi in fls {
                let at = sk.flowers[fi].at;
                let best = chunks
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        let mid = |c: &[usize]| {
                            0.5 * (sk.leaves[c[0]].at + sk.leaves[*c.last().expect("chunk")].at)
                        };
                        (mid(a) - at).abs().total_cmp(&(mid(b) - at).abs())
                    })
                    .map_or(0, |(k, _)| k);
                chunk_flowers[best].push(fi);
            }
        }
        near_groups.extend(chunks.into_iter().zip(chunk_flowers));
    }
    // Far: siblings on one swaying bough. A frond leaving the trunk
    // has its own pivot and must not rotate with another frond.
    let bough = |i: usize| {
        sk.limbs[i]
            .parent
            .map_or(i, |(p, _)| if sk.limbs[p].level == 0 { i } else { p })
    };
    let mut by_parent: std::collections::BTreeMap<usize, (Vec<usize>, Vec<usize>)> =
        Default::default();
    for (i, l) in sk.leaves.iter().enumerate() {
        let parent = bough(l.limb);
        by_parent.entry(parent).or_default().0.push(i);
    }
    for (i, f) in sk.flowers.iter().enumerate() {
        let parent = bough(f.limb);
        if let Some(entry) = by_parent.get_mut(&parent) {
            entry.1.push(i);
        }
    }
    let far_groups: Vec<(Vec<usize>, Vec<usize>)> = by_parent.into_values().collect();
    let near: Vec<Cluster> = near_groups
        .into_iter()
        .filter_map(|(ls, fs)| cluster(ls, fs, sk, spans, mesh, env))
        .collect();
    let far: Vec<Cluster> = far_groups
        .into_iter()
        .filter_map(|(ls, fs)| cluster(ls, fs, sk, spans, mesh, env))
        .collect();
    let mut boughs: Vec<f64> = (far.iter())
        .map(|c| (c.size()[0] * c.size()[1]).sqrt())
        .collect();
    boughs.sort_by(f64::total_cmp);
    let side = ATLAS_TEXELS as usize;
    let mut atlas = vec![0u8; side * side * 4];
    let near_t = templates(&near, NEAR_TEMPLATES);
    let far_t = templates(&far, FAR_TEMPLATES);
    let mut target = Target::new(ATLAS_TILE as usize * SUPER);
    let mut near_tiles = Vec::new();
    for (k, &t) in near_t.iter().enumerate() {
        near_tiles.push(bake(
            &near[t],
            spans,
            mesh,
            cut.as_ref(),
            k,
            &mut target,
            &mut atlas,
        ));
    }
    let mut far_tiles = Vec::new();
    for (k, &t) in far_t.iter().enumerate() {
        far_tiles.push(bake(
            &far[t],
            spans,
            mesh,
            cut.as_ref(),
            NEAR_TEMPLATES + k,
            &mut target,
            &mut atlas,
        ));
    }
    let own = own_tile(cut.as_ref(), &mut atlas);
    let atlas_cut = Cut { side, rgba: &atlas };
    let leaves_seen = |c: &Cluster| {
        let of =
            |spans: &[super::leaves::Span], pieces: &[usize]| -> (Vec<Point>, Vec<[usize; 3]>) {
                let (mut points, mut tris) = (Vec::new(), Vec::new());
                for span in pieces.iter().map(|&i| &spans[i]) {
                    let (first, base) = (span.vertices.start as usize, points.len());
                    points.extend(span.vertices.clone().map(|v| {
                        let v = v as usize;
                        let at = DVec3::from(mesh.positions[v].map(f64::from));
                        (at, mesh.uvs[v].map(f64::from))
                    }));
                    let indices = mesh.indices[span.indices.clone()].as_chunks::<3>().0;
                    tris.extend(indices.iter().map(|t| t.map(|v| v as usize - first + base)));
                }
                (points, tris)
            };
        let (leaves, leaf_tris) = of(&spans.leaves, &c.leaves);
        let (flowers, flower_tris) = of(&spans.flowers, &c.flowers);
        silhouettes(
            [c.n, c.y, c.x],
            &[
                (&leaves, &leaf_tris, cut.as_ref()),
                (&flowers, &flower_tris, None),
            ],
        )
    };
    let emit = |cs: &[Cluster], templates: &[usize], tiles: &[Tile]| {
        emit(cs, templates, tiles, sk, env, &leaves_seen, &atlas_cut)
    };
    let near = emit(&near, &near_t, &near_tiles);
    let far = emit(&far, &far_t, &far_tiles);
    Some(Cards {
        near,
        far,
        bough: boughs.get(boughs.len() / 2).copied().unwrap_or(0.0),
        atlas,
        own,
    })
}

/// Writes the leaves' own texture into [`OWN_TILE`]: `cut` resampled
/// (nearest), else opaque white; answers its rectangle, half a texel in.
pub(super) fn own_tile(cut: Option<&Cut>, atlas: &mut [u8]) -> [f32; 4] {
    let tile = ATLAS_TILE as usize;
    let side = ATLAS_TEXELS as usize;
    let (col, row) = (
        OWN_TILE % ATLAS_TILES as usize,
        OWN_TILE / ATLAS_TILES as usize,
    );
    for y in 0..tile {
        for x in 0..tile {
            let at = ((row * tile + y) * side + col * tile + x) * 4;
            let texel: [u8; 4] = match cut {
                Some(c) => {
                    let (sx, sy) = (x * c.side / tile, y * c.side / tile);
                    let i = (sy * c.side + sx) * 4;
                    [c.rgba[i], c.rgba[i + 1], c.rgba[i + 2], c.rgba[i + 3]]
                }
                None => [255; 4],
            };
            atlas[at..at + 4].copy_from_slice(&texel);
        }
    }
    let t = ATLAS_TEXELS as f32;
    let (u0, v0) = ((col * tile) as f32 + 0.5, (row * tile) as f32 + 0.5);
    [
        u0 / t,
        v0 / t,
        (u0 + tile as f32 - 1.0) / t,
        (v0 + tile as f32 - 1.0) / t,
    ]
}

/// The card of the leaves `g` and flowers `f`.
fn cluster(
    g: Vec<usize>,
    f: Vec<usize>,
    sk: &Skeleton,
    spans: &FoliageSpans,
    mesh: &Mesh,
    env: Option<&Envelope>,
) -> Option<Cluster> {
    let verts = || {
        g.iter()
            .flat_map(|&i| spans.leaves[i].vertices.clone())
            .chain(f.iter().flat_map(|&i| spans.flowers[i].vertices.clone()))
            .map(|v| v as usize)
    };
    let count = verts().count();
    if count < 3 {
        return None;
    }
    let pos = |v: usize| DVec3::from(mesh.positions[v].map(f64::from));
    let centre = verts().map(pos).sum::<DVec3>() / count as f64;
    let limb = &sk.limbs[sk.leaves[g[0]].limb];
    let along = (limb.sections.last().expect("a section").origin - limb.sections[0].origin)
        .normalize_or(DVec3::Y);
    let out = env.map_or_else(
        || (centre - sk.leaves[g[0]].sway.pivot).normalize_or(DVec3::Y),
        |e| e.outward(centre),
    );
    // Out of the crown but across the limb: facing along it, both of a
    // frond's planes would stand on edge seen from above.
    let out = (out - along * out.dot(along)).normalize_or(out);
    // The leaves' faces, each on the side facing out.
    let mut faces = DVec3::ZERO;
    for v in verts() {
        let n = DVec3::from(mesh.normals[v].map(f64::from));
        faces += if n.dot(out) < 0.0 { -n } else { n };
    }
    let n = (faces.normalize_or(out) * 0.4 + out * 0.6).normalize_or(out);
    let mut x = along - n * along.dot(n);
    if x.length_squared() < 1e-8 {
        x = n.any_orthonormal_vector();
    }
    let x = x.normalize();
    let y = n.cross(x);
    let mut rect = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
    let mut depth = [f64::MAX, f64::MIN];
    for v in verts() {
        let d = pos(v) - centre;
        let (px, py, pn) = (d.dot(x), d.dot(y), d.dot(n));
        rect = [
            rect[0].min(px),
            rect[1].max(px),
            rect[2].min(py),
            rect[3].max(py),
        ];
        depth = [depth[0].min(pn), depth[1].max(pn)];
    }
    // Average the card's tint colour from its leaf vertices alone so bright
    // many-vertex flowers keep their own blossom colour in the atlas without
    // washing the green foliage out to pale beige.
    let mut color = [0.0; 3];
    let mut leaf_verts = 0usize;
    for &i in &g {
        for v in spans.leaves[i].vertices.clone() {
            let v = v as usize;
            for (k, c) in color.iter_mut().enumerate() {
                *c += f64::from(mesh.colors[v][k]);
            }
            leaf_verts += 1;
        }
    }
    Some(Cluster {
        leaves: g,
        flowers: f,
        centre,
        n,
        x,
        y,
        rect,
        depth,
        color: color.map(|c| c / leaf_verts.max(1) as f64),
    })
}

/// `k` clusters spread over the clusters' piece counts and shapes, as
/// indices into `cs`.
fn templates(cs: &[Cluster], k: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..cs.len()).collect();
    order.sort_by(|a, b| {
        (cs[*a].piece_count(), cs[*a].aspect())
            .partial_cmp(&(cs[*b].piece_count(), cs[*b].aspect()))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(b))
    });
    let k = k.min(cs.len());
    (0..k)
        .map(|i| order[(2 * i + 1) * order.len() / (2 * k)])
        .collect()
}

/// A baked template's tile: its texel rectangle in the atlas (u0, v0, u1,
/// v1 as shares of it) and the colour its mean leaf is stored as.
struct Tile {
    uv: [f64; 4],
    /// The stored colour of the template's mean leaf: a card tinted by its
    /// own leaves' mean over this shows them.
    gain: [f64; 3],
    /// The share of the rectangle its picture's cut leaves.
    fill: f64,
}

/// Draws cluster `c`'s leaves and flowers into atlas tile `slot` (see the
/// module's doc) by way of `target`, a tile of samples.
fn bake(
    c: &Cluster,
    spans: &FoliageSpans,
    mesh: &Mesh,
    cut: Option<&Cut>,
    slot: usize,
    target: &mut Target,
    atlas: &mut [u8],
) -> Tile {
    let tile = ATLAS_TILE as usize;
    let inner = tile as f64 - 2.0 * MARGIN;
    let [w, h] = c.size();
    let scale = inner / w.max(h);
    let (uw, uh) = (w * scale, h * scale);
    let off = [MARGIN + 0.5 * (inner - uw), MARGIN + 0.5 * (inner - uh)];
    target.clear();
    let s = SUPER as f64;
    let draw_span = |target: &mut Target, span: &super::leaves::Span, alpha: Option<&Cut>| {
        for t in mesh.indices[span.indices.clone()].as_chunks::<3>().0 {
            let corner = |v: u32| {
                let v = v as usize;
                let d = DVec3::from(mesh.positions[v].map(f64::from)) - c.centre;
                let (px, py) = (d.dot(c.x), d.dot(c.y));
                Corner {
                    at: [
                        (off[0] + (px - c.rect[0]) * scale) * s,
                        (off[1] + (c.rect[3] - py) * scale) * s,
                    ],
                    depth: d.dot(c.n),
                    color: std::array::from_fn(|k| f64::from(mesh.colors[v][k])),
                    uv: [f64::from(mesh.uvs[v][0]), f64::from(mesh.uvs[v][1])],
                }
            };
            target.triangle([corner(t[0]), corner(t[1]), corner(t[2])], alpha);
        }
    };
    for &leaf in &c.leaves {
        draw_span(target, &spans.leaves[leaf], cut);
    }
    for &flower in &c.flowers {
        draw_span(target, &spans.flowers[flower], None);
    }
    // Down to texels: coverage the share of samples, colour their mean.
    let mut cover = vec![0.0f64; tile * tile];
    let mut color = vec![[0.0f64; 3]; tile * tile];
    let (mut mean, mut weight) = ([0.0f64; 3], 0.0);
    for ty in 0..tile {
        for tx in 0..tile {
            let (mut n, mut sum) = (0usize, [0.0f64; 3]);
            for sy in 0..SUPER {
                for sx in 0..SUPER {
                    let i = (ty * SUPER + sy) * tile * SUPER + tx * SUPER + sx;
                    if target.covered[i] {
                        n += 1;
                        for k in 0..3 {
                            sum[k] += target.color[i][k];
                        }
                    }
                }
            }
            if n > 0 {
                let i = ty * tile + tx;
                cover[i] = n as f64 / (SUPER * SUPER) as f64;
                color[i] = sum.map(|v| v / n as f64);
                for k in 0..3 {
                    mean[k] += color[i][k] * cover[i];
                }
                weight += cover[i];
            }
        }
    }
    let mean = mean.map(|v| v / weight.max(1e-9));
    // Normalize the tile's 8-bit storage gain against the template's leaf colour
    // so leaf tinting recovers exact foliage hues while flowers keep their blossom colour.
    let ref_color = if c.color.iter().copied().fold(0.0, f64::max) > 1e-6 {
        c.color
    } else {
        mean
    };
    let gain_all = (0.5 / ref_color.iter().copied().fold(1e-6, f64::max)).clamp(1.0, 8.0);
    dilate(&mut color, &cover, tile, ref_color);
    let mut kept = 0usize;
    // Most of a tile is the one colour behind its leaves.
    let mut last = ([f64::NAN; 3], [0u8; 3]);
    let (col, row) = (slot % ATLAS_TILES as usize, slot / ATLAS_TILES as usize);
    let side = ATLAS_TEXELS as usize;
    for ty in 0..tile {
        for tx in 0..tile {
            let i = ty * tile + tx;
            let at = ((row * tile + ty) * side + col * tile + tx) * 4;
            if color[i] != last.0 {
                let stored = color[i].map(|v| unorm(srgb((v * gain_all).min(1.0))));
                last = (color[i], stored);
            }
            atlas[at..at + 3].copy_from_slice(&last.1);
            // A little more coverage than sampled: the alpha cut at half
            // keeps thin leaves and needles that a texel only partly holds.
            atlas[at + 3] = unorm((cover[i] * 1.35).min(1.0));
            kept += usize::from(atlas[at + 3] >= 128);
        }
    }
    let t = ATLAS_TEXELS as f64;
    let (u0, v0) = ((col * tile) as f64 + off[0], (row * tile) as f64 + off[1]);
    Tile {
        uv: [u0 / t, v0 / t, (u0 + uw) / t, (v0 + uh) / t],
        gain: ref_color.map(|m| (m * gain_all).max(1e-6)),
        fill: kept as f64 / (uw * uh),
    }
}

/// Fills uncovered texels from their covered neighbours, ring by ring,
/// and the rest with `mean`, so filtering and mips keep the leaves' colour
/// at their edges.
fn dilate(color: &mut [[f64; 3]], cover: &[f64], side: usize, mean: [f64; 3]) {
    let mut known: Vec<bool> = cover.iter().map(|c| *c > 0.0).collect();
    let beside = |i: usize| {
        let (x, y) = (i % side, i / side);
        [
            (x > 0).then(|| i - 1),
            (x + 1 < side).then_some(i + 1),
            (y > 0).then(|| i - side),
            (y + 1 < side).then_some(i + side),
        ]
        .into_iter()
        .flatten()
    };
    let mut ring: Vec<usize> = (0..side * side).filter(|i| known[*i]).collect();
    let mut queued = known.clone();
    for _ in 0..8 {
        let mut next = Vec::new();
        for j in ring.iter().flat_map(|i| beside(*i)) {
            if !queued[j] {
                queued[j] = true;
                next.push(j);
            }
        }
        for &i in &next {
            let (mut n, mut sum) = (0, [0.0; 3]);
            for j in beside(i).filter(|j| known[*j]) {
                n += 1;
                for k in 0..3 {
                    sum[k] += color[j][k];
                }
            }
            color[i] = sum.map(|v| v / f64::from(n));
        }
        for &i in &next {
            known[i] = true;
        }
        ring = next;
    }
    for (c, k) in color.iter_mut().zip(&known) {
        if !k {
            *c = mean;
        }
    }
}

/// A corner of a piece or a card, with its place in its texture.
type Point = (DVec3, [f64; 2]);

/// Points, the triangles between them and the texture that cuts them.
type Part<'a> = (&'a [Point], &'a [[usize; 3]], Option<&'a Cut<'a>>);

/// The area (m²) `parts` cover seen along the square frame `axes` and along
/// the four diagonals between them; [`all_round`] is their mean over the
/// sphere.
fn silhouettes(axes: [DVec3; 3], parts: &[Part]) -> [f64; 7] {
    let points = || parts.iter().flat_map(|(points, ..)| points.iter());
    let (lo, hi) = points().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), (p, _)| {
        (lo.min(*p), hi.max(*p))
    });
    let (centre, reach) = (0.5 * (lo + hi), 0.5 * (hi - lo).length());
    if !reach.is_finite() || reach <= 0.0 {
        return [0.0; 7];
    }
    let texel = 2.0 * reach / Seen::SIDE as f64;
    let [a, b, c] = axes;
    let mut at = Vec::new();
    [a, b, c, a + b + c, a + b - c, a - b + c, a - b - c].map(|d| {
        let (x, y) = d.normalize().any_orthonormal_pair();
        let mut seen = Seen::default();
        for (points, tris, cut) in parts {
            at.clear();
            at.extend(points.iter().map(|(p, _)| {
                [(p - centre).dot(x), (p - centre).dot(y)].map(|v| (v + reach) / texel)
            }));
            for t in *tris {
                seen.triangle(t.map(|i| at[i]), t.map(|i| points[i].1), *cut);
            }
        }
        f64::from(seen.count()) * texel * texel
    })
}

/// The mean of [`silhouettes`] over the sphere, by its 14-point rule.
fn all_round(seen: [f64; 7]) -> f64 {
    seen[..3].iter().sum::<f64>() * 2.0 / 15.0 + seen[3..].iter().sum::<f64>() * 3.0 / 20.0
}

/// The cards of `cs`, each with the template (of `templates`, baked as
/// `tiles`) nearest its shape, as two orthogonal crossed quads per cluster
/// so silhouettes stay volumetric from every angle.
fn emit(
    cs: &[Cluster],
    templates: &[usize],
    tiles: &[Tile],
    sk: &Skeleton,
    env: Option<&Envelope>,
    leaves_seen: &dyn Fn(&Cluster) -> [f64; 7],
    atlas: &Cut,
) -> PlantMesh {
    let mut out = PlantMesh {
        leaf_kind: LeafKind::Cards,
        ..PlantMesh::default()
    };
    let most = cs.iter().map(Cluster::piece_count).max().unwrap_or(1) as f64;
    for c in cs {
        let tile = templates
            .iter()
            .zip(tiles)
            .min_by(|(a, _), (b, _)| {
                let d = |t: &Cluster| {
                    let r = double::ln(c.aspect() / t.aspect());
                    let k = (c.piece_count() as f64 - t.piece_count() as f64) / most;
                    r * r + k * k
                };
                d(&cs[**a]).total_cmp(&d(&cs[**b]))
            })
            .map(|(_, tile)| tile)
            .expect("a template");
        // Fit both planes to this cluster, not the template's proportions:
        // a limb pointing out of the crown can run mostly along the depth axis.
        let [cw, ch] = c.size();
        let mid = c.centre
            + c.x * (0.5 * (c.rect[0] + c.rect[1]))
            + c.y * (0.5 * (c.rect[2] + c.rect[3]))
            + c.n * (0.5 * (c.depth[0] + c.depth[1]));
        let (hx, hy) = (c.x * (0.5 * cw), c.y * (0.5 * ch));
        let cd = (c.depth[1] - c.depth[0]).max(0.45 * ch);
        let hn = c.n * (0.5 * cd);
        let leaf: &Leaf = &sk.leaves[c.leaves[0]];
        let wind = wind_of(leaf.sway, c.centre, 0.6);
        let dome = env.map(|e| e.outward(c.centre));
        let normal = dome.map_or(c.n, |o| c.n.lerp(o, DOME).normalize_or(c.n));
        // The second quad winds around x × n = -y. Bend its normal on
        // that same side, as for full leaves, before two-sided shading.
        let cross_normal = dome.map_or(-c.y, |o| {
            let d = if c.y.dot(o) > 0.0 { -o } else { o };
            (-c.y).lerp(d, 0.7).normalize_or(-c.y)
        });
        let tint: [f32; 3] =
            std::array::from_fn(|k| (c.color[k] / tile.gain[k]).clamp(0.0, 1.0) as f32);
        let [u0, v0, u1, v1] = tile.uv;
        let quad = |x: DVec3, h: DVec3| -> [Point; 4] {
            [
                (mid - x + h, [u0, v0]),
                (mid - x - h, [u0, v1]),
                (mid + x - h, [u1, v1]),
                (mid + x + h, [u1, v0]),
            ]
        };
        let card_seen = |quads: &[[Point; 4]; 2]| {
            const TRIANGLES: [[usize; 3]; 2] = [[0, 1, 2], [0, 2, 3]];
            let parts = quads
                .each_ref()
                .map(|q| (&q[..], &TRIANGLES[..], Some(atlas)));
            silhouettes([c.n, c.y, c.x], &parts)
        };
        // Another cluster's picture, its cut and the crossed plane cover more
        // or less than the leaves do. Size each plane to what is seen of them
        // straight on, then both to what is seen from all round.
        let leaves = leaves_seen(c);
        let fit = |k: usize, h: f64| match tile.fill > 0.0 {
            true => (leaves[k] / (tile.fill * cw * h)).clamp(0.25, 4.0),
            false => 1.0,
        };
        let sized = [(hy, fit(0, ch).sqrt()), (hn, fit(1, cd).sqrt())];
        let planes = all_round(card_seen(&sized.map(|(h, s)| quad(hx * s, h * s))));
        let size = match planes > 0.0 {
            true => (all_round(leaves) / planes).clamp(0.25, 4.0).sqrt(),
            false => 1.0,
        };
        let quads = sized.map(|(h, s)| quad(hx * (s * size), h * (s * size)));
        let mut push_quad = |corners: [Point; 4], n: DVec3| {
            let m = &mut out.leaves;
            let first = m.positions.len() as u32;
            for (p, uv) in corners {
                m.positions.push(p.as_vec3().to_array());
                // A cluster shades as a rounded spray, not a flat sheet.
                // Fan out in the tangent plane so even a grazing card
                // keeps the same normal hemisphere across both triangles.
                let radial = (p - mid).normalize_or_zero();
                let tangent = radial - n * radial.dot(n);
                let corner = (n + 0.45 * tangent).normalize_or(n);
                m.normals.push(corner.as_vec3().to_array());
                m.uvs.push(uv.map(|v| v as f32));
                m.colors.push([tint[0], tint[1], tint[2], 1.0]);
                out.leaf_wind.push(wind);
            }
            m.indices
                .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        };
        push_quad(quads[0], normal);
        push_quad(quads[1], cross_normal);
        out.leaf_count += c.leaves.len();
        out.flower_count += c.flowers.len();
    }
    out
}
