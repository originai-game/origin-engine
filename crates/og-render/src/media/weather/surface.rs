//! Weather on the lit surfaces: wetness, puddles, snow and dust.

use glam::Vec3;

/// Weather on the lit surfaces (`shaders/weather_surface.wgsl`): how wet
/// they are, how much standing water lies on level ground and how much
/// snow covers what faces up. The runtime takes these from og.Weather's
/// state, simulated in the tick; the renderer only draws them. Every lit
/// surface takes them (standard, physical and terrain materials), placed
/// by its world position and geometric normal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceWeather {
    /// 0 dry to 1 soaked: porous surfaces darken, all of them gain a sheen.
    pub wetness: f32,
    /// 0 none to 1: how far puddles spread over level ground.
    pub puddles: f32,
    /// 0 none to 1: snow from the flattest faces (a dusting) to steep ones.
    pub snow: f32,
    /// How hard it is raining now, which ripples the puddles (0: still).
    pub rain: f32,
    /// Linear snow colour.
    pub snow_color: Vec3,
    /// The size of the puddles' pattern, in metres.
    pub puddle_size: f32,
    /// Which way the rain or snow falls (normalised; straight down by
    /// default): the shelter map looks along it, so a wind that slants the
    /// rain wets under the lee of an eave less than under its windward side.
    pub fall: Vec3,
    /// Side of the detailed weather occlusion map in metres. The outer
    /// map is four times as wide. Zero disables both.
    pub shelter: f32,
    /// 0 none to 1: dust and sand settled on what faces up, filling the
    /// low parts first (a dust storm leaves it, rain washes it off).
    pub dust: f32,
    /// Linear colour of the settled dust.
    pub dust_color: Vec3,
    /// The depth of lying snow, in metres: a terrain's surface is lifted
    /// by it where the snow covers it (drawn only).
    pub snow_depth: f32,
}

impl Default for SurfaceWeather {
    fn default() -> Self {
        SurfaceWeather {
            wetness: 0.0,
            puddles: 0.0,
            snow: 0.0,
            rain: 0.0,
            snow_color: Vec3::new(0.9, 0.93, 0.97),
            puddle_size: 3.0,
            fall: Vec3::NEG_Y,
            shelter: 64.0,
            dust: 0.0,
            dust_color: Vec3::new(0.62, 0.5, 0.36),
            snow_depth: 0.0,
        }
    }
}

impl SurfaceWeather {
    /// These surfaces under the weather `look`: how hard it rains on them
    /// now and which way shelter is looked for
    /// ([`og_env::weather::shelter_fall`]). What lies
    /// on them (wetness, puddles, snow, dust) stays: it is the state the
    /// weather left, not the weather.
    pub fn under(self, look: &crate::WeatherLook) -> SurfaceWeather {
        SurfaceWeather {
            rain: look.rain,
            fall: og_env::weather::shelter_fall(look.fall),
            ..self
        }
    }

    /// Whether no rain or snow lies on them or falls: dust may.
    pub(crate) fn dry(&self) -> bool {
        self.wetness.max(self.puddles).max(self.snow).max(self.rain) <= 0.0
    }

    /// The frame uniform's rows (`frame.weather`, `frame.weather_look`,
    /// `frame.weather_dust`, `frame.weather_depth`).
    pub(crate) fn gpu(&self) -> [[f32; 4]; 4] {
        // (The shelter map's rows are the renderer's: its view and the
        // cascade array's layer it lies in, `AtmosphereGpu::shelter`.)
        [
            [
                self.wetness.clamp(0.0, 1.0),
                self.puddles.clamp(0.0, 1.0),
                self.snow.clamp(0.0, 1.0),
                self.rain.clamp(0.0, 2.0),
            ],
            self.snow_color
                .max(Vec3::ZERO)
                .extend(self.puddle_size.max(0.05))
                .to_array(),
            self.dust_color
                .max(Vec3::ZERO)
                .extend(self.dust.clamp(0.0, 1.0))
                .to_array(),
            [self.snow_depth.clamp(0.0, 4.0), 0.0, 0.0, 0.0],
        ]
    }
}
