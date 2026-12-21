/// The most a drawn level's error may cover on the screen, in pixels of
/// the render target's height, at bias 1.
pub const LOD_PIXEL_ERROR: f32 = 1.0;

/// How many times [`LOD_PIXEL_ERROR`] the pieces of a thinned level may
/// move on the screen (a crown's leaves or needle cards, kept one in a few
/// and drawn larger): the level covers what the full mesh covers, so it
/// reads as the same crown until a piece's growth spans this many pixels.
/// The cook divides such a level's error by it.
pub const LOD_THINNED_PIXELS: f32 = 4.0;

/// How far past its threshold (a fraction of it) the projected error must
/// go before the level changes.
pub const LOD_HYSTERESIS: f32 = 0.15;

/// The most levels a chain keeps (the cook writes at most eight).
pub const MAX_LOD_LEVELS: usize = 8;
