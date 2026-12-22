//! The clouds' block of the frame uniform (`frame.clouds`, frame.wgsl
//! CLOUD_*): the layers, their kinds' numbers, their places in the field
//! under the eye and their drift with the clock, packed as the shaders read
//! them at the quality the frame draws them at.

use super::layers::Clouds;
use glam::{Vec2, Vec3};

/// The vec4s of the frame uniform's cloud block (`frame.clouds`, frame.wgsl
/// CLOUD_*).
pub(crate) const CLOUD_VEC4S: usize = 47;
/// frame.wgsl's rows (CLOUD_ON and on).
pub(super) const ROW_ON: usize = 0;
pub(super) const ROW_LOOK: usize = 1;
pub(super) const ROW_FLASH: usize = 2;
pub(super) const ROW_FIELD: usize = 3;
/// The first of the block's rows that hold the clear sky's light
/// ([`crate::atmosphere::AtmosphereGpu::new`]): overhead, then horizontal
/// towards the sun, away from it and across (frame.wgsl CLOUD_CLEAR).
pub(crate) const CLEAR_SKY_ROW: usize = 4;
/// The shadow's row (frame.wgsl CLOUD_SHADOW), written by
/// [`CloudShadow::rows`].
pub(crate) const SHADOW_ROW: usize = 8;
/// The march's row (frame.wgsl CLOUD_MARCH): x whether the baked maps hold
/// the frame's clouds ([`CloudShadow::rows`]).
pub(crate) const MARCH_ROW: usize = 9;
pub(super) const ROW_LAYERS: usize = 10;
pub(super) const ROW_LAYER: usize = 11;
pub(super) const LAYER_ROWS: usize = 15;
pub(super) const ROW_HIGH: usize = ROW_LAYER + 2 * LAYER_ROWS;
pub(super) const ROW_LIGHT: usize = ROW_HIGH + 5;
/// The samples along a view ray through a volumetric layer at
/// [`crate::RenderQuality::cloud_step_scale`] 1, and through the rain.
const CLOUD_STEPS: f32 = 48.0;
const RAIN_STEPS: f32 = 12.0;
/// How fast rain falls (m/s): its shafts slant by the layer's wind over it.
const RAIN_FALL: f32 = 7.0;
/// The key's samples from a point of cloud at
/// [`crate::RenderQuality::cloud_step_scale`] 1 (clouds_light.wgsl
/// `cloud_key_depth`), the first's length and their reach, of the scale:
/// some 25 m and 1.5 km at the default scale, the billows' size and a
/// cumulus' height.
const LIGHT_SAMPLES: f32 = 5.0;
const LIGHT_FIRST: f32 = 1.0 / 360.0;
const LIGHT_REACH: f32 = 1.0 / 6.0;

/// What [`crate::RenderQuality`] lets the clouds cost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CloudQuality {
    /// The samples along a ray through a layer, times [`CLOUD_STEPS`], and
    /// along the key from each, times [`LIGHT_SAMPLES`].
    pub step_scale: f32,
    /// How many volumetric layers are marched (1 or 2).
    pub layers: u32,
    /// The fine work: the detail in the light's near samples, the low
    /// sun's samples, the map between texels near the eye, the cirrus'
    /// finest fibres.
    pub detail: bool,
}

impl CloudQuality {
    pub(crate) fn of(q: &crate::RenderQuality) -> CloudQuality {
        CloudQuality {
            step_scale: q.cloud_step_scale,
            layers: q.cloud_layers,
            detail: q.cloud_detail,
        }
    }
}

/// The layers drawn at `quality`: low, middle, high. Below two volumetric
/// layers the low one is kept, else the middle one.
pub(super) fn drawn(clouds: &Clouds, quality: CloudQuality) -> [bool; 3] {
    let low = clouds.low.drawn();
    let middle = clouds.middle.drawn() && (quality.layers >= 2 || !low);
    [
        low && quality.layers >= 1,
        middle && quality.layers >= 1,
        clouds.high.drawn(),
    ]
}

/// The key's samples (frame.wgsl CLOUD_LIGHT) at `step_scale` of a field of
/// `scale`: how many, the first's length, each one's growth over the last,
/// so that together they reach [`LIGHT_REACH`] of the scale.
fn light_samples(step_scale: f32, scale: f32) -> [f32; 4] {
    light_samples_of((LIGHT_SAMPLES * step_scale).round().clamp(2.0, 6.0), scale)
}

