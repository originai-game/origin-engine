//! Leaf-cluster cards: a crown's leaves as a few hundred textured quads,
//! each standing for a cluster of neighbouring leaves (Garcia, Sbert and
//! Szirmay-Kalos 2005, *Leaf cluster impostors for tree rendering with
//! parallax*; Décoret et al. 2003's billboard clouds).
//!
//! A cluster is a run of leaves along one last-level limb (near cards) or
//! every leaf of the limbs that leave one parent (far cards). Its card
//! lies in the plane that faces out of the crown (its leaves' mean face
//! turned towards the crown's dome), along its limb, as large as its
//! leaves reach in that plane. A dozen of the clusters (spread over their
//! sizes and shapes) are templates: each is drawn into a tile of one
//! atlas, its whole leaf set projected onto its plane, nearest leaf on
//! top, three by three samples a texel; every card then takes the template
//! nearest its own shape at its own size and is tinted to its own
//! leaves' mean colour, so a crown of thousands of leaves keeps its
//! silhouette, its gaps, its colour drift and its shade with one texture.

use super::crown::Envelope;
use super::grow::{Leaf, Skeleton};
use super::leaves::{DOME, Span};
use super::raster::{Corner, Cut, Target};
use super::textures::{srgb, unorm};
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
/// tuft's needles, else opaque white), so the full level's leaves read the
/// same atlas and one material draws every level.
const NEAR_TEMPLATES: usize = 12;
const FAR_TEMPLATES: usize = 3;
const OWN_TILE: usize = 15;
/// Samples along each side of a texel.
const SUPER: usize = 3;
/// The tile's margin in texels, so filtering never reads a neighbour.
const MARGIN: f64 = 4.0;

/// One cluster: its leaves and the card's frame.
struct Cluster {
    leaves: Vec<usize>,
    centre: DVec3,
    /// The card's face, its along (the limb's way) and its up.
    n: DVec3,
    x: DVec3,
    y: DVec3,
    /// Its leaves' extent in the card's plane, about its centre.
    rect: [f64; 4],
    /// Its leaves' mean colour (the leaves mesh's, shade included).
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
}

/// The two card levels' leaves, and the atlas they read.
pub(super) struct Cards {
    pub near: PlantMesh,
    pub far: PlantMesh,
    pub atlas: Vec<u8>,
    /// Where the leaves' own texture lies in the atlas: (u0, v0, u1, v1).
    pub own: [f32; 4],
}

/// A crown's cards (see the module's doc), from its skeleton and its full
/// leaves (`spans` each leaf's place in `mesh`). `cut`: the leaves' alpha
/// texture (a tuft's needles), with its side in texels. `None` with too
/// few leaves to be worth a card.
pub(super) fn cards(
    sk: &Skeleton,
    spans: &[Span],
    mesh: &Mesh,
    cut: Option<(&[u8], usize)>,
) -> Option<Cards> {
    if spans.len() < 48 {
        return None;
    }
    let env = sk.envelope.as_ref();
    let cut = cut.map(|(rgba, side)| Cut { side, rgba });
    // Near: runs of about a dozen leaves along each limb.
    let mut by_limb: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for (i, l) in sk.leaves.iter().enumerate() {
        by_limb.entry(l.limb).or_default().push(i);
    }
    let mut near_groups = Vec::new();
    for leaves in by_limb.values() {
        let mut leaves = leaves.clone();
        leaves.sort_by(|a, b| sk.leaves[*a].at.total_cmp(&sk.leaves[*b].at).then(a.cmp(b)));
        let runs = leaves.len().div_ceil(12).max(1);
        let per = leaves.len().div_ceil(runs);
        near_groups.extend(leaves.chunks(per).map(<[usize]>::to_vec));
    }
    // Far: every leaf of the limbs leaving one parent.
    let mut by_parent: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for (i, l) in sk.leaves.iter().enumerate() {
        let parent = sk.limbs[l.limb].parent.map_or(l.limb, |(p, _)| p);
        by_parent.entry(parent).or_default().push(i);
    }
    let far_groups: Vec<Vec<usize>> = by_parent.into_values().collect();
    let near: Vec<Cluster> = near_groups
        .into_iter()
        .filter_map(|g| cluster(g, sk, spans, mesh, env))
        .collect();
    let far: Vec<Cluster> = far_groups
        .into_iter()
        .filter_map(|g| cluster(g, sk, spans, mesh, env))
        .collect();
    let side = ATLAS_TEXELS as usize;
    let mut atlas = vec![0u8; side * side * 4];
    let near_t = templates(&near, NEAR_TEMPLATES);
    let far_t = templates(&far, FAR_TEMPLATES);
    let mut near_tiles = Vec::new();
    for (k, &t) in near_t.iter().enumerate() {
        near_tiles.push(bake(&near[t], spans, mesh, cut.as_ref(), k, &mut atlas));
    }
    let mut far_tiles = Vec::new();
    for (k, &t) in far_t.iter().enumerate() {
        far_tiles.push(bake(
            &far[t],
            spans,
            mesh,
            cut.as_ref(),
            NEAR_TEMPLATES + k,
            &mut atlas,
        ));
    }
    let own = own_tile(cut.as_ref(), &mut atlas);
    Some(Cards {
        near: emit(&near, &near_t, &near_tiles, sk, env),
        far: emit(&far, &far_t, &far_tiles, sk, env),
        atlas,
        own,
    })
}

