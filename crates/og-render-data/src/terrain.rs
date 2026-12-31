mod sampler;
pub use sampler::*;
pub mod edit;
pub mod edits;
pub mod stamp;

use crate::scene::TextureHandle;
use glam::{Vec2, Vec3};
use std::sync::Arc;

/// The most layers a terrain has, each with its own albedo and normal
/// textures (each pixel blends its four strongest).
pub const MAX_TERRAIN_LAYERS: usize = 16;
/// The most clipmap levels a terrain draws.
pub const MAX_TERRAIN_LEVELS: usize = 16;

/// A terrain's layer weights: RGBA8, one channel per layer (linear), rows
/// from -z to +z, columns from -x to +x. A map of a texel per sample (its
/// halo's too, or not) has each on its sample; any other is stretched over
/// the terrain. Past
/// four layers it holds more pages of four channels, one after the other
/// (`rgba` is `width × height × 4` bytes per page: page `p` the layers
/// `4p` to `4p + 3`); a layer past its pages reads 1.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainControl {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<[u8]>,
    /// Its last page is no layers' but where wheels run
    /// (og-worldgen's `Pavement::tracks`), drawn as [`TrackLook`] says.
    pub tracks: bool,
}

impl TerrainControl {
    /// Its layers' pages of four channels (1 to 4).
    pub fn pages(&self) -> u32 {
        (self.stored() - u32::from(self.tracks)).max(1)
    }

    /// Every page it holds, its tracks' after its layers'.
    pub fn stored(&self) -> u32 {
        let page = (self.width as usize * self.height as usize * 4).max(1);
        (self.rgba.len() / page).max(1) as u32
    }

    /// Whether it holds a texel per sample of a `columns` × `rows` field
    /// (with `halo` more on every side, or none): how many lie before the
    /// field's first.
    pub fn per_sample(&self, columns: u32, rows: u32, halo: u32) -> Option<u32> {
        [halo, 0]
            .into_iter()
            .find(|h| (self.width, self.height) == (columns + 2 * h, rows + 2 * h))
    }

    /// Its texels per cell of the field and the texel coordinate (whole at
    /// a texel's centre) of the field's first sample.
    pub fn placed(&self, columns: u32, rows: u32, halo: u32) -> (Vec2, Vec2) {
        match self.per_sample(columns, rows, halo) {
            Some(before) => (Vec2::ONE, Vec2::splat(before as f32)),
            None => (
                Vec2::new(self.width as f32, self.height as f32)
                    / Vec2::new((columns - 1) as f32, (rows - 1) as f32),
                Vec2::splat(-0.5),
            ),
        }
    }

    /// Page `p` alone: a four-channel map.
    pub fn page(&self, p: u32) -> TerrainControl {
        let n = self.width as usize * self.height as usize * 4;
        let at = (p as usize * n).min(self.rgba.len());
        TerrainControl {
            width: self.width,
            height: self.height,
            rgba: Arc::from(&self.rgba[at..(at + n).min(self.rgba.len())]),
            tracks: false,
        }
    }
}

/// The ground past a field's edges, which its neighbours own: read for the
/// normals and the coarser levels along the edge and by the cover that
/// grows beside it, so that two terrains sharing an edge shade and plant it
/// alike. Neither drawn nor collided with.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainHalo {
    /// Samples beyond the field on every side (at least 1).
    pub samples: u32,
    /// `(columns + 2 · samples)` × `(rows + 2 · samples)` heights at the
    /// field's spacing, row-major; those over the field itself are never
    /// read ([`TerrainData::at`]).
    pub heights: Arc<[f32]>,
    /// The cells cut out of it: `(columns - 1 + 2 · samples)` × `(rows - 1
    /// + 2 · samples)` bytes, as [`TerrainData::holes`]; those over the
    /// field itself are never read (`None`: no holes).
    pub holes: Option<Arc<[u8]>>,
}

