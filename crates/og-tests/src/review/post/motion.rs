//! Motion blur: a car and a barrel crossing the market square at noon.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::physical_light_under;
use crate::stage::square::{market_square, wares};
use glam::{Mat4, Vec3};
use og_render::{Camera, MotionBlur, RenderScene};

/// `post-motion-blur`: the market square at noon, a car driving across
/// it (0.7 m a frame) and a barrel come loose rolling over the setts
/// towards the camera's right, the camera panning with them
/// ([`move_street_blur`]), after four frames: the car and the barrel
/// smeared along their own motion (per object), the square behind them
/// along the camera's.
pub(super) fn motion_blur(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let (car, paint) = kit::prop(&mut scene, "car").rooted(&mut scene, CAR_HEIGHT);
    scene.add_instance(car, paint, car_at(0));
    let (barrel, oak) = kit::prop(&mut scene, "winebarrel").rooted(&mut scene, BARREL_HEIGHT);
    scene.add_instance(barrel, oak, barrel_at(0));
    market_square(&mut scene);
    wares(&mut scene, Vec3::new(-6.0, 0.0, -10.0), 0.3);
    wares(&mut scene, Vec3::new(5.0, 0.0, -12.0), -0.4);
    physical_light_under(&mut scene, Vec3::new(0.35, 0.8, 0.45));
    scene.look.post.motion_blur = Some(MotionBlur::default());
    scene.frame.camera = street_blur_camera(0);
    g.scene = scene;
    g.frames = 4;
    g.update = Some(move_street_blur);
    Ok(())
}

/// The car's and the barrel's heights, and the barrel's radius.
const CAR_HEIGHT: f32 = 1.45;
const BARREL_HEIGHT: f32 = 1.0;
const BARREL_RADIUS: f32 = BARREL_HEIGHT * 0.58 / 1.9;

/// The car driving across the square at `frame`: 0.7 m a frame along +x.
fn car_at(frame: u32) -> Mat4 {
    Mat4::from_translation(Vec3::new(-9.0 + 0.7 * frame as f32, 0.0, -5.0))
}

/// The barrel rolling across the setts towards the camera's right at
/// `frame`, turning by the distance it rolls.
fn barrel_at(frame: u32) -> Mat4 {
    let x = -2.6 + 0.35 * frame as f32;
    Mat4::from_translation(Vec3::new(x, BARREL_RADIUS, 1.6))
        * Mat4::from_rotation_z(-(x / BARREL_RADIUS))
        * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2)
        * Mat4::from_translation(Vec3::new(0.0, -0.5 * BARREL_HEIGHT, 0.0))
}

fn street_blur_camera(frame: u32) -> Camera {
    Camera {
        position: Vec3::new(frame as f32 * 0.25, 1.8, 7.0),
        target: Vec3::new(frame as f32 * 0.25, 1.6, -4.0),
        far: 2500.0,
        ..Default::default()
    }
}

/// Moves the car (instance 0), the barrel (instance 1) and the camera to
/// `frame`, with their previous transforms for the per-object motion
/// vectors.
fn move_street_blur(scene: &mut RenderScene, frame: u32) {
    let prev = frame.saturating_sub(1);
    scene.objects.previous_transforms = scene
        .objects
        .instances
        .iter()
        .map(|i| i.transform)
        .collect();
    scene.objects.previous_transforms[0] = car_at(prev);
    scene.objects.previous_transforms[1] = barrel_at(prev);
    scene.objects.instances[0].transform = car_at(frame);
    scene.objects.instances[1].transform = barrel_at(frame);
    scene.frame.camera = street_blur_camera(frame);
    crate::stage::clock::tick_all(scene, frame as u64);
}
