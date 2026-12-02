//! The browser's TAAU motion check (`og_gfx_check_taau_motion`):
//! foreground geometry must not borrow background history under camera or
//! object motion. Integer and fractional pans exercise thin bars; an
//! occluder moved off them uncovers history that is not theirs; a rotating
//! sphere also changes the previous surface depth.

use og_render::{
    AmbientOcclusion, Antialias, Background, Camera, Exposure, Material, Projection, RenderDesc,
    RenderScene, RgbaImage, Tonemap, Upscaler, shapes,
};

/// The frames each case renders after its history is reset: the camera
/// or the objects move from frame 64 on (an uncover moves once, on the
/// last).
pub const TAAU_FRAMES: u32 = 88;

/// One motion the check draws.
#[derive(Clone, Copy, Debug)]
pub struct TaauCase {
    pub name: &'static str,
    /// The render scale (TAAU upscales from it).
    pub scale: f32,
    /// Output pixels the camera pans a frame (0: still).
    pan: f32,
    /// Ambient occlusion on: the renderer draws its depth and velocity
    /// prepass.
    prepass: bool,
    /// Output pixels the grey occluder moves off the bars on the last
    /// frame (0: none).
    uncover_pixels: u32,
    /// The bars cut to two-pixel squares (their corners).
    corners: bool,
}

const fn case(
    name: &'static str,
    scale: f32,
    pan: f32,
    prepass: bool,
    uncover_pixels: u32,
    corners: bool,
) -> TaauCase {
    TaauCase {
        name,
        scale,
        pan,
        prepass,
        uncover_pixels,
        corners,
    }
}

/// Every case, in the order the check draws them.
pub const TAAU_CASES: [TaauCase; 10] = [
    case("stationary half", 0.5, 0.0, false, 0, false),
    case("moving full", 1.0, 1.0, false, 0, false),
    case("moving half", 0.5, 1.0, false, 0, false),
    case("moving half with prepass", 0.5, 1.0, true, 0, false),
    case("uncovered half with prepass", 0.5, 0.0, true, 16, false),
    case(
        "uncovered edge half with prepass",
        0.5,
        0.0,
        true,
        14,
        false,
    ),
    case(
        "uncovered corner half with prepass",
        0.5,
        0.0,
        true,
        14,
        true,
    ),
    case("fractional pan half with prepass", 0.5, 0.5, true, 0, false),
    case(
        "fractional uncover half with prepass",
        0.5,
        0.25,
        true,
        14,
        false,
    ),
    case("moving sphere half with prepass", 0.5, 0.0, true, 0, false),
];

impl TaauCase {
    fn uncover(&self) -> bool {
        self.uncover_pixels > 0
    }

    fn sphere(&self) -> bool {
        self.name == "moving sphere half with prepass"
    }

    /// The bars' centres in output pixels.
    fn centers(&self) -> Vec<i32> {
        if self.sphere() {
            vec![128]
        } else if self.uncover() {
            (0..64).map(|i| 3 + 4 * i).collect()
        } else {
            vec![48, 80, 112, 144, 176, 208]
        }
    }

    /// The renderer it is drawn with: 256x128, TAA (upscaling at the
    /// case's render scale).
    pub fn desc(&self) -> RenderDesc {
        RenderDesc {
            width: 256,
            height: 128,
            antialias: Antialias::Taa,
            ..crate::registry::default_desc()
        }
    }

