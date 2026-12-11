//! The grass's uniforms: what its generate and draw shaders read of a field.

use super::*;

/// A field's canopy as the shaders hold it (cover_blades.wgsl `grass_canopy`):
/// its extinction per metre of a ray
/// (blades per square metre times their width times [`Grass::area`] times
/// [`CANOPY_BLOCKING`]) and its top, the field's mean blade height.
pub(crate) fn canopy(g: &Grass) -> [f32; 2] {
    [
        g.density.max(0.0) * g.width.max(0.0) * g.area() * CANOPY_BLOCKING,
        g.height * (1.0 - 0.5 * g.height_variation.clamp(0.0, 1.0)),
    ]
}

/// The seed as the shaders read it: 24 bits, exact in an f32.
pub(super) fn seed_bits(seed: u32) -> f32 {
    (hash(seed ^ 0x9e37_79b9) >> 8) as f32
}

/// `GrassFill` in cover_blades_fill.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct FillGpu {
    pub(super) counts: [u32; 4],
    pub(super) field: [f32; 4],
    pub(super) chunk: [f32; 4],
    pub(super) shape: [f32; 4],
    pub(super) clump: [f32; 4],
    pub(super) maps: [f32; 4],
}

/// `GrassUniform` in cover_blades_view.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct DrawGpu {
    pub(super) view_proj: [[f32; 4]; 4],
    pub(super) prev_view_proj: [[f32; 4]; 4],
    pub(super) model: [[f32; 4]; 4],
    pub(super) eye: [f32; 4],
    pub(super) forward: [f32; 4],
    pub(super) heights: [f32; 4],
    pub(super) lod: [f32; 4],
    pub(super) lod_density: [f32; 4],
    pub(super) limits: [f32; 4],
    pub(super) motion: [f32; 4],
    pub(super) trample: [f32; 4],
    pub(super) sun: [f32; 4],
    pub(super) shape: [f32; 4],
    pub(super) base_color: [f32; 4],
    pub(super) tip_color: [f32; 4],
    pub(super) dry_color: [f32; 4],
    pub(super) variation: [f32; 4],
    pub(super) rows: [u32; 4],
    pub(super) canopy: [f32; 4],
    pub(super) style: [f32; 4],
    pub(super) wind: [WindFieldGpu; 2],
}

/// `GrassShow` in cover_blades_show.wgsl, as the words the CPU writes:
/// its counts, an owner per page of the pool, then four words per drawn
/// chunk.
pub(super) struct ShowGpu(pub(super) Vec<u32>);

impl ShowGpu {
    /// Words before the chunks'.
    const HEAD: usize = 4 + (POOL_BLADES / PAGE) as usize;
    /// Bytes of the whole uniform.
    pub(super) const BYTES: u64 = (Self::HEAD as u64 + MAX_CHUNKS as u64 * 4) * 4;

    pub(super) fn new(crossed: bool) -> Self {
        let mut words = vec![0; Self::HEAD];
        words[1] = u32::from(crossed);
        ShowGpu(words)
    }

    /// Adds a drawn chunk whose rank table is `table` and whose longest
    /// draw keeps `buckets` buckets of points, their blades within its
    /// first `pages` pages from `first_page`; answers its record.
    pub(super) fn chunk(&mut self, table: u32, buckets: u32, first_page: u32, pages: u32) -> u32 {
        let record = self.0[0];
        self.0[0] += 1;
        for page in first_page..first_page + pages {
            self.0[4 + page as usize] = record + 1;
        }
        self.0.extend([table, buckets, pages, 0]);
        record
    }
}

/// A field's look as `GrassUniform` holds it: `base_color`, `tip_color`,
/// `dry_color` and `variation`.
pub(super) fn look_gpu(g: &Grass, distance: f32) -> [[f32; 4]; 4] {
    [
        g.base_color
            .extend(g.translucency.clamp(0.0, 1.0))
            .to_array(),
        g.tip_color.extend(SHEEN).to_array(),
        g.dry_color.extend(g.roughness.clamp(0.04, 1.0)).to_array(),
        [
            g.color_variation.clamp(0.0, 1.0),
            g.dryness.clamp(0.0, 1.0),
            g.patch(),
            distance,
        ],
    ]
}

/// How far lying snow weighs the blades down, 0..1 (`GrassUniform.limits.w`,
/// cover_blades_vertex.wgsl): its cover, as weather_surface.wgsl lays it. A
/// uniform for the whole field, so the lit, prepass and shadow passes and
/// the motion vectors bend every blade alike (a roof's shelter is not in
/// the shadow pass).
pub(super) fn snow_weight(scene: &crate::RenderScene) -> f32 {
    let snow = scene
        .atmosphere
        .surface_weather
        .as_ref()
        .map_or(0.0, |w| w.snow.clamp(0.0, 1.0));
    let t = (snow / 0.6).min(1.0);
    t * t * (3.0 - 2.0 * t)
}
