use glam::{Vec2, Vec3};
use og_render::{RenderScene, Terrain, TerrainData, TerrainView};

#[test]
fn an_offshore_view_keeps_a_ridge_the_next_ring_would_miss() {
    // The ridge at z=62 is exact at 2 m spacing, gone at 4 m. The 1 m
    // level ends offshore, so the first drawn level is already 2 m.
    let mut data = TerrainData::flat(Vec2::splat(128.0), 129, 129);
    let heights = std::sync::Arc::make_mut(&mut data.heights);
    for (row, h) in [(125, 1.0), (126, 2.0), (127, 1.0)] {
        heights[row * 129..(row + 1) * 129].fill(h);
    }
    let mut scene = RenderScene::new();
    let handle = scene.add_terrain(data);
    scene.world.terrains.push(Terrain::new(handle));
    let view = TerrainView {
        camera: Vec3::new(0.0, 4.0, 148.0),
        far: 500.0,
        pixel: 0.001,
        detail: 0.0,
    };
    let clip = scene.terrain_clipmap(0, &view).unwrap();
    let first = &clip.levels[0];
    assert_eq!(first.step, 2.0);
    assert!(first.morph && first.morph_start * 2.0 >= 86.0);
}