    /// Red emissive bars (or the sphere) before a white background, and
    /// the grey occluder over them when the case uncovers.
    pub fn scene(&self) -> RenderScene {
        let mut scene = RenderScene::new();
        scene.frame.quality.upscaler = Upscaler::Taau;
        // At z=0, one world step of 6/64 projects to exactly one output
        // pixel; the plane's width projects to two.
        scene.frame.camera = Camera {
            position: [0.0, 0.0, 6.0].into(),
            target: [0.0; 3].into(),
            projection: Projection::Perspective {
                fov_y_degrees: 90.0,
            },
            exposure: Exposure::linear(1.0),
            ..Default::default()
        };
        scene.lighting.environment.background = Background::Color([1.0; 3].into());
        scene.lighting.light.cast_shadows = false;
        if self.sphere() {
            // Isolate background leakage from the sphere's specular light.
            scene.lighting.light.intensity = 0.0;
            scene.lighting.environment.intensity = 0.0;
        }
        scene.look.post.tonemap = Tonemap::None;
        // AO requests the real depth/velocity prepass. The emissive bars
        // do not take ambient lighting or its occlusion.
        scene.look.post.ao = self.prepass.then(AmbientOcclusion::default);
        scene.atmosphere.fog = None;
        let mesh = scene.add_mesh(if self.sphere() {
            shapes::sphere(64, 32)
        } else {
            shapes::plane_xy(0.1875, if self.corners { 0.1875 } else { 4.0 })
        });
        let red = scene.add_material(Material {
            base_color: [0.0, 0.0, 0.0, 1.0],
            emissive: [1.0, 0.0, 0.0],
            ..Default::default()
        });
        for x in self.centers() {
            scene.add_instance(mesh, red, Default::default());
            let instance = scene.objects.instances.last_mut().unwrap();
            instance.transform.w_axis.x = (x as f32 - 128.0) * 0.09375;
            if self.corners {
                // A two-pixel square covers y=64..66. At its corner the
                // bilinear footprint can be mostly white even though the
                // current sample and output pixel are red.
                instance.transform.w_axis.y = -0.09375;
            }
        }
        if self.uncover() {
            // The grey occluder covers x=64..128 at z=1. Moving it
            // fourteen or sixteen output pixels exposes white gaps among
            // the red bars. Grey lies inside their colour box, so colour
            // clipping alone cannot reject the old occluder.
            let cover = scene.add_mesh(shapes::plane_xy(5.0, 4.0));
            let grey = scene.add_material(Material {
                base_color: [0.0, 0.0, 0.0, 1.0],
                emissive: [0.25; 3],
                ..Default::default()
            });
            scene.add_instance(cover, grey, Default::default());
            let cover = scene.objects.instances.last_mut().unwrap();
            cover.transform.w_axis.x = -2.5;
            cover.transform.w_axis.z = 1.0;
            if self.pan > 0.0 {
                // Put the old edge at x=62. Its depth footprint spans the
                // cover and background, so whole-footprint rejection
                // deliberately leaves the per-tap test.
                cover.transform.w_axis.x -= 2.0 * (5.0 / 64.0);
            }
        }
        scene
    }

    /// Moves the camera and the objects for `frame` (of [`TAAU_FRAMES`]),
    /// before it renders.
    pub fn step(&self, scene: &mut RenderScene, frame: u32) {
        let step = if self.uncover() && self.pan > 0.0 {
            u32::from(frame == TAAU_FRAMES - 1)
        } else {
            frame.saturating_sub(64)
        };
        let x = step as f32 * 0.09375 * self.pan;
        scene.frame.camera.position.x = x;
        scene.frame.camera.target.x = x;
        if !(self.uncover() || self.sphere()) {
            return;
        }
        scene.objects.previous_transforms = scene
            .objects
            .instances
            .iter()
            .map(|i| i.transform)
            .collect();
        if self.sphere() {
            let (s, c) = (-0.12 * step as f32).sin_cos();
            let transform = &mut scene.objects.instances[0].transform;
            transform.x_axis = [8.0 * c, 0.0, -8.0 * s, 0.0].into();
            transform.y_axis = [0.0, 8.0, 0.0, 0.0].into();
            transform.z_axis = [8.0 * s, 0.0, 8.0 * c, 0.0].into();
            transform.w_axis = [step as f32 * 0.08, 0.0, 0.0, 1.0].into();
        } else if frame == TAAU_FRAMES - 1 {
            scene
                .objects
                .instances
                .last_mut()
                .unwrap()
                .transform
                .w_axis
                .x += self.uncover_pixels as f32 * (5.0 / 64.0);
        }
    }