/// A terrain's geometry: `columns` × `rows` heights in metres over a
/// `size` rectangle centred on the terrain's origin, row-major from -z to
/// +z and -x to +x (sample `(c, r)` at `-size / 2 + (c, r) · cell`), an
/// optional control map and optional holes.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainData {
    pub size: Vec2,
    pub columns: u32,
    pub rows: u32,
    pub heights: Arc<[f32]>,
    pub control: Option<TerrainControl>,
    /// The cells cut out of the surface: `(columns - 1)` × `(rows - 1)`
    /// bytes, row-major like the heights, cell `(c, r)` the quad whose
    /// -x, -z corner is sample `(c, r)`; non-zero is a hole. Neither drawn
    /// nor collided with (`None`: no holes).
    pub holes: Option<Arc<[u8]>>,
    /// The ground past its edges (`None`: it ends there).
    pub halo: Option<TerrainHalo>,
    /// Where its first sample lies on the world's grid of samples (column,
    /// row): what grows on it counts from the world's, so that terrains cut
    /// from one field grow what the whole would.
    pub start: [i32; 2],
}

impl TerrainData {
    /// A flat terrain of `columns` × `rows` samples at height 0.
    pub fn flat(size: Vec2, columns: u32, rows: u32) -> TerrainData {
        TerrainData {
            size,
            columns,
            rows,
            heights: Arc::from(vec![0.0; (columns * rows) as usize]),
            control: None,
            holes: None,
            halo: None,
            start: [0, 0],
        }
    }

    /// The height at sample (`c`, `r`), its halo's past its edges, clamped
    /// to the last it knows.
    pub fn at(&self, c: i64, r: i64) -> f32 {
        let (w, d) = (i64::from(self.columns), i64::from(self.rows));
        match &self.halo {
            Some(h) if !(0..w).contains(&c) || !(0..d).contains(&r) => {
                let s = i64::from(h.samples);
                let (c, r) = (
                    (c + s).clamp(0, w + 2 * s - 1),
                    (r + s).clamp(0, d + 2 * s - 1),
                );
                h.heights[(r * (w + 2 * s) + c) as usize]
            }
            _ => self.heights[(r.clamp(0, d - 1) * w + c.clamp(0, w - 1)) as usize],
        }
    }

    /// Samples it knows beyond its edges.
    pub fn halo_samples(&self) -> u32 {
        self.halo.as_ref().map_or(0, |h| h.samples)
    }

    /// Whether it or its halo has holes.
    pub fn has_holes(&self) -> bool {
        self.holes.is_some() || self.halo.as_ref().is_some_and(|h| h.holes.is_some())
    }

    /// Cells along x and z (the hole map's size).
    pub fn cells(&self) -> (u32, u32) {
        (self.columns.max(1) - 1, self.rows.max(1) - 1)
    }

    /// Whether the cell under `local` (x and z relative to the terrain's
    /// centre) is a hole; off the terrain, never.
    pub fn hole(&self, local: Vec2) -> bool {
        let Some(holes) = &self.holes else {
            return false;
        };
        TerrainSampler::of(self)
            .cell_of(local)
            .is_some_and(|(c, r)| holes[(r * self.cells().0 + c) as usize] != 0)
    }

    /// The distance between two samples along x and z.
    pub fn cell(&self) -> Vec2 {
        self.size
            / Vec2::new(
                self.columns.max(2) as f32 - 1.0,
                self.rows.max(2) as f32 - 1.0,
            )
    }