/// Writes the leaves' own texture into [`OWN_TILE`]: `cut` resampled
/// (nearest), else opaque white; answers its rectangle, half a texel in.
fn own_tile(cut: Option<&Cut>, atlas: &mut [u8]) -> [f32; 4] {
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

/// The card of the leaves `g`.
fn cluster(
    g: Vec<usize>,
    sk: &Skeleton,
    spans: &[Span],
    mesh: &Mesh,
    env: Option<&Envelope>,
) -> Option<Cluster> {
    let verts = || {
        g.iter()
            .flat_map(|&i| spans[i].vertices.clone())
            .map(|v| v as usize)
    };
    let count = verts().count();
    if count < 3 {
        return None;
    }
    let pos = |v: usize| DVec3::from(mesh.positions[v].map(f64::from));
    let centre = verts().map(pos).sum::<DVec3>() / count as f64;
    let out = env.map_or_else(
        || (centre - sk.leaves[g[0]].sway.pivot).normalize_or(DVec3::Y),
        |e| e.outward(centre),
    );
    // The leaves' faces, each on the side facing out.
    let mut faces = DVec3::ZERO;
    for v in verts() {
        let n = DVec3::from(mesh.normals[v].map(f64::from));
        faces += if n.dot(out) < 0.0 { -n } else { n };
    }
    let n = (faces.normalize_or(out) * 0.4 + out * 0.6).normalize_or(out);
    let limb = &sk.limbs[sk.leaves[g[0]].limb];
    let along = (limb.sections.last().expect("a section").origin - limb.sections[0].origin)
        .normalize_or(DVec3::Y);
    let mut x = along - n * along.dot(n);
    if x.length_squared() < 1e-8 {
        x = n.any_orthonormal_vector();
    }
    let x = x.normalize();
    let y = n.cross(x);
    let mut rect = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
    let mut color = [0.0; 3];
    for v in verts() {
        let d = pos(v) - centre;
        let (px, py) = (d.dot(x), d.dot(y));
        rect = [
            rect[0].min(px),
            rect[1].max(px),
            rect[2].min(py),
            rect[3].max(py),
        ];
        for (k, c) in color.iter_mut().enumerate() {
            *c += f64::from(mesh.colors[v][k]);
        }
    }
    Some(Cluster {
        leaves: g,
        centre,
        n,
        x,
        y,
        rect,
        color: color.map(|c| c / count as f64),
    })
}

/// `k` clusters spread over the clusters' leaf counts and shapes, as
/// indices into `cs`.
fn templates(cs: &[Cluster], k: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..cs.len()).collect();
    order.sort_by(|a, b| {
        (cs[*a].leaves.len(), cs[*a].aspect())
            .partial_cmp(&(cs[*b].leaves.len(), cs[*b].aspect()))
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
}

/// Draws cluster `c`'s leaves into atlas tile `slot` (see the module's doc).
fn bake(
    c: &Cluster,
    spans: &[Span],
    mesh: &Mesh,
    cut: Option<&Cut>,
    slot: usize,
    atlas: &mut [u8],
) -> Tile {
    let tile = ATLAS_TILE as usize;
    let inner = tile as f64 - 2.0 * MARGIN;
    let [w, h] = c.size();
    let scale = inner / w.max(h);
    let (uw, uh) = (w * scale, h * scale);
    let off = [MARGIN + 0.5 * (inner - uw), MARGIN + 0.5 * (inner - uh)];
    let mut target = Target::new(tile * SUPER);
    let s = SUPER as f64;
    for &leaf in &c.leaves {
        let span = &spans[leaf];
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
            target.triangle([corner(t[0]), corner(t[1]), corner(t[2])], cut);
        }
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
    // Stored brighter than the leaves (their mean's brightest channel at
    // a half), so 8-bit sRGB keeps their detail; the card's tint undoes it.
    let gain_all = (0.5 / mean.iter().copied().fold(1e-6, f64::max)).clamp(1.0, 8.0);
    dilate(&mut color, &cover, tile, mean);
    let (col, row) = (slot % ATLAS_TILES as usize, slot / ATLAS_TILES as usize);
    let side = ATLAS_TEXELS as usize;
    for ty in 0..tile {
        for tx in 0..tile {
            let i = ty * tile + tx;
            let at = ((row * tile + ty) * side + col * tile + tx) * 4;
            for k in 0..3 {
                atlas[at + k] = unorm(srgb(color[i][k] * gain_all));
            }
            // A little more coverage than sampled: the alpha cut at half
            // keeps thin leaves and needles that a texel only partly holds.
            atlas[at + 3] = unorm((cover[i] * 1.5).min(1.0));
        }
    }
    let t = ATLAS_TEXELS as f64;
    let (u0, v0) = ((col * tile) as f64 + off[0], (row * tile) as f64 + off[1]);
    Tile {
        uv: [u0 / t, v0 / t, (u0 + uw) / t, (v0 + uh) / t],
        gain: mean.map(|m| (m * gain_all).max(1e-6)),
    }
}

/// Fills uncovered texels from their covered neighbours, ring by ring,
/// and the rest with `mean`, so filtering and mips keep the leaves' colour
/// at their edges.
fn dilate(color: &mut [[f64; 3]], cover: &[f64], side: usize, mean: [f64; 3]) {
    let mut known: Vec<bool> = cover.iter().map(|c| *c > 0.0).collect();
    for _ in 0..8 {
        let before = known.clone();
        for y in 0..side {
            for x in 0..side {
                let i = y * side + x;
                if before[i] {
                    continue;
                }
                let (mut n, mut sum) = (0, [0.0; 3]);
                for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                    let (xx, yy) = (x as i64 + dx, y as i64 + dy);
                    if xx < 0 || yy < 0 || xx >= side as i64 || yy >= side as i64 {
                        continue;
                    }
                    let j = yy as usize * side + xx as usize;
                    if before[j] {
                        n += 1;
                        for k in 0..3 {
                            sum[k] += color[j][k];
                        }
                    }
                }
                if n > 0 {
                    color[i] = sum.map(|v| v / f64::from(n));
                    known[i] = true;
                }
            }
        }
    }
    for (c, k) in color.iter_mut().zip(&known) {
        if !k {
            *c = mean;
        }
    }
}

/// The cards of `cs`, each with the template (of `templates`, baked as
/// `tiles`) nearest its shape, as a leaves mesh.
fn emit(
    cs: &[Cluster],
    templates: &[usize],
    tiles: &[Tile],
    sk: &Skeleton,
    env: Option<&Envelope>,
) -> PlantMesh {
    let mut out = PlantMesh {
        leaf_kind: LeafKind::Cards,
        ..PlantMesh::default()
    };
    let most = cs.iter().map(|c| c.leaves.len()).max().unwrap_or(1) as f64;
    for c in cs {
        let (t, tile) = templates
            .iter()
            .zip(tiles)
            .min_by(|(a, _), (b, _)| {
                let d = |t: &Cluster| {
                    let r = double::ln(c.aspect() / t.aspect());
                    let k = (c.leaves.len() as f64 - t.leaves.len() as f64) / most;
                    r * r + k * k
                };
                d(&cs[**a]).total_cmp(&d(&cs[**b]))
            })
            .map(|(t, tile)| (&cs[*t], tile))
            .expect("a template");
        let [w, h] = c.size();
        let area = w * h;
        let aspect = t.aspect();
        let (cw, ch) = ((area * aspect).sqrt(), (area / aspect).sqrt());
        let mid = c.centre
            + c.x * (0.5 * (c.rect[0] + c.rect[1]))
            + c.y * (0.5 * (c.rect[2] + c.rect[3]));
        let (hx, hy) = (c.x * (0.5 * cw), c.y * (0.5 * ch));
        let leaf: &Leaf = &sk.leaves[c.leaves[0]];
        let wind = wind_of(leaf.sway, c.centre, 0.6);
        let normal = env.map_or(c.n, |e| {
            let o = e.outward(c.centre);
            c.n.lerp(o, DOME).normalize_or(c.n)
        });
        let tint: [f32; 3] =
            std::array::from_fn(|k| (c.color[k] / tile.gain[k]).clamp(0.0, 1.0) as f32);
        let [u0, v0, u1, v1] = tile.uv.map(|v| v as f32);
        let m = &mut out.leaves;
        let first = m.positions.len() as u32;
        for (p, uv) in [
            (mid - hx + hy, [u0, v0]),
            (mid - hx - hy, [u0, v1]),
            (mid + hx - hy, [u1, v1]),
            (mid + hx + hy, [u1, v0]),
        ] {
            m.positions.push(p.as_vec3().to_array());
            m.normals.push(normal.as_vec3().to_array());
            m.uvs.push(uv);
            m.colors.push([tint[0], tint[1], tint[2], 1.0]);
            out.leaf_wind.push(wind);
        }
        m.indices
            .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        out.leaf_count += c.leaves.len();
    }
    out
}
