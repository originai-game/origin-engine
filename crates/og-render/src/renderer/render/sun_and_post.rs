//! The lens flare's sources and uniform, the post chain's uniform and the
//! exposure's adaptation step, in that order.

use super::*;

pub(super) struct WriteSunAndPostInputs<'a> {
    pub hdr_curve: [f32; 4],
    pub scene: &'a RenderScene,
    pub camera: &'a Camera,
    pub cam: &'a frame::CameraFrame,
    pub aspect: f32,
    pub light: &'a crate::DirectionalLight,
    pub to_light: Vec3,
    pub uniform: &'a frame::FrameUniform,
    pub post_fx: &'a crate::PostEffects,
    pub lens_flare: Option<crate::LensFlare>,
    pub lens_rain: Option<crate::LensRain>,
    pub flare_sources_on: bool,
    pub glow: bool,
    pub taa: bool,
    /// The camera is under a water surface.
    pub submerged: bool,
    pub sprite_frame: &'a sprites::SpriteFrame,
}

impl Renderer {
    /// Writes the flare's, the lens rain's and post chain's uniforms.
    pub(super) fn write_sun_and_post(
        &mut self,
        WriteSunAndPostInputs {
            hdr_curve,
            scene,
            camera,
            cam,
            aspect,
            light,
            to_light,
            uniform,
            post_fx,
            lens_flare,
            lens_rain,
            flare_sources_on,
            glow,
            taa,
            submerged,
            sprite_frame,
        }: WriteSunAndPostInputs<'_>,
    ) {
        // The lens flare's sources, placed with the unjittered camera, and
        // its passes' uniform; its starburst turns with the camera's
        // forward axis (Filament: the sum of the view matrix's third
        // column).
        let flare_turn = cam.view.z_axis.truncate().dot(Vec3::ONE);
        if let Some(f) = &lens_flare {
            let sources = if flare_sources_on {
                let sun = drawn_sun(scene, light, to_light, camera);
                post::flare_sources(
                    f,
                    &post::FlareCamera {
                        view: cam.view,
                        view_proj: cam.view_proj,
                        eye: camera.position,
                        forward: cam.forward,
                        focal: cam.proj.y_axis.y,
                        far: camera.far,
                    },
                    aspect,
                    // The fog's share of the sky towards the sun is not in
                    // the light; the clouds' is read off the drawn disc.
                    Some(post::FlareSun {
                        direction: sun.direction,
                        irradiance: sun.irradiance,
                        radius_degrees: sun.radius_degrees,
                        disc: sun.disc,
                    }),
                    &scene.lighting.lights,
                )
            } else {
                post::FlareSources::default()
            };
            let u = post::flare_uniform(
                f,
                &sources,
                &uniform.atmosphere,
                post::PostPasses::exposure_rows(camera.exposure),
                self.history_size(),
                camera.far,
            );
            crate::traffic::write_buffer(
                &self.queue,
                &self.post.flare.buffer,
                0,
                bytemuck::bytes_of(&u),
            );
        }
        let struck = self.lens_struck(scene, cam.forward);
        let mist = self.lens_mist(cam.forward);
        let rain = lens_rain.map(|rain| post::lens_rain::LensFrame {
            amount: rain.amount,
            mist,
            struck,
            cut: scene.frame.camera_cut,
            tick: scene.frame.tick,
            tick_rate: scene.frame.tick_rate,
            view: cam.view,
            aspect,
            frame: &self.lights.frame_buffer,
            shelter: (&self.shadows.atlas.array_view, &self.shadows.compare),
        });
        self.post
            .lens_rain
            .prepare(&self.device, &self.queue, rain.as_ref());
        // The same quality gate as the pass list: a skipped bloom must not
        // add a stale pyramid, while the authored 2D glow still can draw.
        let post_fx = crate::PostEffects {
            bloom: post_fx.bloom.filter(|_| scene.frame.quality.bloom),
            ..*post_fx
        };
        self.post.write_uniform(
            &self.queue,
            camera.exposure,
            &post_fx,
            glow,
            sprite_frame.untonemapped || self.has_plate(scene) || self.authored_environment(scene),
            taa,
            scene.frame.tick,
            self.history_size(),
            lens_flare.as_ref().map(|f| (f, flare_turn)),
            hdr_curve,
        );
        let outside = match self.air_roof(scene) {
            Some(_) => scene.look.post.exposure_meter.outside.clamp(0.0, 1.0),
            None => 0.0,
        };
        self.post.advance_exposure(
            &self.queue,
            camera.exposure,
            match scene.lighting.background() {
                Background::Color(c) => c.dot(LUMA),
                _ => 0.0,
            },
            crate::post::incident::weight(scene, submerged),
            outside,
            scene.frame.tick,
            scene.frame.tick_rate,
            scene.frame.frame_dt_s,
            (self.temporal.frame_index % 2) as usize,
            self.capturing,
        );
    }
}

/// The sun the frame draws: towards it, its disc's angular radius
/// (degrees; 0: none drawn), its irradiance and, with clouds over the
/// procedural sky, the luminance its disc is drawn with at its centre,
/// unexposed (0: not drawn through clouds). The clouds hide the disc as
/// they hide the sun, so the irradiance is the sun's above them (the light
/// undimmed by their mean cover, `Clouds::light`), and what of it they let
/// through is read off the drawn disc: what the frame shows of it over
/// `disc` (the lens flare's occlusion).
struct DrawnSun {
    direction: Vec3,
    radius_degrees: f32,
    irradiance: Vec3,
    disc: f32,
}

fn drawn_sun(
    scene: &RenderScene,
    light: &crate::DirectionalLight,
    to_light: Vec3,
    camera: &Camera,
) -> DrawnSun {
    let sky = &scene.lighting.environment.sky;
    let procedural = scene.lighting.background() == Background::Procedural;
    // The procedural sky's sun, else the light's direction with no disc.
    let (direction, radius_degrees) = if procedural {
        (sky.sun_direction, sky.sky.sun_size)
    } else {
        (to_light, 0.0)
    };
    let clouded = scene.atmosphere.clouds.filter(|_| procedural);
    let mut irradiance = light.color * light.intensity;
    let mut disc = 0.0;
    if let Some(c) = clouded {
        irradiance /= c.light().0;
        // As the sky draws its disc: its light above the air times its
        // radiance per unit of it, through the air.
        let [_, sun, bodies, ..] = sky.gpu();
        let air = &sky.sky.air;
        let up = direction.normalize_or(Vec3::Y).y;
        let through =
            air.sun_transmittance(air.altitude + camera.position.y + scene.frame.origin.y, up);
        disc = (Vec3::new(sun[0], sun[1], sun[2]) * through * bodies[0]).dot(LUMA);
    }
    DrawnSun {
        direction,
        radius_degrees,
        irradiance,
        disc,
    }
}

/// Rec. 709 luminance.
const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);
