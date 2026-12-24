use super::*;

/// The levels of one terrain for a camera, in whole grid units.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainLevel {
    /// The centre (grid units from the terrain's -x, -z corner).
    pub center: [f64; 2],
    /// Grid units per quad (2^level).
    pub step: f64,
    /// Which ring variant leaves the finer level out (None: the finest level).
    pub hole: Option<(u32, u32)>,
    pub morph: bool,
    /// Where its morph band starts: its quads from the camera (Chebyshev).
    pub morph_start: f32,
}

impl TerrainLevel {
    /// Off the field the finer rings can miss it entirely, so the level's
    /// position in the drawn list need not be its decimation.
    pub fn decimation(&self) -> u32 {
        (self.step as u64).ilog2()
    }
}

/// The clipmap levels around `camera` (grid units, the terrain's -x, -z
/// corner at 0) over a terrain `extent` grid units wide, with `ring` quads
/// per side, out to `far` grid units.
pub(crate) fn levels(camera: Vec2, extent: Vec2, ring: u32, far: f64) -> Vec<TerrainLevel> {
    let cam = [camera.x as f64, camera.y as f64];
    let ext = [extent.x as f64, extent.y as f64];
    let quarter = ring as f64 / 4.0;
    let half = ring as f64 / 2.0;
    let mut out: Vec<TerrainLevel> = Vec::new();
    let mut prev: Option<[f64; 2]> = None;
    for l in 0..MAX_TERRAIN_LEVELS {
        let step = (1u64 << l) as f64;
        let c = cam.map(|x| (x / (2.0 * step)).floor() * 2.0 * step);
        let hole = prev.map(|p| {
            let o = |i: usize| ((p[i] - c[i]) / step).round().clamp(0.0, 1.0) as u32;
            (o(0), o(1))
        });
        if let Some(p) = prev {
            // The finer level's square: past it nothing is left to draw.
            let r = quarter * step;
            let covers = (0..2).all(|i| p[i] - r <= 0.0 && p[i] + r >= ext[i]);
            if covers || r > far {
                break;
            }
        }
        let r = half * step;
        let touches = (0..2).all(|i| c[i] + r >= 0.0 && c[i] - r <= ext[i]);
        if touches {
            out.push(TerrainLevel {
                center: c,
                step,
                hole,
                morph: true,
                morph_start: 0.0,
            });
        }
        prev = Some(c);
    }
    if let Some(last) = out.last_mut() {
        last.morph = false;
    }
    out
}

/// Blocks per side of a level, each culled on its own (`BLOCKS`² per
/// level: Far Cry 5's per-patch culling on the CPU, with no readback).
pub(crate) const BLOCKS: u32 = 4;

/// One ring variant's index range and, within it, each block's (row by
/// row, `BLOCKS` to a row; a block the hole leaves empty is empty).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RingRange {
    pub all: std::ops::Range<u32>,
    pub blocks: [std::ops::Range<u32>; (BLOCKS * BLOCKS) as usize],
}

/// The index ranges of one ring size ([`ring_indices`]): the full grid and
/// the ring with its hole at each of the four offsets, and the skirt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RingRanges {
    pub variants: [RingRange; 5],
    /// The zero-area triangles along the level's outer edge, each an odd
    /// corner between its two even neighbours: drawn with a level that
    /// morphs, they close the T-junctions where its odd corners meet the
    /// coarser level's edges (Losasso & Hoppe 2004's degenerate triangles).
    /// The sides one after another: -x, +x, -z, +z.
    pub skirt: [std::ops::Range<u32>; 4],
}

/// Cell `(x, z)`'s four triangles in a level of `n` quads a side
/// (`terrain_vertex.wgsl` terrain_local_vertex's ids: the corners row by row,
/// then the centres): each from one edge to the cell's centre, wound as
/// the corners go round (-x -z, -x +z, +x +z, +x -z).
pub(crate) fn cell_fan(n: u32, x: u32, z: u32) -> [u32; 12] {
    let corner = |x: u32, z: u32| z * (n + 1) + x;
    let centre = (n + 1) * (n + 1) + z * n + x;
    let (a, b, c, d) = (
        corner(x, z),
        corner(x, z + 1),
        corner(x + 1, z + 1),
        corner(x + 1, z),
    );
    [a, b, centre, b, c, centre, c, d, centre, d, a, centre]
}