    /// The pixels checked in the last frame `image`, or the first that
    /// took history it should not have.
    pub fn check(&self, image: &RgbaImage) -> Result<u32, String> {
        let name = self.name;
        let at = |x: usize| &image.pixels[(64 * 256 + x) * 4..][..4];
        let mut checked = 0;
        if self.sphere() {
            // A radius-four sphere at x=23*.08, z=0, viewed from z=6. The
            // tangent rays bound its silhouette independently of the
            // renderer. These pixels are wholly inside it, not half-covered
            // edge pixels: at most 1/4 white (sRGB 137) is a generous
            // allowance for the red surface's resolve.
            let cx = 23.0_f32 * 0.08;
            let root = 4.0 * (cx * cx + 20.0).sqrt();
            for side in [-1.0, 1.0] {
                let edge = 128.0 + 64.0 * (6.0 * cx + side * root) / 20.0;
                let x = if side < 0.0 {
                    edge.ceil() + 1.0
                } else {
                    edge.floor() - 2.0
                } as usize;
                let pixel = at(x);
                if !(pixel[0] > 188 && pixel[1] < 137 && pixel[2] < 137) {
                    return Err(format!(
                        "TAAU {name}: fully covered sphere mixed background at ({x},64): {pixel:?}"
                    ));
                }
                checked += 1;
            }
            return Ok(checked);
        }
        if self.uncover() {
            if self.pan > 0.0 {
                // The last-frame quarter-pixel pan puts this bar at
                // x=62.75, fully covering pixel 62. The moving cover is now
                // fourteen pixels away; its old history tap must not dilute
                // the uncovered red foreground.
                let pixel = at(62);
                if !(pixel[0] > 188 && pixel[1] < 188 && pixel[2] < 188) {
                    return Err(format!(
                        "TAAU {name}: uncovered foreground retained the occluder at (62,64): {pixel:?}"
                    ));
                }
                return Ok(1);
            }
            if self.corners {
                let pixel = at(74);
                if !(pixel[0] > 188 && pixel[1] < 188 && pixel[2] < 188) {
                    return Err(format!(
                        "TAAU {name}: uncovered foreground mixed with another surface at (74,64): {pixel:?}"
                    ));
                }
                checked += 1;
            }
            // A fourteen-pixel shift is not a multiple of the bar spacing:
            // borrowing the cover's motion lands a white gap on a red bar
            // in the old frame, exposing the error.
            for x in [68, 72, 76, 77] {
                let pixel = at(x);
                if !pixel[..3].iter().all(|c| *c > 188) {
                    return Err(format!(
                        "TAAU {name}: uncovered background took unrelated history at ({x},64): {pixel:?}"
                    ));
                }
                checked += 1;
            }
            return Ok(checked);
        }
        for center in self.centers() {
            for dx in [-1, 0, 8] {
                let bar = center as f32 - 23.0 * self.pan;
                let x = (bar.floor() as i32 + dx) as usize;
                // Only a fully covered pixel has an unambiguous red result.
                // A fractional pan leaves one such pixel in each two-pixel
                // bar; integer pans leave two.
                if dx != 8 && ((x as f32) < bar - 1.0 || x as f32 + 1.0 > bar + 1.0) {
                    continue;
                }
                let pixel = at(x);
                // 188 is half linear light encoded as sRGB. Inside a bar,
                // its colour must be nearer red than white or black;
                // between bars, nearer white than red.
                let foreground = pixel[0] > 188 && pixel[1] < 188 && pixel[2] < 188;
                let background = pixel[..3].iter().all(|c| *c > 188);
                if if dx == 8 { !background } else { !foreground } {
                    return Err(format!(
                        "TAAU {name}: {} at ({x},64): {pixel:?}",
                        if dx == 8 {
                            "foreground trailed into sky"
                        } else {
                            "bar took background history"
                        }
                    ));
                }
                checked += 1;
            }
        }
        Ok(checked)
    }
}