    /// Why the data cannot be drawn, if it cannot.
    pub fn check(&self) -> Result<(), String> {
        if self.columns < 2 || self.rows < 2 {
            return Err(format!(
                "a terrain needs at least 2 × 2 samples, got {} × {}",
                self.columns, self.rows
            ));
        }
        if self.heights.len() != (self.columns * self.rows) as usize {
            return Err(format!(
                "a {} × {} terrain needs {} heights, got {}",
                self.columns,
                self.rows,
                self.columns * self.rows,
                self.heights.len()
            ));
        }
        if !(self.size.x > 0.0 && self.size.y > 0.0 && self.size.is_finite()) {
            return Err(format!(
                "a terrain's size must be positive, got {}",
                self.size
            ));
        }
        if self.heights.iter().any(|h| !h.is_finite()) {
            return Err("a terrain's heights must be finite".into());
        }
        if let Some(h) = &self.halo {
            let side = |n: u32| n as usize + 2 * h.samples as usize;
            if h.samples == 0 || h.heights.len() != side(self.columns) * side(self.rows) {
                return Err(format!(
                    "a {} × {} terrain's halo of {} samples holds {} heights",
                    self.columns,
                    self.rows,
                    h.samples,
                    h.heights.len()
                ));
            }
            if h.heights.iter().any(|h| !h.is_finite()) {
                return Err("a terrain's halo heights must be finite".into());
            }
            let cells = (side(self.columns) - 1) * (side(self.rows) - 1);
            if let Some(m) = &h.holes
                && m.len() != cells
            {
                return Err(format!(
                    "a {} × {} terrain and its halo of {} samples have {cells} cells, its halo's hole map {}",
                    self.columns,
                    self.rows,
                    h.samples,
                    m.len()
                ));
            }
        }
        if let Some(h) = &self.holes {
            let (cx, cz) = self.cells();
            if h.len() != (cx * cz) as usize {
                return Err(format!(
                    "a {} × {} terrain has {} cells, its hole map {}",
                    self.columns,
                    self.rows,
                    cx * cz,
                    h.len()
                ));
            }
        }
        if let Some(c) = &self.control {
            let page = (c.width * c.height * 4) as usize;
            let pages = MAX_TERRAIN_LAYERS / 4 + usize::from(c.tracks);
            if c.width == 0
                || c.height == 0
                || c.rgba.len() % page != 0
                || !(1..=pages).contains(&(c.rgba.len() / page))
            {
                return Err(format!(
                    "a {} × {} control map needs {page} bytes per page of four layers, 1 to {pages} pages, got {}",
                    c.width,
                    c.height,
                    c.rgba.len()
                ));
            }
        }
        Ok(())
    }

    /// The height at `local` (x and z relative to the terrain's centre) on
    /// the triangles the renderer draws at its finest level and physics
    /// collides with: each cell uses the diagonal with the smaller corner
    /// height difference, ties keeping (-x, -z) to (+x, +z); clamped to the edge.
    pub fn height(&self, local: Vec2) -> f32 {
        TerrainSampler::of(self).height(local)
    }

    /// The surface normal at `local`: the samples' normals (central
    /// differences, as the renderer's normal map) interpolated bilinearly.
    pub fn normal(&self, local: Vec2) -> Vec3 {
        TerrainSampler::of(self).normal(local)
    }

    /// The lowest and highest height.
    pub fn range(&self) -> (f32, f32) {
        self.heights
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), &h| (lo.min(h), hi.max(h)))
    }
}

/// The height blend (the layers' heights sharpening their transitions,
/// `blend_weights` in terrain_layers.wgsl) a terrain takes when it names
/// none: a cooked terrain's, og.terrain.create's and a render-only one's.
pub const DEFAULT_HEIGHT_BLEND: f32 = 0.15;

/// How a terrain draws the ruts its [`TerrainControl::tracks`] place, each
/// pixel by where across the road it lies. Shading alone: the ground and what
/// drives on it keep their own heights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackLook {
    /// How much brighter a dry rut's packed ground is (a share).
    pub bright: f32,
    /// How far a rut's stones are pressed in and its ground flattened, 0 to 1.
    pub smooth: f32,
    /// Metres deep a rut is shaded.
    pub depth: f32,
    /// How much darker the loose ground beside a rut is (a share).
    pub loose: f32,
    /// How far a rut's edges stray, a share of its half width.
    pub ragged: f32,
    /// How dark and slick a rut is on soft low ground, 0 to 1.
    pub wet: f32,
}

impl Default for TrackLook {
    fn default() -> TrackLook {
        TrackLook {
            bright: 0.25,
            smooth: 0.6,
            depth: 0.05,
            loose: 0.25,
            ragged: 0.35,
            wet: 0.6,
        }
    }
}