/// The skirt of a level of `n` quads a side ([`RingRanges::skirt`]), each
/// side as long as the others.
pub(crate) fn skirt_indices(n: u32) -> Vec<u32> {
    let corner = |x: u32, z: u32| z * (n + 1) + x;
    let odd = || (0..n).step_by(2);
    let mut idx = Vec::with_capacity(6 * n as usize);
    idx.extend(odd().flat_map(|i| [corner(0, i + 2), corner(0, i + 1), corner(0, i)]));
    idx.extend(odd().flat_map(|i| [corner(n, i), corner(n, i + 1), corner(n, i + 2)]));
    idx.extend(odd().flat_map(|i| [corner(i, 0), corner(i + 1, 0), corner(i + 2, 0)]));
    idx.extend(odd().flat_map(|i| [corner(i + 2, n), corner(i + 1, n), corner(i, n)]));
    idx
}

/// Whether ring variant `hole` leaves out cell `(x, z)` of a level of `n`
/// quads a side (the finer level's square).
pub(crate) fn in_hole(n: u32, hole: Option<(u32, u32)>, x: u32, z: u32) -> bool {
    hole.is_some_and(|(ox, oz)| {
        let (x0, z0) = (n / 4 + ox, n / 4 + oz);
        let (x1, z1) = (3 * n / 4 + ox, 3 * n / 4 + oz);
        x >= x0 && x < x1 && z >= z0 && z < z1
    })
}

impl RingRanges {
    /// These ranges `by` indices further on.
    pub(crate) fn shifted(&self, by: u32) -> RingRanges {
        let s = |r: &std::ops::Range<u32>| r.start + by..r.end + by;
        RingRanges {
            variants: self.variants.clone().map(|v| RingRange {
                all: s(&v.all),
                blocks: v.blocks.map(|b| s(&b)),
            }),
            skirt: self.skirt.clone().map(|r| s(&r)),
        }
    }

    /// What `level`, of `n` quads a side, draws of its skirt over a terrain
    /// `extent` grid units wide: the sides on it, neighbours in the buffer
    /// as one range. A side past the terrain meets no coarser level; its
    /// corners are clamped onto the terrain's edge and, wherever that bends,
    /// its triangles would stand there as a wall.
    pub(crate) fn skirt_of(
        &self,
        level: &TerrainLevel,
        n: u32,
        extent: Vec2,
    ) -> Vec<std::ops::Range<u32>> {
        let half = n as f64 * 0.5 * level.step;
        let mut out: Vec<std::ops::Range<u32>> = Vec::new();
        for (side, r) in self.skirt.iter().enumerate() {
            let (axis, sign) = (side / 2, [-1.0, 1.0][side % 2]);
            let at = level.center[axis] + sign * half;
            if !level.morph || at < 0.0 || at > f64::from(extent[axis]) {
                continue;
            }
            match out.last_mut() {
                Some(last) if last.end == r.start => last.end = r.end,
                _ => out.push(r.clone()),
            }
        }
        out
    }
}

/// The index buffer of one ring size: the full grid, then the ring with
/// the hole at each of its four offsets, each laid out block by block
/// (`n / BLOCKS` quads a side) so a block's quads are one range, then the
/// skirt. Returns the indices and the ranges.
pub(crate) fn ring_indices(n: u32) -> (Vec<u32>, RingRanges) {
    let mut idx = Vec::new();
    let mut ranges: Vec<RingRange> = Vec::new();
    let q = n / BLOCKS;
    for hole in [None, Some((0, 0)), Some((1, 0)), Some((0, 1)), Some((1, 1))] {
        let start = idx.len() as u32;
        let mut blocks: Vec<std::ops::Range<u32>> = Vec::new();
        for bz in 0..BLOCKS {
            for bx in 0..BLOCKS {
                let b = idx.len() as u32;
                for z in bz * q..(bz + 1) * q {
                    for x in bx * q..(bx + 1) * q {
                        if !in_hole(n, hole, x, z) {
                            idx.extend(cell_fan(n, x, z));
                        }
                    }
                }
                blocks.push(b..idx.len() as u32);
            }
        }
        ranges.push(RingRange {
            all: start..idx.len() as u32,
            blocks: blocks.try_into().expect("BLOCKS² blocks"),
        });
    }
    let start = idx.len() as u32;
    idx.extend(skirt_indices(n));
    let side = (idx.len() as u32 - start) / 4;
    let ranges = RingRanges {
        variants: ranges.try_into().expect("five ranges"),
        skirt: [0, 1, 2, 3].map(|k| start + k * side..start + (k + 1) * side),
    };
    (idx, ranges)
}

