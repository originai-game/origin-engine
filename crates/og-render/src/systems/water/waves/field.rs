//! A wave field: one spectrum's cascades in one mipped texture array
//! (`water_waves` in the shaders: three rgba16float layers a cascade, see
//! water_fft.wgsl), kept while a body in view uses it and remade when its
//! spectrum changes: a sea's ([`FieldKey::Sea`], its state) or the inland
//! field every lake and river shares ([`FieldKey::Inland`], the wind's).

use super::fft::{FftField, FftPasses};
use super::fft_cpu;
use super::spectrum::{self, FieldSpectrum};
use crate::systems::water::foam::TEXELS;
use og_env::ocean::{Ocean, SeaSpectrum, SeaState};

/// The inland field's fetch (m): a lake's or a river's stretch of open
/// water, short whatever the wind.
const INLAND_FETCH: f32 = 300.0;
/// The least wind the inland field is raised by (m/s): still water still
/// ripples.
const INLAND_CALM: f32 = 1.0;
/// The inland wind's speed (m/s) and heading (turns) are held to these
/// steps, so a wind that wanders a little keeps its field.
const INLAND_SPEED_STEP: f32 = 0.25;
const INLAND_HEADING_STEPS: f32 = 64.0;

/// What a field is the spectrum of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum FieldKey {
    /// A sea's: its waves shorter than its Gerstner waves.
    Sea(SeaState),
    /// The lakes' and rivers': all of a short fetch's waves at the wind's
    /// speed (in steps of [`INLAND_SPEED_STEP`]) and heading (in
    /// [`INLAND_HEADING_STEPS`] a turn).
    Inland { speed: u32, heading: u32 },
}

impl FieldKey {
    /// The inland field's key for `wind` (`None`: still air).
    pub fn inland(wind: Option<&crate::Wind>) -> FieldKey {
        let (speed, dir) = wind.map_or((0.0, glam::Vec2::X), |w| {
            (
                w.speed,
                glam::Vec2::new(w.direction.x, w.direction.z)
                    .try_normalize()
                    .unwrap_or(glam::Vec2::X),
            )
        });
        let turn = dir.y.atan2(dir.x) / std::f32::consts::TAU;
        FieldKey::Inland {
            speed: (speed.max(INLAND_CALM) / INLAND_SPEED_STEP).round() as u32,
            heading: (turn * INLAND_HEADING_STEPS)
                .round()
                .rem_euclid(INLAND_HEADING_STEPS) as u32,
        }
    }

    /// The sea state the field's spectrum is.
    pub fn state(&self) -> SeaState {
        match *self {
            FieldKey::Sea(state) => state,
            FieldKey::Inland { speed, heading } => {
                let angle = heading as f32 / INLAND_HEADING_STEPS * std::f32::consts::TAU;
                SeaState {
                    wind: glam::Vec2::new(angle.cos(), angle.sin())
                        * (speed as f32 * INLAND_SPEED_STEP),
                    fetch: INLAND_FETCH,
                    swell: None,
                    choppiness: 0.6,
                }
            }
        }
    }
}

/// How a field's cascades are made each frame.
enum Drive {
    /// Transformed on the GPU.
    Gpu(FftField),
    /// Transformed on the CPU from its spectrum and uploaded.
    Cpu(FieldSpectrum),
}

/// One field. See the module documentation.
pub(super) struct Field {
    pub key: FieldKey,
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    /// Per cascade: its tile (m), its band's middle wavenumber (rad/m) and
    /// the mean square slope it holds.
    pub cascades: Vec<(f64, f64, f64)>,
    /// The variance of the Jacobian they give a surface read over each of the
    /// foam field's texels ([`TEXELS`]).
    pub held: [f64; TEXELS.len()],
    /// The texels across a cascade.
    pub texels: u32,
    /// The horizontal displacement's scale.
    pub lambda: f64,
    /// The spectrum it was made from.
    pub sea: SeaSpectrum,
    drive: Drive,
    /// The waves' phase (0 to 1 of the fold) it last holds.
    phase: Option<f64>,
    /// Whether the GPU transform is to be recorded this frame.
    pub pending: bool,
    /// The frame it was last used in.
    pub used: u64,
}