/// One material layer of a [`Terrain`]. The default is a white layer
/// everywhere (its colour multiplies its maps; [`TerrainLayer::defaults`]
/// is the ground a terrain without layers takes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainLayer {
    /// The colour texture (sRGB; its alpha is the layer's height for
    /// `Terrain::height_blend`). `None`: `color` alone.
    pub albedo: Option<TextureHandle>,
    /// A tangent-space normal map (linear).
    pub normal: Option<TextureHandle>,
    /// Multiplies the albedo (linear).
    pub color: Vec3,
    pub roughness: f32,
    /// Metres per repeat of the textures.
    pub tile: f32,
    /// Sample by three projections blended by the normal; otherwise by
    /// the two facing the surface most (biplanar), which is from above
    /// alone up to about 35°.
    pub triplanar: bool,
    pub normal_strength: f32,
    /// The slopes (degrees from flat) where the layer shows, and how far
    /// beyond them it fades out.
    pub slope: [f32; 2],
    pub slope_fade: f32,
    /// The heights above the terrain's origin where it shows, and the fade.
    pub altitude: [f32; 2],
    pub altitude_fade: f32,
    /// Breaks the texture's repeat (0 off, 1 full): each sample blends
    /// three hexagonal tiles of the texture, each turned and moved by its
    /// own hash (Mikkelsen's hex-tiling, `terrain_lit.wgsl`), so no period
    /// shows across a field.
    pub anti_tiling: f32,
    /// Whether the texture lies one way, as ripples do: its tiles turn by 5
    /// degrees at most.
    pub directed: bool,
    /// How sharp the height blend is at this layer's edges, 0 to 1 (0: the
    /// terrain's window of 0.15, 1: a tenth of it).
    pub height_contrast: f32,
    /// How far the layer's height in the height blend is the inverse of
    /// the other layers' (0 to 1): a cover such as snow fills their
    /// hollows first where it is partly there.
    pub cover: f32,
    /// A slow drift of tone over the ground, 0 to 1: brightness by up to
    /// ±30 % over 5 to 16 of its repeats, and patches over 40 of them
    /// leaning towards [`TerrainLayer::macro_color`] (terrain_macro.wgsl
    /// `macro_tint`).
    pub macro_tint: f32,
    /// What the tint's patches multiply the colour by at full tint
    /// (linear; white: brightness alone).
    pub macro_color: Vec3,
    /// How much macro relief the layer lays over slopes, 0 to 1: gullies
    /// and spurs of 3 to 96 m bending the normal and shading the colour,
    /// each in while it spans a few pixels (terrain_macro.wgsl
    /// `macro_relief`; its octaves by `RenderQuality::terrain`).
    pub macro_relief: f32,
    /// Metres the drawn ground moves up and down by the layer's height
    /// (its albedo's alpha, about its middle) within
    /// [`Terrain::displacement_distance`] of the camera (0: flat).
    /// Only drawn: collision and og.terrain.sample keep the field.
    pub displacement: f32,
    /// How much each cell of the layer's pattern takes its own tone, 0
    /// to 1: its normal map's alpha names the cell (opaque: none), and
    /// each cell's brightness (up to ±25 %) and warmth (±20 %) move by it
    /// (`cell_tone`, terrain_layers.wgsl).
    pub cell_variation: f32,
    /// Metres from one bed of its rock to the next where it lies on a slope
    /// (0: none): each bed its own tone, shaded where it is worn back under
    /// the next (terrain_macro.wgsl `bedding`). Never on a stamp's own rock.
    /// `None`: what [`TerrainLayer::beds`] says.
    pub bedding: Option<f32>,
    /// Shown only on the ground and on what stands above it: never on a
    /// terrain stamp's faces under the ground's surface (a cave's floor
    /// and walls), where the other layers' own rules decide.
    pub surface_only: bool,
    /// How many times finer than its repeat its normal map is read again
    /// close to the camera, the two reads' slopes added (a detail normal;
    /// 0 or 1: none). The far read's mips flatten it with distance; the
    /// read stops past 64 of its repeats. Without maps, how many times the
    /// engine's grain of rock repeats in one of its own on its steep faces.
    pub detail: f32,
    /// How strongly the detail read bends the surface and, without maps,
    /// shades it (0: not read).
    pub detail_strength: f32,
    /// What physics answers for the ground where this layer shows most
    /// (og.Collider.surfaceTag; 0: the collider's own). Never drawn.
    pub surface_tag: u32,
    /// How the ground gives under what bears on it where this layer shows
    /// most (depth 0: not at all), and how what is pressed looks.
    pub soft: og_env::marks::Soft,
    pub pressed: PressedLook,
}

