//! Where a view's grass goes: the blue-noise tile, the distance table and the chunks a view reaches.

use super::*;

/// The grass's hash: hash.wgsl's `pcg`, which the blades' shaders draw from.
pub use og_core::hash::pcg as hash;

/// The blue-noise tile: [`TILE_POINTS`] points in the unit square,
/// wrapping, in progressive order (every prefix is itself evenly spread,
/// so thinning by rank keeps the field even). Mitchell's best candidate
/// with a fixed seed, baked: `data/grass-tile-1024.f32` holds each point's
/// x and y as little-endian f32s, [`best_candidate`]'s output
/// (`OG_BLESS_GRASS_TILE=1` writes it again). Made at run time it was
/// 6 million distance tests, 116 ms of a web worker's first grass frame.
pub fn blue_noise_tile() -> &'static [Vec2] {
    static TILE: OnceLock<Vec<Vec2>> = OnceLock::new();
    static BYTES: &[u8; TILE_POINTS as usize * 8] =
        include_bytes!("../../../../data/grass-tile-1024.f32");
    TILE.get_or_init(|| {
        let f = |i: usize| f32::from_le_bytes(BYTES[i * 4..i * 4 + 4].try_into().expect("4 bytes"));
        (0..TILE_POINTS as usize)
            .map(|i| Vec2::new(f(2 * i), f(2 * i + 1)))
            .collect()
    })
}

/// How density and detail fall off with distance, for a field reaching
/// `radius` metres. Full ribbons give way to forked tufts and finally
/// strips as the projected area of a blade falls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DistanceLod {
    pub radius: f32,
    /// Where LOD 1 and LOD 2 start (m).
    pub lod_start: [f32; 2],
    /// Where the last fade starts, a share of the radius.
    pub fade_start: f32,
    /// The band each level boundary dithers over (m).
    pub band: f32,
    /// The share of blades kept where LOD 2 starts and where the fade starts.
    pub density_at: [f32; 2],
    /// A further share kept from LOD 1 on (the survivors widen).
    pub mid_range: f32,
    /// The most a thinned blade widens.
    pub widest: f32,
}

impl DistanceLod {
    pub fn for_radius(radius: f32) -> DistanceLod {
        DistanceLod {
            radius,
            lod_start: [0.14 * radius, 0.54 * radius],
            fade_start: 0.8,
            band: 0.08 * radius,
            density_at: [0.44, 0.09],
            mid_range: 0.5,
            widest: 2.5,
        }
    }

    /// The share of blades drawn at `d` (cover_blades_view.wgsl `grass_falloff`).
    pub fn falloff(&self, d: f32) -> f32 {
        let into = ((d - (self.lod_start[0] - self.band * 0.5)) / self.band).clamp(0.0, 1.0);
        self.thinning(d) * (1.0 + (self.mid_range - 1.0) * into)
    }

    fn thinning(&self, d: f32) -> f32 {
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t.clamp(0.0, 1.0);
        let [lod1, lod2] = self.lod_start;
        let [at2, at_edge] = self.density_at;
        let edge = self.radius * self.fade_start;
        if d <= lod1 {
            1.0
        } else if d <= lod2 {
            lerp(1.0, at2, (d - lod1) / (lod2 - lod1).max(1e-4))
        } else if d <= edge {
            lerp(at2, at_edge, (d - lod2) / (edge - lod2).max(1e-4))
        } else {
            lerp(at_edge, 0.0, (d - edge) / (self.radius - edge).max(1e-4))
        }
    }

    /// The level of a blade at `d` with dither `dither` in [0, 1)
    /// (cover_blades_view.wgsl `grass_lod`).
    pub fn lod(&self, d: f32, dither: f32) -> u32 {
        self.lod_start
            .iter()
            .filter(|&&s| dither < (d - (s - self.band * 0.5)) / self.band)
            .count() as u32
    }
}

/// How the blue-noise tile covers a field's chunks, in the terrain's space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldLayout {
    /// A chunk's side.
    pub chunk: f32,
    pub tiles_per_side: u32,
    pub tile: f32,
    /// Candidates and wanted blades per square metre.
    pub candidates: f32,
    pub density: f32,
}

impl FieldLayout {
    /// The coarsest tiling with at least `density` blades per square
    /// metre in candidates, for a terrain stretched `along` times along x
    /// and z.
    pub fn new(density: f32, along: f32) -> FieldLayout {
        let chunk = CHUNK / along.max(1e-4);
        let density = density.clamp(0.0, 4000.0) * along * along;
        let tiles = ((chunk * (density / TILE_POINTS as f32).sqrt()).ceil() as u32).clamp(1, 64);
        let tile = chunk / tiles as f32;
        FieldLayout {
            chunk,
            tiles_per_side: tiles,
            tile,
            candidates: TILE_POINTS as f32 / (tile * tile),
            density,
        }
    }
}