/// [`light_samples`] for `n` of them.
fn light_samples_of(n: f32, scale: f32) -> [f32; 4] {
    let first = LIGHT_FIRST * scale;
    let reach = LIGHT_REACH * scale;
    // The growth g whose n lengths (1 + g + ... + g^(n-1)) first reach it.
    let (mut lo, mut hi) = (1.0f32, 64.0f32);
    for _ in 0..40 {
        let g = 0.5 * (lo + hi);
        if (g.powf(n) - 1.0) / (g - 1.0) * first < reach {
            lo = g;
        } else {
            hi = g;
        }
    }
    [n, first, 0.5 * (lo + hi), reach]
}

/// A horizontal wind's heading, unit (zero without one).
pub(super) fn heading(wind: Vec2) -> Vec2 {
    if wind.length_squared() > 1e-6 {
        wind.normalize()
    } else {
        Vec2::ZERO
    }
}

/// How far the wind has carried each layer (low, middle, high): the
/// distance travelled, not today's wind times the whole session, which
/// tore the sky over the land when a change of weather raised the wind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CloudDrift {
    seconds: f64,
    metres: [glam::DVec2; 3],
}

impl CloudDrift {
    /// `clouds` at `seconds` of the clock, blown on from `previous` (none,
    /// or a later one: blown by their wind since the clock began).
    pub(crate) fn at(clouds: &Clouds, seconds: f64, previous: Option<Self>) -> Self {
        let from = previous
            .filter(|p| p.seconds <= seconds)
            .unwrap_or(CloudDrift {
                seconds: 0.0,
                metres: [glam::DVec2::ZERO; 3],
            });
        let winds = [clouds.low.wind, clouds.middle.wind, clouds.high.wind];
        CloudDrift {
            seconds,
            metres: std::array::from_fn(|i| {
                from.metres[i] + winds[i].as_dvec2() * (seconds - from.seconds)
            }),
        }
    }

    /// The scene's clouds' ([`CloudDrift::at`]); without any, where the last
    /// ones were left.
    pub(crate) fn drawn(scene: &crate::RenderScene, previous: Option<Self>) -> Option<Self> {
        let clouds = scene.atmosphere.clouds.as_ref();
        clouds.map_or(previous, |c| {
            Some(Self::at(c, scene.frame.render_time_s(), previous))
        })
    }

    /// How far each layer went since `earlier`, in metres.
    pub(super) fn since(&self, earlier: &Self) -> [Vec2; 3] {
        std::array::from_fn(|i| (self.metres[i] - earlier.metres[i]).as_vec2())
    }
}

impl Clouds {
    /// The clouds' life phase at `seconds` of the clock (0 to 1; 0 when
    /// they never change).
    pub(crate) fn phase(&self, seconds: f64) -> f64 {
        if self.lifetime > 0.0 {
            (seconds / f64::from(self.lifetime)).rem_euclid(1.0)
        } else {
            0.0
        }
    }

    /// The scale, kept within what the fields hold.
    fn scale(&self) -> f32 {
        self.scale.clamp(500.0, 200_000.0)
    }

    /// Each layer's (low, middle, high) offset by its `drift`, wrapped
    /// at the field's period, and the salt that puts it at a place of its
    /// own in the field: what is added to a world point's xz for its point
    /// of the layer's field.
    fn drifts(&self, drift: Option<&CloudDrift>) -> [glam::DVec2; 3] {
        let period = f64::from(self.scale()) * 4.0;
        let salts = [(0.0, 0.0), (0.37, 0.61), (0.13, 0.79)];
        std::array::from_fn(|i| {
            let gone = drift.map_or(glam::DVec2::ZERO, |d| d.metres[i]);
            let s = glam::DVec2::new(salts[i].0, salts[i].1) * period;
            (s - gone).rem_euclid(glam::DVec2::splat(period))
        })
    }