/// How the pressed ground of a [`TerrainLayer`] is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PressedLook {
    /// How much darker it is than the ground beside it, as a share.
    pub dark: f32,
    /// How slick, 0 (the layer's own roughness) to 1 (wet).
    pub gloss: f32,
}

impl Default for TerrainLayer {
    fn default() -> Self {
        TerrainLayer {
            albedo: None,
            normal: None,
            color: Vec3::ONE,
            roughness: 0.9,
            tile: 4.0,
            triplanar: false,
            normal_strength: 1.0,
            slope: [0.0, 90.0],
            slope_fade: 4.0,
            altitude: [-1.0e6, 1.0e6],
            altitude_fade: 4.0,
            anti_tiling: 0.7,
            directed: false,
            height_contrast: 0.0,
            cover: 0.0,
            macro_tint: 0.35,
            macro_color: Vec3::ONE,
            macro_relief: 0.35,
            displacement: 0.0,
            cell_variation: 0.5,
            bedding: None,
            surface_only: false,
            detail: 6.0,
            detail_strength: 0.35,
            surface_tag: 0,
            soft: og_env::marks::Soft::default(),
            pressed: PressedLook::default(),
        }
    }
}

impl TerrainLayer {
    /// Metres from one bed of its rock to the next, 0 for none: its own
    /// `bedding`, else 0.3 of its `tile` without maps (its steep faces are
    /// bare rock, which lies in beds) and none with them or under a
    /// `stylised` look, whose plain faces they would break up.
    pub fn beds(&self, stylised: bool) -> f32 {
        let bare = self.albedo.is_none() && self.normal.is_none();
        let unsaid = if bare && !stylised {
            0.3 * self.tile
        } else {
            0.0
        };
        self.bedding.unwrap_or(unsaid).max(0.0)
    }

    /// The ground a terrain without layers is drawn with: turf on gentle
    /// ground, bare earth from about 25°, rock from about 40°, each its
    /// own colour under its grain (a layer without maps,
    /// terrain_macro.wgsl `layer_grain`), the turf's patches drier.
    pub fn defaults() -> Vec<TerrainLayer> {
        let base = TerrainLayer {
            roughness: 0.95,
            tile: 3.0,
            slope_fade: 6.0,
            ..TerrainLayer::default()
        };
        vec![
            TerrainLayer {
                color: Vec3::new(0.105, 0.13, 0.055),
                slope: [0.0, 26.0],
                macro_tint: 0.6,
                macro_color: Vec3::new(1.45, 1.2, 0.75),
                ..base
            },
            TerrainLayer {
                color: Vec3::new(0.19, 0.15, 0.1),
                slope: [24.0, 42.0],
                macro_tint: 0.45,
                macro_color: Vec3::new(0.8, 0.85, 0.9),
                ..base
            },
            TerrainLayer {
                color: Vec3::new(0.21, 0.2, 0.185),
                roughness: 0.85,
                tile: 7.0,
                slope: [38.0, 90.0],
                macro_relief: 0.45,
                macro_color: Vec3::new(1.1, 1.0, 0.88),
                ..base
            },
        ]
    }
}

/// How finely a terrain is drawn. The zero value is the default.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TerrainLod {
    /// The finest level's spacing in metres (0: the data's sample spacing).
    pub spacing: f32,
    /// Quads per side of every level (0: 64; rounded to a multiple of 4,
    /// 16 to 256). More quads push each level's detail further out.
    pub ring: u32,
    /// GPU bytes for its resident tiles (0: [`DEFAULT_TERRAIN_BUDGET`]):
    /// how many tiles it keeps, at least 8.
    pub budget: u64,
    /// The height error, in pixels, a coarser level may show before the
    /// finer one reaches further out (0: 1; `terrain_error.rs`). Larger
    /// draws fewer vertices.
    pub error: f32,
}

