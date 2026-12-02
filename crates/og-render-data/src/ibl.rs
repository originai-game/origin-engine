/// Levels of every GGX-prefiltered cube: the environment's, a reflection
/// probe's, the live sky's and a cooked environment map's.
pub const PREFILTER_MIPS: u32 = 7;

/// The roughness ↔ level mapping every prefiltered cube shares, baked and
/// sampled alike: level `lod` holds the perceptual roughness `r` with
/// `lod / (PREFILTER_MIPS - 1) = r (2 - r)` (Filament's), so the smooth
/// half of the range, whose lobes change fastest, takes most of the
/// levels. frame.wgsl's `prefilter_lod` is [`prefilter_lod`] for the
/// shaders.
pub fn prefilter_lod(roughness: f32) -> f32 {
    let r = roughness.clamp(0.0, 1.0);
    r * (2.0 - r) * (PREFILTER_MIPS - 1) as f32
}

/// The roughness level `mip` is filtered at: [`prefilter_lod`]'s inverse.
pub fn prefilter_roughness(mip: u32) -> f32 {
    let t = (mip as f32 / (PREFILTER_MIPS - 1) as f32).min(1.0);
    1.0 - (1.0 - t).sqrt()
}

/// The sheen lobe (Estevez and Kulla's Charlie), shared with the physical
/// lit shader: the table's blue channel is its directional albedo.
pub const SHEEN_WGSL: &str = wgsl!("sheen.wgsl");
