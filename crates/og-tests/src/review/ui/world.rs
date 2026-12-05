//! UI in the 3D world: occluders over a lit scene (`ui-world`), and a UI
//! layer drawn into a render target shown on a quad (`ui-panel`).

use super::overlay::{H, W};
use crate::registry::GfxScene;
use og_core::glam::{Vec2, Vec3};
use og_render::{Background, Overlay, RenderScene, UiShape};

/// `ui-world` (`docs/ui.md` §1: anchored elements): occluders over a lit
/// 3D scene. The camera looks down -z from (0, 2, 12) at a stone wall 4 m
/// wide and 4 m tall at z = 0, centred on the screen. Two pink 160×60
/// panels sit at the screen's centre row: the left one (centred at 320,
/// 360) at a depth of 20 m with only sky behind it, shown; the right
/// (centred at 640, 360) at 20 m behind the wall (12 m), hidden.
pub(super) fn world(g: &mut GfxScene) -> Result<(), String> {
    use og_render::{Camera, Material, Projection, UiOccluder, shapes};
    let mut scene = RenderScene::new();
    crate::stage::ground::ground(&mut scene, 60.0, 1.0, 0.8);
    let wall = scene.add_mesh(shapes::cuboid(Vec3::new(4.0, 4.0, 0.4)));
    let stone = scene.add_material(Material {
        base_color: [0.55, 0.5, 0.45, 1.0],
        roughness: 0.8,
        ..Default::default()
    });
    scene.add_instance(
        wall,
        stone,
        og_core::glam::Mat4::from_translation(Vec3::new(0.0, 2.0, 0.0)),
    );
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 2.0, 12.0),
        target: Vec3::new(0.0, 2.0, 0.0),
        up: Vec3::Y,
        projection: Projection::Perspective {
            fov_y_degrees: 50.0,
        },
        near: 0.1,
        far: 200.0,
        ..Default::default()
    };
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::new(0.25, 0.35, 0.55));
    let mut o = Overlay::new(W, H, 0.0);
    // Occluded panels.
    for (x, depth) in [(320.0, 20.0), (640.0, 20.0)] {
        let rect = o.add_clip([0.0, 0.0, W, H]);
        o.ui.occluders.push(UiOccluder {
            rect,
            at: Vec2::new(x, 360.0),
            depth,
            alpha: 0.0,
            bias: 0.25,
            soft: 0.5,
        });
        o.ui.shapes.push(UiShape {
            clip: Some(rect),
            layer: 20,
            ..UiShape::rect([x - 80.0, 330.0, 160.0, 60.0], 12.0, [0.9, 0.3, 0.6, 1.0])
        });
    }
    scene.ui.overlay = Some(o);
    g.scene = scene;
    Ok(())
}

/// `ui-panel` (`docs/ui.md` §1, world panels): a UI layer drawn into a
/// render target instead of the overlay, the target the emissive map of a
/// 3 × 2 m quad turned 25° about y in front of the camera. On the quad: a
/// teal card filling it, a green bar across its lower third, a red disc
/// at its top left. The panel's rect, 480 × 320 CSS px, is on the screen
/// at (760, 380), where nothing of it may show (a panel composites
/// nowhere). The scene samples the target the frame after the UI drew it,
/// so its first frame shows the quad black.
pub(super) fn panel(g: &mut GfxScene) -> Result<(), String> {
    use og_render::{Camera, Material, Projection, RenderTargetDesc, TargetFormat, shapes};
    let mut scene = RenderScene::new();
    crate::stage::ground::ground(&mut scene, 40.0, 1.0, 0.8);
    let target = scene.add_render_target(RenderTargetDesc {
        width: 480,
        height: 320,
        format: TargetFormat::Rgba16Float,
        depth: false,
    });
    let quad = scene.add_mesh(shapes::plane_xy(3.0, 2.0));
    let screen = scene.add_material(Material {
        base_color: [0.0, 0.0, 0.0, 1.0],
        emissive: [1.0; 3],
        emissive_texture: Some(target.color),
        ..Default::default()
    });
    scene.add_instance(
        quad,
        screen,
        og_core::glam::Mat4::from_rotation_translation(
            og_core::glam::Quat::from_rotation_y(25f32.to_radians()),
            Vec3::new(0.0, 1.5, 0.0),
        ),
    );
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.5, 5.0),
        target: Vec3::new(0.0, 1.5, 0.0),
        up: Vec3::Y,
        projection: Projection::Perspective {
            fov_y_degrees: 50.0,
        },
        near: 0.1,
        far: 100.0,
        ..Default::default()
    };
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::new(0.25, 0.35, 0.55));
    let mut o = Overlay::new(W, H, 0.0);
    let (x, y) = (760.0, 380.0);
    o.ui.layers.push(og_render::UiLayer {
        capture: [200, 209],
        rect: [x, y, 480.0, 320.0],
        material: og_render::UiMaterial::Plain,
        params: [[0.0; 4]; og_render::UI_MATERIAL_PARAMS],
        mask: None,
        target: Some(target.color),
        ground: None,
        filter: None,
        backdrop: false,
    });
    let mut put = |s: UiShape| {
        o.ui.shapes.push(UiShape { layer: 200, ..s });
    };
    put(UiShape::rect(
        [x, y, 480.0, 320.0],
        0.0,
        [0.0, 0.35, 0.4, 1.0],
    ));
    put(UiShape::rect(
        [x + 40.0, y + 220.0, 400.0, 50.0],
        12.0,
        [0.1, 0.9, 0.2, 1.0],
    ));
    put(UiShape {
        geometry: og_render::UiGeometry::Ellipse,
        ..UiShape::rect([x + 30.0, y + 30.0, 80.0, 80.0], 0.0, [0.95, 0.1, 0.1, 1.0])
    });
    scene.ui.overlay = Some(o);
    g.scene = scene;
    Ok(())
}
