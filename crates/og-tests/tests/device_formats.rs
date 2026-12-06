//! A device made again after a loss that takes other texture encodings
//! than the lost one (G1-4; a browser may come back without BC, or on
//! another adapter): a cooked Basis texture transcoded for the old device
//! is refused by the new one, and transcoded again from the bundle for it
//! draws the frame a renderer made with those encodings from the start
//! draws. og-runtime's `assets::retranscode` does the transcoding again
//! for a game (tests/display.rs checks it without a GPU). GPU test: the
//! coordinator runs it on the runners (metal on macrunner, DX12 on
//! studio-win).
//!
//! Ways this could fail: the new device handed the old encoding (a
//! validation error, or a panic natively); a texture transcoded again
//! for the old formats instead of the new ones; a recreated renderer that
//! draws a texture replaced on its first frame differently from a fresh
//! one.

use glam::{Mat4, Vec3};
use og_cook::runtime::{Bundle, CookedTexture};
use og_cook::{CookOptions, cook_project};
use og_render::{
    Antialias, Camera, DirectionalLight, Material, RenderDesc, RenderScene, RenderTarget, Renderer,
    RgbaImage, TextureCompression, TextureFormat, TextureSource, shapes,
};
use og_tests::harness::pixels::out_dir;
use og_tests::registry;

/// A 16×16 colour texture cooked (Basis encoding) into a scratch project.
fn cooked() -> CookedTexture {
    let root = out_dir("og-device-formats");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("assets/tex")).expect("assets dir");
    let image = image::RgbaImage::from_fn(16, 16, |x, y| {
        image::Rgba([(x * 16) as u8, (y * 16) as u8, ((x ^ y) * 16) as u8, 255])
    });
    image
        .save(root.join("assets/tex/grad.png"))
        .expect("write the png");
    for (file, text) in [
        ("og-project.json", r#"{"engine":"0.9.0"}"#),
        (
            "project.ts",
            "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'device-formats',id:'device-formats',entry:'src/main.ts'});",
        ),
        ("src/main.ts", "export default {};"),
        (
            "content/tex/grad.ts",
            "import {file} from '@origingame/engine/author';export default file.import({kind:'texture',source:'assets/tex/grad.png'});",
        ),
    ] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).expect("project dir");
        std::fs::write(path, text).expect("project file");
    }
    let report = cook_project(&root, &CookOptions::default()).expect("cook");
    assert!(report.ok(), "{:?}", report.errors());
    Bundle::open(&root.join("cooked"))
        .expect("bundle")
        .load_texture("base/tex/grad")
        .expect("the texture loads")
}

/// The capture of `scene`: its bytes are a function of the scene alone.
/// A plain frame's are not: natively a lit pipeline draws with a variant
/// for the frame's features until its full variant has compiled in the
/// background (pipeline_features.rs), and the two differ in their last
/// bit, so two renderers' frames match only when their compiles finished
/// at the same frame.
fn draw(renderer: &mut Renderer, scene: &RenderScene) -> RgbaImage {
    renderer
        .render_capture(scene, &RenderTarget::Offscreen)
        .expect("frame");
    renderer.read_offscreen().expect("capture")
}

#[test]
#[ignore = "requires GPU"]
fn a_device_with_other_encodings_draws_textures_transcoded_again_for_it() {
    let texture = cooked();
    let base_desc = RenderDesc {
        width: 160,
        height: 90,
        antialias: Antialias::Off,
        ..registry::default_desc()
    };
    let mut scene = RenderScene::new();
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 0.0, 2.5),
        target: Vec3::ZERO,
        ..Default::default()
    };
    scene.lighting.light = DirectionalLight {
        direction_to_light: Vec3::new(0.3, 0.6, 0.8).normalize(),
        intensity: 2.0,
        ..Default::default()
    };
    let mesh = scene.add_mesh(shapes::cuboid(Vec3::new(2.0, 2.0, 0.1)));
    let m = scene.add_material(Material {
        base_color: [1.0, 1.0, 1.0, 1.0],
        roughness: 0.7,
        ..Default::default()
    });
    scene.add_instance(mesh, m, Mat4::IDENTITY);

    let mut renderer = Renderer::new_blocking(&base_desc).expect("renderer");
    let old = renderer.info().texture_formats.clone();
    let source = texture.to_texture_source(Some(&old)).expect("transcode");
    assert!(
        matches!(&source, TextureSource::Encoded(u) if u.desc.format != TextureFormat::Rgba8),
        "this device takes no compressed encoding ({old:?}): nothing to check"
    );
    let t = scene.add_texture_source(source);
    let mut material = *scene.standard_material(m).expect("standard");
    material.map = t.slot();
    scene.set_standard_material(m, material);
    draw(&mut renderer, &scene);

    renderer.lose_device();
    let mut again = renderer
        .successor()
        .with_texture_compression(TextureCompression::Off)
        .make_blocking()
        .expect("a new device");
    drop(renderer);
    let new = again.info().texture_formats.clone();
    assert_eq!(new.supported, vec![TextureFormat::Rgba8], "{new:?}");
    // The old device's encoding is refused, not handed to the new device.
    match again.render(&scene, &RenderTarget::Offscreen) {
        Err(og_render::RenderError::Unsupported(_)) => {}
        other => panic!(
            "the lost device's encoding on the new one: {:?}",
            other.map(|_| ())
        ),
    }

    let source = texture.to_texture_source(Some(&new)).expect("transcode");
    match source {
        TextureSource::Rgba(data) => {
            scene.set_texture(t, data);
        }
        TextureSource::Encoded(upload) if upload.desc.format == TextureFormat::Rgba8 => {
            scene.set_texture_upload(t, upload);
        }
        other => panic!(
            "transcoded again to an encoding the new device does not take: {:?}",
            match other {
                TextureSource::Encoded(u) => Some(u.desc.format),
                _ => None,
            }
        ),
    }
    let after = draw(&mut again, &scene);

    let desc = RenderDesc {
        texture_compression: TextureCompression::Off,
        ..base_desc
    };
    let mut fresh = Renderer::new_blocking(&desc).expect("renderer");
    let expected = draw(&mut fresh, &scene);
    assert!(
        after.pixels == expected.pixels,
        "the recreated renderer's frame differs from a fresh renderer's with the same encodings"
    );
}