/// One clipmap level's mesh as `terrain_vertex.wgsl` terrain_local_vertex makes
/// it, on the CPU (the id pass draws what the frame drew): its (n + 1)²
/// corners then its n² cells' centres, in the terrain's space. `height`
/// answers the field's height at field coordinates (the finest level, as
/// every clipmap level reads it); `None` when it does.
pub(crate) fn level_vertices(
    clipmap: &TerrainClipmap,
    level: &TerrainLevel,
    layout: TerrainLayout,
    displaced: bool,
    height: &dyn Fn(Vec2) -> Option<f32>,
) -> Option<Vec<Vec3>> {
    let n = clipmap.ring;
    let unit = clipmap.unit;
    let s = level.step as f32;
    let center = Vec2::new(level.center[0] as f32, level.center[1] as f32);
    let extent = layout.size / unit;
    let cell = layout.cell();
    let lo = -layout.size * 0.5;
    let width = if level.morph {
        clipmap.morph_width
    } else {
        0.0
    };
    let clamp = |c: Vec2| c.clamp(Vec2::ZERO, extent);
    let at = |m: Vec2| height(m * unit / cell);
    let alpha = |c: Vec2| {
        if width <= 0.0 {
            return 0.0;
        }
        let d = (clamp(c) - clipmap.camera).abs().max_element() / s;
        ((d - level.morph_start) / width).clamp(0.0, 1.0)
    };
    let zigzag = |h: [f32; 4]| (h[0] - h[3]).abs() > (h[1] - h[2]).abs();
    let coarse_cell = |c: Vec2| -> Option<(Vec2, Vec2, [f32; 4])> {
        let p = (c / (2.0 * s)).floor() * (2.0 * s);
        let (a, b) = (clamp(p), clamp(p + 2.0 * s));
        Some((
            a,
            b,
            [
                at(a)?,
                at(Vec2::new(b.x, a.y))?,
                at(Vec2::new(a.x, b.y))?,
                at(b)?,
            ],
        ))
    };
    let measured = |step: f32| !displaced && step * unit > cell.min_element() * 1.0001;
    let corner = |g: UVec2| center + (g.as_vec2() - n as f32 * 0.5) * s;
    let local = |m: Vec2, h: f32| {
        let xz = lo + m * unit;
        Vec3::new(xz.x, h, xz.y)
    };
    let mut out = Vec::with_capacity(((n + 1) * (n + 1) + n * n) as usize);
    for gz in 0..=n {
        for gx in 0..=n {
            let g = UVec2::new(gx, gz);
            let c = corner(g);
            let parent = (c / (2.0 * s)).floor() * (2.0 * s);
            let a = alpha(c);
            let h = at(clamp(c))?;
            let target = if a > 0.0 { at(clamp(parent))? } else { h };
            out.push(local(clamp(c.lerp(parent, a)), h * (1.0 - a) + target * a));
        }
    }
    for gz in 0..n {
        for gx in 0..n {
            let g = UVec2::new(gx, gz);
            let c00 = corner(g);
            let gs = [g, g + UVec2::X, g + UVec2::Y, g + UVec2::ONE];
            let corners = gs.map(|p| out[(p.y * (n + 1) + p.x) as usize]);
            let m = corners.iter().sum::<Vec3>() * 0.25;
            let mut own = [0.0; 4];
            for i in 0..4 {
                own[i] = at(clamp(corner(gs[i])))?;
            }
            let diagonal = |h| {
                if zigzag(h) {
                    (corners[1].y + corners[2].y) * 0.5
                } else {
                    (corners[0].y + corners[3].y) * 0.5
                }
            };
            // As terrain_cell_centre: carry the measured residual with the
            // moving corners. Only the odd-odd fan survives at the seam.
            // A cell clamped onto the terrain's edge covers nothing and
            // keeps its centre between its corners (terrain_corners.wgsl).
            let (low, high) = (clamp(c00), clamp(c00 + s));
            let mut h = if measured(s) && low.cmplt(high).all() {
                at((low + high) * 0.5)? + (m.y - own.iter().sum::<f32>() * 0.25)
            } else {
                diagonal(own)
            };
            let a = alpha(c00 + 0.5 * s);
            if a > 0.0 {
                let (low, high, parent) = coarse_cell(c00 + 0.5 * s)?;
                let survives = gx % 2 == 1 && gz % 2 == 1;
                let target = if survives && measured(2.0 * s) && low.cmplt(high).all() {
                    at((low + high) * 0.5)? + (m.y - parent.iter().sum::<f32>() * 0.25)
                } else {
                    diagonal(parent)
                };
                h = h * (1.0 - a) + target * a;
            }
            out.push(Vec3::new(m.x, h, m.z));
        }
    }
    Some(out)
}