/// What the chunks are planned for.
pub struct PlanView<'a> {
    /// The terrain's placement (frame coordinates), size and height range.
    pub model: Mat4,
    pub size: Vec2,
    /// How far into a chunk of the world's grid its -x, -z corner lies (m).
    pub into: Vec2,
    pub range: (f32, f32),
    pub camera: Vec3,
    pub orthographic: bool,
    /// Whether a world box (min, max corner) is in the view (or casts into
    /// it).
    pub visible: &'a dyn Fn(Vec3, Vec3) -> bool,
}

/// A chunk within the field's distance of the camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChunkView {
    /// Its column and row among the terrain's chunks (the first holds its
    /// -x, -z corner).
    pub at: [u32; 2],
    /// How far its nearest and farthest ground lie from the camera (m; 0
    /// orthographic).
    pub near: f32,
    pub far: f32,
    /// Whether the view draws it (it is in the view or throws its shadow
    /// into it).
    pub drawn: bool,
}

/// The chunks of field `g` (`density` blades per square metre) within
/// `distance` of view `v`'s camera, the nearest first.
pub fn chunks(g: &Grass, density: f32, distance: f32, v: &PlanView) -> Vec<ChunkView> {
    let along = horizontal_scale(v.model);
    let layout = FieldLayout::new(density, along);
    let local = v.model.inverse().transform_point3(v.camera);
    // From the first chunk's corner, which the terrain's lies `into`.
    let from = v.size * 0.5 + v.into;
    let end = v.size + v.into;
    let eye = Vec2::new(local.x, local.z) + from;
    let reach = distance / along;
    let n = (end / layout.chunk).ceil();
    let lo = ((eye - reach) / layout.chunk).floor().max(Vec2::ZERO);
    let hi = ((eye + reach) / layout.chunk).ceil().min(n).max(Vec2::ZERO);
    let tall = g.tallest() * (1.0 + g.lean.abs().min(1.0) + g.clump_lean.abs());
    let mut out = Vec::new();
    for cz in lo.y as u32..hi.y as u32 {
        for cx in lo.x as u32..hi.x as u32 {
            let a = Vec2::new(cx as f32, cz as f32) * layout.chunk;
            let b = (a + layout.chunk).min(end);
            let a = a.max(v.into);
            let near = if v.orthographic {
                0.0
            } else {
                (eye.clamp(a, b) - eye).length() * along
            };
            if !v.orthographic && near >= distance {
                continue;
            }
            let (lo, hi) = world_box(
                v.model,
                Vec3::new(a.x - from.x, v.range.0, a.y - from.y),
                Vec3::new(b.x - from.x, v.range.1 + tall, b.y - from.y),
            );
            // grass_kept uses 3D distance. A camera above the chunk can
            // see a higher LOD number than its horizontal span suggests.
            let far = if v.orthographic {
                0.0
            } else {
                (v.camera - lo).abs().max((v.camera - hi).abs()).length()
            };
            out.push(ChunkView {
                at: [cx, cz],
                near,
                far,
                drawn: (v.visible)(lo, hi),
            });
        }
    }
    og_core::sort::sort_by(&mut out, |a, b| {
        a.near
            .total_cmp(&b.near)
            .then((a.at[1], a.at[0]).cmp(&(b.at[1], b.at[0])))
    });
    out
}

/// The coarsest level that keeps a share `share` (0..1] of a spot's
/// blades: level k keeps 2^-k of the tile's points.
pub fn level_of(share: f32) -> u32 {
    let mut k = 0;
    while k + 1 < LEVELS && share <= 0.5f32.powi(k as i32 + 1) {
        k += 1;
    }
    k
}

/// The points of the tile a chunk filled at level `k` keeps candidates
/// of, for a field keeping `keep` of the tile at its densest spot.
pub fn level_points(k: u32, keep: f32) -> u32 {
    ((keep * 0.5f32.powi(k as i32) * TILE_POINTS as f32).ceil() as u32).clamp(1, TILE_POINTS)
}

/// The world box (min, max corner) of box `lo`..`hi` placed by `model`.
pub(super) fn world_box(model: Mat4, lo: Vec3, hi: Vec3) -> (Vec3, Vec3) {
    (0..8).fold((Vec3::MAX, Vec3::MIN), |(a, b), i| {
        let p = model.transform_point3(Vec3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        ));
        (a.min(p), b.max(p))
    })
}
