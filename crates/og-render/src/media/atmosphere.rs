//! Atmosphere (the E5 round): fog, a procedural sky with a chosen look, and
//! the frame-uniform block both read. Everything is off by default: a scene
//! without fog and with the built-in sky draws exactly the frame it drew
//! before (the shaders branch on a flag and return their input).
//!
//! - [`Fog`]: one scattering medium, lit, whatever draws it: distance fog
//!   measured from the camera (exponential density past `start` and, when
//!   `end > start`, a linear ramp from `start` to full fog at `end`, the
//!   two multiplied together) and exponential height fog (dense below
//!   `height`, thinning by `falloff` per metre above it), capped at
//!   `max_opacity`; `color` is its scattering albedo. Where the quality
//!   draws volumetric fog (volumetric.rs) the volume lights it by the sun
//!   through its shadows, the local lights and the sky; elsewhere, and on
//!   blended surfaces, particles and the sky, media.wgsl `media_between` lights
//!   it in closed form by the same sun (its Henyey-Greenstein phase of
//!   `anisotropy`) under cloud shadow and the environment light. Unlit fog does not
//!   glow: at night it is as dark as the night's light leaves it. The
//!   overlay is not fogged.
//! - [`AtmosphereGpu`]: the frame uniform's block of the fog, the sky
//!   ([`crate::ProceduralSky`]: its sun, moon and air), the clouds, the
//!   aurora and the weather on the lit surfaces, and the clock.

use glam::Vec3;

/// Fog over the scene. See the module documentation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    /// The medium's scattering albedo per colour (linear): the share of
    /// the light it takes that it sends on (0.9: water droplets; below: a
    /// smoke that also absorbs).
    pub color: Vec3,
    /// Exponential distance fog density per metre (0: none).
    pub density: f32,
    /// Where distance fog starts, in metres from the camera.
    pub start: f32,
    /// With `end > start`, a linear ramp from `start` to `end` as well.
    pub end: f32,
    /// Height fog density at and below `height` (0: none).
    pub height_density: f32,
    /// The world height below which the height fog is densest.
    pub height: f32,
    /// How fast height fog thins above `height`, per metre.
    pub falloff: f32,
    /// The most the fog hides (1: completely at distance).
    pub max_opacity: f32,
    /// How much of the fog covers the sky (0: the sky stays clear). What
    /// the sky draws under the horizon stands for land and takes all of it.
    pub sky: f32,
    /// Which way it scatters (Henyey-Greenstein g): 0 evenly, towards 1
    /// forward (bright looking into the light).
    pub anisotropy: f32,
    /// How unevenly it lies, where the volume draws it (volumetric.rs): the
    /// patches of each fog it is made of, for its share of the medium. What
    /// no share takes lies evenly.
    pub patches: [FogPatches; FOG_KINDS],
}

/// The fogs with patches of their own one medium holds: the declared one's
/// and those of the two weathers drawn.
pub const FOG_KINDS: usize = 3;

/// How unevenly a fog lies: patches of denser and thinner air about its
/// density's mean, carried by the wind (og.Wind's drift, and the simulated
/// field's gusts, eddies and motors: `fields/wind_field.rs`).
///
/// A fog keeps its patches' shape while it comes and goes, and mixes with
/// another's by share alone: their noise is read hours of wind away, where
/// the smallest change of size would send every patch flying.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogPatches {
    /// Whose they are (0: og.Fog's, else a weather's form): what tells the
    /// renderer they are last frame's.
    pub id: u32,
    /// The share of the medium that lies in them (0..1).
    pub share: f32,
    /// 0 an even fog; 1 banks several times as dense as the clear air
    /// between them.
    pub amount: f32,
    /// How large they are (m).
    pub size: f32,
    /// How far they lean along the ground (x, z) per metre up: rain's and
    /// snow's by the slant they fall at.
    pub lean: glam::Vec2,
    /// How much taller than wide: under 1 flat banks, over 1 a shower's
    /// curtains.
    pub tall: f32,
    /// Whether it is dust or sand the wind blows along, which walls and a
    /// roof together keep out (weather/shelter.rs).
    pub blown: bool,
}

impl Default for FogPatches {
    fn default() -> Self {
        FogPatches {
            id: 0,
            share: 1.0,
            amount: 0.0,
            size: 40.0,
            lean: glam::Vec2::ZERO,
            tall: 0.4,
            blown: false,
        }
    }
}

impl FogPatches {
    /// Even air: no patches in no share of it.
    pub const NONE: FogPatches = FogPatches {
        id: 0,
        share: 0.0,
        amount: 0.0,
        size: 40.0,
        lean: glam::Vec2::ZERO,
        tall: 0.4,
        blown: false,
    };

    /// Whether any of the medium lies unevenly in them.
    pub fn shows(&self) -> bool {
        self.share > 0.0 && (self.amount > 0.0 || self.blown)
    }
}

