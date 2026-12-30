//! The light at the bottom of a pit, whose walls are the terrain's.

use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Background, Camera, Exposure, GlobalIllumination, Material, Projection, RenderDesc,
    RenderScene, RenderTarget, Renderer, Terrain, TerrainControl, TerrainData, TerrainLayer,
    Tonemap, TracedGroundBuild, shapes,
};

const SIZE: usize = 128;

/// The mean light on the side of a white block at the bottom of a pit 30 m
/// deep under a grey sky, its ground a field in memory or streamed as a
/// cooked one is. All of it wears the second of its two layers.
fn seen(streamed: bool) -> f32 {
    let mut renderer = Renderer::new_blocking(&RenderDesc {
        width: SIZE as u32,
        height: SIZE as u32,
        ..Default::default()
    })
    .expect("renderer");
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.6, 5.0),
        target: Vec3::new(0.0, 1.5, 0.0),
        projection: Projection::Perspective {
            fov_y_degrees: 30.0,
        },
        near: 0.1,
        exposure: Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::splat(0.5));
    scene.lighting.light.intensity = 0.0;
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    scene.look.post.ssr = None;
    scene.look.post.gi = Some(GlobalIllumination::default());
    let field = TerrainData {
        heights: (0..129 * 129)
            .map(|i| {
                let off = Vec2::new((i % 129) as f32, (i / 129) as f32) - 64.0;
                (6.0 * (off.length() - 7.0)).clamp(0.0, 30.0)
            })
            .collect(),
        control: Some(TerrainControl {
            width: 129,
            height: 129,
            rgba: [0, 255, 0, 0].repeat(129 * 129).into(),
            tracks: false,
        }),
        ..TerrainData::flat(Vec2::splat(128.0), 129, 129)
    };
    let mut ground = scene.add_terrain(field.clone());
    if streamed {
        let (tiles, range) = scene.terrain_field_tiles(ground).expect("field");
        let layout = *tiles.layout();
        ground = scene.add_terrain_stream(layout, range);
        for i in 0..layout.tile_count() {
            assert!(scene.set_terrain_tile(ground, i, Some(tiles.tile(i).into())));
        }
        scene.trace_terrain(ground, TracedGroundBuild::new(field).finish());
    }
    let layer = |color| TerrainLayer {
        color: Vec3::splat(color),
        ..Default::default()
    };
    scene.world.terrains.push(Terrain {
        layers: vec![layer(0.02), layer(0.7)],
        ..Terrain::new(ground)
    });
    let white = scene.add_material(Material {
        base_color: [0.7, 0.7, 0.7, 1.0],
        roughness: 1.0,
        ..Default::default()
    });
    let block = scene.add_mesh(shapes::cuboid(Vec3::new(4.0, 3.0, 1.0)));
    scene.add_instance(
        block,
        white,
        Mat4::from_translation(Vec3::new(0.0, 1.5, 0.0)),
    );
    renderer
        .render_capture(&scene, &RenderTarget::Offscreen)
        .expect("render");
    let image = renderer.read_offscreen().expect("capture");
    let pixels = image.pixels.as_chunks::<4>().0;
    let middle = SIZE / 4..3 * SIZE / 4;
    let side = middle
        .clone()
        .flat_map(|y| middle.clone().map(move |x| y * SIZE + x));
    side.map(|i| f32::from(pixels[i][1])).sum::<f32>() / (SIZE * SIZE / 4) as f32
}

#[test]
#[ignore = "requires GPU"]
fn a_streamed_terrain_keeps_the_sky_off_as_one_in_memory_does() {
    let (memory, streamed) = (seen(false), seen(true));
    println!("in memory {memory:.1}, streamed {streamed:.1}");
    assert!(memory > 1.0, "{memory}");
    assert!(
        (streamed / memory - 1.0).abs() < 0.05,
        "{streamed} for {memory}"
    );
}