impl Field {
    /// The field of `key` in `count` cascades of `texels` across, on the
    /// GPU with `passes`, else on the CPU.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: FieldKey,
        texels: u32,
        count: u32,
        passes: Option<&FftPasses>,
    ) -> Field {
        let state = key.state();
        let sea = SeaSpectrum::of(&state);
        let (cut, longest) = match key {
            FieldKey::Sea(_) => {
                let cut = sea.cut_length();
                (std::f64::consts::TAU / f64::from(cut), f64::from(cut))
            }
            FieldKey::Inland { .. } => (
                0.0,
                f64::from(sea.wind.map_or(1.0, |w| 1.6 * w.peak_length())),
            ),
        };
        let own = match key {
            FieldKey::Sea(_) => {
                Ocean::of(&state).map_or(0.0, |o| super::block::gerstner_moments(&o).0)
            }
            FieldKey::Inland { .. } => 0.0,
        };
        let spectrum = spectrum::build(
            &sea,
            cut,
            longest,
            spectrum::lambda(state.choppiness, sea.wind_speed),
            texels,
            count,
            f64::from(og_env::ocean::cox_munk(sea.wind_speed)) - own,
        );
        let layers = 3 * count;
        let mips = texels.trailing_zeros() + 1;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("water field"),
            size: wgpu::Extent3d {
                width: texels,
                height: texels,
                depth_or_array_layers: layers,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | if passes.is_some() {
                    wgpu::TextureUsages::STORAGE_BINDING
                } else {
                    wgpu::TextureUsages::COPY_DST
                },
            view_formats: &[],
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("water field"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let cascades = spectrum
            .cascades
            .iter()
            .map(|c| {
                let middle = if c.band.0 > 0.0 {
                    (c.band.0 * c.band.1).sqrt()
                } else {
                    0.5 * c.band.1
                };
                (c.tile, middle, c.slope_variance)
            })
            .collect();
        let lambda = spectrum.lambda;
        let held = TEXELS.map(|t| {
            spectrum
                .cascades
                .iter()
                .map(|c| lambda * lambda * c.held(t))
                .sum()
        });
        let drive = match passes {
            Some(p) => Drive::Gpu(FftField::new(device, queue, p, &texture, &spectrum)),
            None => Drive::Cpu(spectrum),
        };
        Field {
            key,
            texture,
            view,
            cascades,
            held,
            texels,
            lambda,
            sea,
            drive,
            phase: None,
            pending: false,
            used: 0,
        }
    }

    /// The mean square slope (both axes) all its cascades hold.
    pub fn slope_variance(&self) -> f64 {
        self.cascades.iter().map(|c| c.2).sum()
    }

    /// Brings it to the waves' `phase` (0 to 1 of the fold): on the GPU its
    /// uniform, the transform recorded by [`Field::encode`]; on the CPU
    /// transformed and uploaded now.
    pub fn advance(&mut self, queue: &wgpu::Queue, phase: f64) {
        if self.phase == Some(phase) {
            return;
        }
        self.phase = Some(phase);
        match &self.drive {
            Drive::Gpu(f) => {
                f.set_phase(queue, phase);
                self.pending = true;
            }
            Drive::Cpu(spectrum) => {
                fft_cpu::upload(queue, &self.texture, &fft_cpu::transform(spectrum, phase));
            }
        }
    }

    /// Records the transform [`Field::advance`] planned, if any.
    pub fn encode(&mut self, passes: Option<&FftPasses>, encoder: &mut crate::Encoder) {
        if !std::mem::take(&mut self.pending) {
            return;
        }
        if let (Drive::Gpu(f), Some(p)) = (&self.drive, passes) {
            f.encode(p, encoder);
        }
    }
}