impl Default for Fog {
    fn default() -> Self {
        Fog {
            color: Vec3::new(0.9, 0.92, 0.95),
            density: 0.02,
            start: 0.0,
            end: 0.0,
            height_density: 0.0,
            height: 0.0,
            falloff: 0.5,
            max_opacity: 1.0,
            sky: 1.0,
            anisotropy: 0.6,
            patches: [FogPatches::NONE; FOG_KINDS],
        }
    }
}

impl Fog {
    /// The visibility distance's extinction: per metre, the density at
    /// which a dark object `metres` away keeps 5% of its contrast (the
    /// meteorological visibility, Koschmieder: 3 / V).
    pub fn per_metre(metres: f32) -> f32 {
        3.0 / metres.max(1e-3)
    }

    /// This fog and `other` as one medium: their extinctions add (distance
    /// and height), and its albedo, phase, shape and cover are each's by
    /// its share of the extinction.
    pub fn and(self, other: &Fog) -> Fog {
        let (wa, wb) = (
            self.density + self.height_density,
            other.density + other.height_density,
        );
        let t = if wa + wb > 0.0 { wb / (wa + wb) } else { 0.5 };
        let mix = |x: f32, y: f32| x + (y - x) * t;
        // Each keeps its own; past the most a medium holds, the thinnest go.
        let mut patches: Vec<_> = (self.patches.iter().map(|p| (p, 1.0 - t)))
            .chain(other.patches.iter().map(|p| (p, t)))
            .map(|(p, share)| FogPatches {
                share: p.share * share,
                ..*p
            })
            .collect();
        patches.sort_by(|a, b| (b.share * b.amount).total_cmp(&(a.share * a.amount)));
        Fog {
            color: self.color.lerp(other.color, t),
            density: self.density + other.density,
            start: mix(self.start, other.start),
            end: mix(self.end, other.end),
            height_density: self.height_density + other.height_density,
            height: mix(self.height, other.height),
            falloff: mix(self.falloff, other.falloff),
            max_opacity: self.max_opacity.max(other.max_opacity),
            sky: mix(self.sky, other.sky),
            anisotropy: mix(self.anisotropy, other.anisotropy),
            patches: std::array::from_fn(|i| patches[i]),
        }
    }
}

/// The frame uniform's atmosphere block (`frame.wgsl`): fog, the sky the
/// sky pass draws per pixel, the clock.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct AtmosphereGpu {
    /// rgb: colour, w: 1 when fog is on, 2 under water (the water's
    /// `Underwater::fog`).
    pub fog_color: [f32; 4],
    /// x: density, y: start, z: end, w: max opacity.
    pub fog_distance: [f32; 4],
    /// x: height, y: falloff, z: height density, w: sky amount.
    pub fog_height: [f32; 4],
    /// x: the phase's g (Henyey-Greenstein); under water the water's
    /// (`Underwater::fog`).
    pub fog_sun: [f32; 4],
    /// The sky ([`crate::ProceduralSky::gpu`]; zero: none drawn): towards
    /// the sun (w 1: the sky pass draws it), the sun's light above the air
    /// (w: the disc's angular radius), then x the sun disc's radiance per
    /// unit of its light, y the moon's light above the air per unit of its
    /// disc's radiance, w the stars; towards the moon (w: its angular
    /// radius, 0 none), the moon disc's radiance (w: its phase).
    pub sky: [[f32; 4]; crate::sky_model::SKY_VEC4S],
    /// x: seconds (tick / rate), y: the tick, z: ticks per second.
    pub time: [f32; 4],
    /// The sky's air (`PhysicalAtmosphere::gpu`; zero: no sky drawn), read
    /// by `sky_scatter.wgsl` as `frame.sky_scatter`.
    pub scatter: [[f32; 4]; crate::sky_physical::SCATTER_VEC4S],
    /// The clouds' block (`Clouds::gpu`; zero: none), `frame.clouds`.
    pub clouds: [[f32; 4]; crate::clouds::CLOUD_VEC4S],
    /// The aurora's block (`Aurora::gpu`; zero: none), `frame.aurora`.
    pub aurora: [[f32; 4]; crate::aurora::AURORA_VEC4S],
    /// Weather on the lit surfaces (`SurfaceWeather::gpu`; its amounts zero: dry).
    pub weather: [[f32; 4]; 4],
    /// The weather occlusion map (`weather::shelter_view`): its view
    /// projection, then x: its layer of the cascade array plus one (0: no
    /// map; the layer is always the array's last, so cascades or cached
    /// layers added in front of it move it, never a constant), y: the drip
    /// line's soft edge in texels, z: the map's side in texels, w: the
    /// depth bias; then how the views the rain sways to lean from it
    /// (`weather::sway`; zero: none). Written by the renderer after `new`.
    pub shelter: [[f32; 4]; 6],
}

