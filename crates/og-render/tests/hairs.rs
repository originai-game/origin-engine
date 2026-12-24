//! A mesh of hairs thinner than a pixel (`StandardMaterial::minWidth`)
//! stays a whole line and covers what it covered, however thin it gets.

use glam::{Mat4, Vec3};
use og_render::{
    Antialias, Background, Camera, MeshData, Projection, RenderDesc, RenderScene, StandardMaterial,
    Tonemap, Vertex, render_to_rgba,
};

/// The light of each row of a slanted white line `width` pixels wide on
/// black, in pixels of white.
fn rows(width: f32, least: f32) -> Vec<f32> {
    const SIDE: u32 = 128;
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: Vec3::Z,
        target: Vec3::ZERO,
        // A pixel is a hundredth across.
        projection: Projection::Orthographic {
            height: SIDE as f32 * 0.01,
        },
        exposure: og_render::Exposure::Manual { ev: 0.0 },
        ..Default::default()
    };
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    scene.look.post.tonemap = Tonemap::None;
    scene.look.post.bloom = None;
    let radius = 0.5 * width * 0.01;
    let corner = |x: f32, y: f32, side: f32| Vertex {
        position: [x + side * radius, y, 0.0],
        normal: [side, 0.0, 0.0],
        uv: [radius, 0.0],
        ..Default::default()
    };
    let line = scene.add_mesh(MeshData {
        vertices: vec![
            corner(-0.07, -1.0, -1.0),
            corner(-0.07, -1.0, 1.0),
            corner(0.09, 1.0, 1.0),
            corner(0.09, 1.0, -1.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
    });
    let white = scene.add_standard_material(StandardMaterial {
        minWidth: least,
        ..StandardMaterial::basic(Vec3::ONE)
    });
    scene.add_instance(line, white, Mat4::IDENTITY);
    let desc = RenderDesc {
        width: SIDE,
        height: SIDE,
        antialias: Antialias::Off,
        ..Default::default()
    };
    let image = render_to_rgba(&desc, &scene).expect("a GPU adapter");
    let light = |byte: u8| {
        let s = f32::from(byte) / 255.0;
        // The display pass dithers black to 1.
        if byte < 2 {
            0.0
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    image
        .pixels
        .chunks(4 * SIDE as usize)
        .map(|row| row.as_chunks::<4>().0.iter().map(|p| light(p[1])).sum())
        .collect()
}

#[test]
#[ignore = "requires GPU"]
fn a_hair_under_a_pixel_wide_fades_whole() {
    let gaps = |rows: &[f32]| rows.iter().filter(|r| **r <= 0.0).count();
    for width in [0.6, 0.15] {
        assert_ne!(
            gaps(&rows(width, 0.0)),
            0,
            "{width} px wide has no gap to close"
        );
        let faded = rows(width, 1.5);
        assert_eq!(gaps(&faded), 0, "rows without a hair {width} px wide");
        let mean = faded.iter().sum::<f32>() / faded.len() as f32;
        assert!(
            (mean / width - 1.0).abs() < 0.1,
            "a hair {width} px wide covers {mean} px of a row"
        );
    }
    // One wider than the least is drawn as it is.
    assert_eq!(rows(4.0, 1.5), rows(4.0, 0.0));
}