/// A terrain's tile budget when its lod gives none: 96 MiB, room for every
/// tile of 1.5 km of ground at 1 m a sample, so nothing that grows within a
/// cover's reach waits for ground to stand on. A smaller terrain takes only
/// what its tiles need.
pub const DEFAULT_TERRAIN_BUDGET: u64 = 96 << 20;

impl TerrainLod {
    /// Quads per side of every level, as drawn.
    pub fn ring_quads(&self) -> u32 {
        let r = if self.ring == 0 { 64 } else { self.ring };
        (r.clamp(16, 256) / 4) * 4
    }

    /// The pixels of height error a level may show, as drawn.
    pub fn error_pixels(&self) -> f32 {
        if self.error > 0.0 { self.error } else { 1.0 }
    }

    /// GPU bytes for resident tiles, as drawn.
    pub fn budget(&self) -> u64 {
        if self.budget == 0 {
            DEFAULT_TERRAIN_BUDGET
        } else {
            self.budget
        }
    }
}

impl TerrainData {
    /// The control map's channels at `local` (four per page; 1 past its
    /// pages), bilinear between texel centres (as the renderer's linear
    /// sampler reads it), 0..1; all 1 without one.
    pub fn control_at(&self, local: Vec2) -> [f32; MAX_TERRAIN_LAYERS] {
        let Some(c) = &self.control else {
            return [1.0; MAX_TERRAIN_LAYERS];
        };
        let pages = c.pages() as usize;
        let page = (c.width * c.height * 4) as usize;
        let quads = Vec2::new((self.columns - 1) as f32, (self.rows - 1) as f32);
        let uv = ((local + self.size * 0.5) / self.size).clamp(Vec2::ZERO, Vec2::ONE);
        let (per, first) = c.placed(self.columns, self.rows, self.halo_samples());
        let t = uv * quads * per + first;
        let i = t.floor();
        let f = t - i;
        let texel = |x: f32, y: f32| -> [f32; MAX_TERRAIN_LAYERS] {
            let x = (x as i64).clamp(0, c.width as i64 - 1) as usize;
            let y = (y as i64).clamp(0, c.height as i64 - 1) as usize;
            let at = (y * c.width as usize + x) * 4;
            std::array::from_fn(|k| {
                if k / 4 < pages {
                    c.rgba[(k / 4) * page + at + k % 4] as f32 / 255.0
                } else {
                    1.0
                }
            })
        };
        let (a, b) = (texel(i.x, i.y), texel(i.x + 1.0, i.y));
        let (d, e) = (texel(i.x, i.y + 1.0), texel(i.x + 1.0, i.y + 1.0));
        std::array::from_fn(|k| {
            let lo = a[k] + (b[k] - a[k]) * f.x;
            let hi = d[k] + (e[k] - d[k]) * f.x;
            lo + (hi - lo) * f.y
        })
    }
}

/// The height over a cell of corner heights `h` (-x -z, +x -z, -x +z,
/// +x +z) at `f` (0 to 1 along x and z), on the triangle of its split
/// (og_core's heightfield_zigzag; `terrain_vertex.wgsl` split_height).
pub fn split_height(h: [f32; 4], f: Vec2) -> f32 {
    if (h[0] - h[3]).abs() > (h[1] - h[2]).abs() {
        if f.x + f.y <= 1.0 {
            h[0] + f.x * (h[1] - h[0]) + f.y * (h[2] - h[0])
        } else {
            h[3] + (1.0 - f.x) * (h[2] - h[3]) + (1.0 - f.y) * (h[1] - h[3])
        }
    } else if f.x >= f.y {
        h[0] + f.x * (h[1] - h[0]) + f.y * (h[3] - h[1])
    } else {
        h[0] + f.y * (h[2] - h[0]) + f.x * (h[3] - h[2])
    }
}