impl AtmosphereGpu {
    /// The block's fog: `f`, the medium its shaders light in closed form
    /// (media.wgsl `media_between`).
    pub(crate) fn fog(&mut self, f: &Fog) {
        self.fog_color = f.color.max(Vec3::ZERO).extend(1.0).to_array();
        self.fog_distance = [
            f.density.max(0.0),
            f.start.max(0.0),
            f.end.max(0.0),
            f.max_opacity.clamp(0.0, 1.0),
        ];
        self.fog_height = [
            f.height,
            f.falloff.max(1e-4),
            f.height_density.max(0.0),
            f.sky.clamp(0.0, 1.0),
        ];
        self.fog_sun = [f.anisotropy.clamp(-0.95, 0.95), 0.0, 0.0, 0.0];
    }

    /// `sky`: the sky drawn behind the scene (`None`: a map or a colour).
    /// `clouds`: with whether the live sky captures them
    /// (RenderScene::sky_captured) and the quality they are drawn at.
    /// `drift`: how far the wind has carried them.
    /// `worn`: whether something carries its own weather.
    /// `shade`: `SceneAtmosphere::shade`.
    /// `eye`: the camera's x and z in the world, which the clouds stand over.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        fog: Option<&Fog>,
        sky: Option<&crate::ProceduralSky>,
        clouds: Option<(&crate::Clouds, bool, &crate::RenderQuality)>,
        drift: Option<&crate::clouds::CloudDrift>,
        aurora: Option<&crate::Aurora>,
        (weather, worn): (Option<&crate::SurfaceWeather>, bool),
        shade: glam::Vec2,
        tick: u64,
        rate: f32,
        render_time_s: f64,
        eye: glam::DVec2,
    ) -> AtmosphereGpu {
        let mut a: AtmosphereGpu = bytemuck::Zeroable::zeroed();
        if let Some(f) = fog {
            a.fog(f);
        }
        if let Some(p) = sky {
            a.sky = p.gpu();
            a.scatter = p.sky.air.gpu();
        }
        let rate = if rate > 0.0 { rate } else { 60.0 };
        // (Under a dry sky too the snow and dust have a colour: a thing may
        // carry its own, `SceneObjects::worn`.)
        a.weather = weather.copied().unwrap_or_default().gpu();
        a.weather[3][1] = f32::from(worn);
        [a.weather[3][2], a.weather[3][3]] = shade.to_array();
        let air = sky.map_or(crate::PhysicalAtmosphere::EARTH, |p| p.sky.air);
        let radius = air.planet_radius.clamp(10.0, 1.0e5) * 1000.0;
        if let Some((c, live, quality)) = clouds {
            // Cloud heights and noise remain world-relative. The shell's
            // reference radius is world y 0, not sea level; carry that
            // offset too for sunlight and the true ground intersection.
            let altitude = air.altitude.max(0.0);
            a.clouds = c.gpu(
                render_time_s,
                drift,
                radius + altitude,
                eye,
                crate::clouds::CloudQuality::of(quality),
            );
            if let Some(p) = sky {
                // The clouds' ambient is the clear sky's, never the image-based
                // light's: the live sky captures the clouds into it, and lit by
                // their own capture they converged several times too dark (an
                // overcast noon drawn as night).
                let row = crate::clouds::CLEAR_SKY_ROW;
                let (sky_four, under) = crate::sky_clear::clear_sky_light_cached(p);
                for (i, e) in sky_four.iter().enumerate() {
                    a.clouds[row + i] = e.extend(0.0).to_array();
                }
                // What lies under the horizon, in the w of the three
                // horizontal rows (sky_look.wgsl `low_sky_light`).
                for (i, e) in under.to_array().iter().enumerate() {
                    a.clouds[row + 1 + i][3] = *e;
                }
                // A live sky holds the deck in the image-based light, which the
                // scene then leaves undimmed (RenderScene::sky_captured). The
                // water's foam takes that captured light, not the analytical
                // deck over it (water_surface.wgsl `foam_light`).
                crate::clouds::set_captured(&mut a.clouds, live);
            }
            // After the clear sky's rows, whose w it shares (clouds.rs `gpu`).
            a.clouds[crate::clouds::CLEAR_SKY_ROW][3] = altitude;
        } else if let Some(p) = sky {
            // The capture's lower hemisphere also takes the current zenith
            // irradiance when there is no cloud block to populate it.
            a.clouds[crate::clouds::CLEAR_SKY_ROW][..3]
                .copy_from_slice(&crate::sky_clear::clear_sky_light_cached(p).0[0].to_array());
        }
        if sky.is_some()
            && let Some(au) = aurora
        {
            a.aurora = au.gpu(radius * 0.001);
        }
        // Seconds wrap every 3600 s (exact integer period matching
        // WIND_TIME_PERIOD) in f64 so f32 keeps sub-millisecond precision
        // without fractional phase jumps on periodic effects.
        let seconds = render_time_s.rem_euclid(3600.0) as f32;
        a.time = [seconds, tick as f32, rate, 0.0];
        a
    }
}