    /// The frame uniform's block (frame.wgsl CLOUD_*) at `seconds` of the
    /// clock, the wind having carried them `drift`, the planet of `radius` metres, the eye at `eye` (its x and z
    /// in the world: the clouds stand over the world, not over the eye),
    /// drawn at `quality`. The clear sky's rows are left for
    /// [`crate::atmosphere::AtmosphereGpu::new`] and the shadow's for
    /// [`CloudShadow::rows`]. Every place wraps at the field's period, so
    /// f32 keeps its precision however long the clock runs and however
    /// far the eye goes.
    pub(crate) fn gpu(
        &self,
        seconds: f64,
        drift: Option<&CloudDrift>,
        radius: f32,
        eye: glam::DVec2,
        quality: CloudQuality,
    ) -> [[f32; 4]; CLOUD_VEC4S] {
        let mut b = [[0.0f32; 4]; CLOUD_VEC4S];
        let scale = self.scale();
        let period = f64::from(scale) * 4.0;
        // The runtime dims the scene's sun and sky light under this cover;
        // the clouds undo both: they are lit above their cover.
        let light = self.light();
        let on = drawn(self, quality);
        b[ROW_ON] = [1.0, radius, light.0, light.1];
        b[ROW_LOOK] = self
            .color
            .max(Vec3::ZERO)
            .extend(self.detail.clamp(0.0, 1.0))
            .to_array();
        b[ROW_FLASH] = self.flash.to_array();
        b[ROW_FIELD] = [
            scale,
            0.0,
            self.phase(seconds) as f32,
            f32::from(u8::from(self.lifetime > 0.0)),
        ];
        let steps = (CLOUD_STEPS * quality.step_scale).clamp(8.0, 256.0).round();
        let rain_steps = (RAIN_STEPS * quality.step_scale).clamp(6.0, 32.0).round();
        let lowest: f32 = if on[0] {
            0.0
        } else if on[1] {
            1.0
        } else {
            -1.0
        };
        let rain = [self.low.rain, self.middle.rain][lowest.max(0.0) as usize];
        b[MARCH_ROW] = [
            0.0,
            steps,
            f32::from(u8::from(quality.detail)),
            if lowest >= 0.0 && rain > 0.0 {
                rain_steps
            } else {
                0.0
            },
        ];
        b[ROW_LAYERS] = [
            f32::from(u8::from(on[0])),
            f32::from(u8::from(on[1])),
            f32::from(u8::from(on[2])),
            lowest,
        ];
        let drifts = self.drifts(drift);
        let place = |drift: glam::DVec2| {
            let p = (eye + drift).rem_euclid(glam::DVec2::splat(period));
            [p.x as f32, p.y as f32, drift.x as f32, drift.y as f32]
        };
        // The middle layer stands over the low one's tallest tops.
        let low_top = self.low.base + self.low.height();
        for (i, layer) in [self.low, self.middle].iter().enumerate() {
            let at = ROW_LAYER + i * LAYER_ROWS;
            let base = if i == 1 && on[0] {
                layer.base.max(low_top)
            } else {
                layer.base
            };
            let wind = heading(layer.wind);
            let fall = (layer.wind / RAIN_FALL).clamp_length_max(1.5);
            // Whole waves across the wind to the field's period: crests some
            // 720 m apart at the default scale; in still air across x (a
            // sheet's waves stand in still air as well).
            let along = if wind == Vec2::ZERO { Vec2::X } else { wind };
            let waves = (along * 50.0).round();
            b[at] = [
                layer.coverage.clamp(0.0, 1.0),
                layer.density.max(0.0),
                base,
                layer.thickness.max(0.0),
            ];
            b[at + 1] = place(drifts[i]);
            b[at + 2] = [
                wind.x * layer.shear.max(0.0),
                wind.y * layer.shear.max(0.0),
                layer.second(),
                layer.rain.clamp(0.0, 1.0),
            ];
            b[at + 3] = [base + layer.height(), fall.x, fall.y, layer.through()];
            b[at + 4] = [waves.x, waves.y, 0.0, 0.0];
            b[at + 5..at + 10].copy_from_slice(&layer.form.rows());
            b[at + 10..at + 15].copy_from_slice(&layer.mix_form.rows());
        }
        let high = &self.high;
        let top = [
            (on[0], low_top),
            (on[1], self.middle.base + self.middle.height()),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .fold(0.0f32, |t, (_, top)| t.max(*top));
        // Its fibres run along the wind, turned by a whole-number vector of
        // some three so the sheet repeats with the field (clouds_cirrus.wgsl
        // `cirrus_at`; longer, its fibres' bundles were short dashes).
        let turn = (heading(high.wind) * 3.0).round();
        let turn = if turn == Vec2::ZERO {
            Vec2::new(3.0, 0.0)
        } else {
            turn
        };
        let opacity = high.opacity.clamp(0.0, 0.98);
        b[ROW_HIGH] = [
            high.coverage.clamp(0.0, 1.0),
            -(1.0 - opacity).ln(),
            high.altitude.max(top + 500.0),
            if high.mix_form == high.form {
                0.0
            } else {
                high.mix.clamp(0.0, 1.0)
            },
        ];
        b[ROW_HIGH + 1] = place(drifts[2]);
        b[ROW_HIGH + 2] = [turn.x, turn.y, 0.0, 0.0];
        b[ROW_HIGH + 3] = high.form.row();
        b[ROW_HIGH + 4] = high.mix_form.row();
        b[ROW_LIGHT] = light_samples(quality.step_scale, scale);
        b
    }
}

/// Whether the clouds of `to` stand further from those of `from` than `far`:
/// the light under them or the sky a layer covers, or a flash in them that
/// has changed at all.
pub(crate) fn leapt(
    from: &[[f32; 4]; CLOUD_VEC4S],
    to: &[[f32; 4]; CLOUD_VEC4S],
    far: f32,
) -> bool {
    let apart = |row: usize, k: usize| (from[row][k] - to[row][k]).abs() > far;
    let covers = [ROW_LAYER, ROW_LAYER + LAYER_ROWS, ROW_HIGH];
    from[ROW_FLASH] != to[ROW_FLASH]
        || from[ROW_LAYERS] != to[ROW_LAYERS]
        || apart(ROW_ON, 2)
        || apart(ROW_ON, 3)
        || covers.iter().any(|&row| apart(row, 0))
}

/// The block with what moves with the clock and the eye left out (the
/// layers' places and drifts, their life): the live sky's capture keys its
/// refresh by the rest (media/sky_capture.rs).
pub(crate) fn still(block: &mut [[f32; 4]; CLOUD_VEC4S]) {
    for at in [ROW_LAYER + 1, ROW_LAYER + LAYER_ROWS + 1, ROW_HIGH + 1] {
        block[at] = [0.0; 4];
    }
    block[ROW_FIELD][2] = 0.0;
}

/// A frame uniform's cloud block as the live sky's capture marches it
/// (media/sky_capture.rs): half the samples along a ray, through the rain
/// and towards the key, and none of the fine work. Its faces are 128
/// texels across and filtered into the image-based light; marched as the
/// frame is, the capture of a stormy sky, which the moving clouds keep
/// refreshing, cost as much again as the frame's own clouds.
pub(crate) fn for_capture(block: &mut [[f32; 4]; CLOUD_VEC4S]) {
    if !on(block) {
        return;
    }
    let march = &mut block[MARCH_ROW];
    march[1] = (march[1] * 0.5).round().max(8.0);
    march[2] = 0.0;
    if march[3] > 0.0 {
        march[3] = (march[3] * 0.5).round().max(6.0);
    }
    let n = (block[ROW_LIGHT][0] * 0.5).round().max(2.0);
    block[ROW_LIGHT] = light_samples_of(n, block[ROW_FIELD][0]);
}

/// Whether a frame uniform's cloud block draws clouds.
pub(crate) fn on(block: &[[f32; 4]; CLOUD_VEC4S]) -> bool {
    block[ROW_ON][0] > 0.5
}

/// Marks the block's clouds as captured into the image-based light by the
/// live sky (frame.wgsl CLOUD_FIELD.y): the sea's foam takes that light.
pub(crate) fn set_captured(block: &mut [[f32; 4]; CLOUD_VEC4S], live: bool) {
    block[ROW_FIELD][1] = f32::from(u8::from(live));
}

/// Shifts the eye's place in a `frame.clouds` block by `delta_xz` (metres
/// from the main camera's eye) in every layer's field, so secondary views,
/// reflection probes and planar reflections draw the clouds over their own
/// place in the world rather than the main camera's.
pub(crate) fn shift_viewer_xz(clouds: &mut [[f32; 4]; CLOUD_VEC4S], delta_xz: glam::DVec2) {
    if !on(clouds) {
        return;
    }
    let period = f64::from(clouds[ROW_FIELD][0]) * 4.0;
    for at in [ROW_LAYER + 1, ROW_LAYER + LAYER_ROWS + 1, ROW_HIGH + 1] {
        clouds[at][0] = (f64::from(clouds[at][0]) + delta_xz.x).rem_euclid(period) as f32;
        clouds[at][1] = (f64::from(clouds[at][1]) + delta_xz.y).rem_euclid(period) as f32;
    }
}

#[test]
fn a_rising_wind_carries_the_clouds_on_from_where_they_are() {
    let blown = |speed: f32| {
        let mut clouds = Clouds::default();
        clouds.low.wind = Vec2::new(speed, 0.0);
        clouds
    };
    let calm = CloudDrift::at(&blown(4.0), 3600.0, None);
    let gale = CloudDrift::at(&blown(30.0), 3601.0, Some(calm));
    assert_eq!(gale.since(&calm)[0], Vec2::new(30.0, 0.0));
}