#[test]
fn a_peak_between_coarse_corners_survives_the_ring_handoff() {
    let layout = TerrainLayout::new(Vec2::splat(32.0), 33, 33, 16, None).unwrap();
    let clip = TerrainClipmap {
        unit: 1.0,
        camera: Vec2::splat(16.0),
        ring: 16,
        morph_width: 1.0,
        levels: levels(Vec2::splat(16.0), layout.size, 16, 100.0),
    };
    let ridge = |p: Vec2| Some(if p == Vec2::new(23.0, 17.0) { 5.0 } else { 0.0 });
    let mut fine = clip.levels[0].clone();
    fine.morph_start = 5.0;
    let draw = |l| level_vertices(&clip, l, layout, false, &ridge).unwrap();
    let centre = |x: usize, z: usize| 17 * 17 + z * 16 + x;
    let coarse = draw(&clip.levels[1]);
    let collapsed = draw(&fine);
    let peak = Vec3::new(7.0, 5.0, 1.0);
    assert_eq!(coarse[centre(11, 8)], peak);
    assert_eq!(collapsed[centre(15, 9)], peak);
    assert_eq!(collapsed[centre(14, 9)], Vec3::new(6.0, 0.0, 1.0));
}

#[test]
fn cells_off_the_terrain_stand_no_wall_on_its_edge() {
    let layout = TerrainLayout::new(Vec2::splat(32.0), 33, 33, 16, None).unwrap();
    // The eye beside the terrain: coarse cells lie wholly past its edge.
    let camera = Vec2::new(-5.0, 16.0);
    let clip = TerrainClipmap {
        unit: 1.0,
        camera,
        ring: 16,
        morph_width: 3.0,
        levels: levels(camera, layout.size, 16, 100.0),
    };
    // Every other sample of the edge stands up, as a pit's rim bends it.
    let bent = |p: Vec2| Some((p.y % 2.0) * 3.0);
    let (indices, ranges) = ring_indices(16);
    let mut on_edge = 0;
    // The band where corners slide onto the coarser level's, and before it.
    let bands = [0.0, 3.0].iter().flat_map(|start| {
        clip.levels.iter().map(|l| TerrainLevel {
            morph_start: *start,
            ..l.clone()
        })
    });
    for level in bands {
        let mesh = level_vertices(&clip, &level, layout, false, &bent).unwrap();
        // The cells past the edge, and what is drawn of the skirt.
        let past = |x: &u32| level.center[0] + (f64::from(*x) - 7.0) * level.step <= 0.0;
        let cells = (0..16).flat_map(|z| (0..16).map(move |x| (x, z)));
        let cells = cells.filter(|(x, _)| past(x));
        let skirt = ranges.skirt_of(&level, 16, layout.size);
        let skirt = skirt.iter().map(|r| r.start as usize..r.end as usize);
        let mut drawn: Vec<u32> = cells.flat_map(|(x, z)| cell_fan(16, x, z)).collect();
        drawn.extend(skirt.flat_map(|r| &indices[r]));
        for t in drawn.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh[i as usize]);
            if a.x == b.x && b.x == c.x {
                on_edge += u32::from(a.z != b.z);
                let area = (b - a).cross(c - a).length() * 0.5;
                assert!(area < 1e-4, "{a} {b} {c}: a wall of {area} m²");
            }
        }
    }
    assert!(on_edge > 0, "no cell lay past the edge");
}

/// Each block of a clipmap level of `n` quads a side ([`ring_indices`]'s
/// order): its box in the terrain's space, its xz the block's square on
/// the terrain (its edges are on the parent lattice), its y the height range.
pub(crate) fn level_blocks(
    level: &TerrainLevel,
    n: u32,
    unit: f32,
    size: Vec2,
    (hmin, hmax): (f32, f32),
) -> Vec<(Vec3, Vec3)> {
    let q = (n / BLOCKS) as f64;
    let lo = -size * 0.5;
    let mut out = Vec::with_capacity((BLOCKS * BLOCKS) as usize);
    for bz in 0..BLOCKS {
        for bx in 0..BLOCKS {
            let corner = |i: usize, b: u32| {
                let g = b as f64 * q - n as f64 * 0.5;
                let c = level.center[i] + g * level.step;
                let ext = if i == 0 { size.x } else { size.y } as f64;
                ((c * unit as f64).clamp(0.0, ext)) as f32
            };
            let a = Vec2::new(corner(0, bx), corner(1, bz));
            let b = Vec2::new(corner(0, bx + 1), corner(1, bz + 1));
            out.push((
                Vec3::new(lo.x + a.x, hmin, lo.y + a.y),
                Vec3::new(lo.x + b.x, hmax, lo.y + b.y),
            ));
        }
    }
    out
}
