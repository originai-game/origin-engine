//! The ground on the GPU, as what grows on it reads it.

use glam::Vec2;

/// The grounds on the GPU as what grows on them reads them; the terrain
/// renderer, which holds their tiles, answers.
pub(crate) trait GroundGpu {
    /// A ground group's layout.
    fn group_layout(&self) -> Option<&wgpu::BindGroupLayout>;

    /// Level-0 tiles `tiles` of terrain data `data` as the GPU holds them
    /// this frame (each one's data, as its address: another when it is
    /// replaced), or `None` while one is not resident.
    fn level0_slots(&self, data: usize, tiles: &[u32]) -> Option<Vec<usize>>;

    /// The tiles terrain data `data` holds, when they are all its budget has
    /// room for and it is cut into more: a tile it lacks is then left out,
    /// not still arriving.
    fn full(&self, _data: usize) -> Option<u32> {
        None
    }

    /// Bounds of level-0 heights in an inclusive sample rectangle, if resident.
    fn heights_in(&self, _data: usize, _lo: [u32; 2], _hi: [u32; 2]) -> Option<(f32, f32)> {
        None
    }

    /// A terrain data's size along x and z and its height range, once
    /// uploaded.
    fn extent_of(&self, data: usize) -> Option<(Vec2, (f32, f32))>;

    /// How a terrain data is cut into tiles, once uploaded.
    fn layout_of(&self, data: usize) -> Option<crate::terrain_tiles::TerrainLayout>;
}

/// One ground drawn this frame, as what grows on it binds it.
pub(crate) trait GroundDraw {
    /// Its group ([`TERRAIN_WGSL`]'s declarations), at group 1.
    fn group(&self) -> &wgpu::BindGroup;
    /// Its index in [`crate::RenderScene::terrains`].
    fn terrain(&self) -> usize;

    /// The content its group reads, including streamed tiles and their fades.
    fn content(&self) -> u64;
}

pub(crate) const TERRAIN_WGSL: &str = wgsl!("terrain.wgsl");
/// The blades' shared WGSL (after wind_common.wgsl).
pub(crate) const GRASS_COMMON_WGSL: &str = wgsl!("cover_blades_common.wgsl");
