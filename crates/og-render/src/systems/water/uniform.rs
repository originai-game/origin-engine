//! A body's uniform (`WaterUniform` in water_surface.wgsl): its own block
//! ([`BodyGpu`]), the wave composer's ([`super::waves::WavesGpu`]), the
//! foam field's ([`super::foam::FoamGpu`]) and its form's maps
//! ([`FormGpu`]), each filled by the system that owns it.

use bytemuck::{Pod, Zeroable};

/// `BodyBlock` in water_surface.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct BodyGpu {
    pub model: [[f32; 4]; 4],
    pub inverse: [[f32; 4]; 4],
    /// x the form (`FORM_*`), y 1 endless, zw half its rectangle.
    pub kind: [f32; 4],
    /// rgb absorption (1/m), w the foam's amount.
    pub absorption: [f32; 4],
    /// rgb scattering (1/m).
    pub scattering: [f32; 4],
    /// rgb the foam's colour, w the disturbance's strength.
    pub foam_color: [f32; 4],
    /// xy the wind's direction (frame xz), z its speed (m/s), w the inland
    /// waves' exposure (1 for a sea).
    pub wind: [f32; 4],
    /// x 1 with the planar reflection, y 1 in the prepass (the screen's
    /// reflections traced for it), z one over the twilight's adaptation.
    pub look: [f32; 4],
    /// x how agitated (0..1), y the waves' significant height (m), z a
    /// river's fastest current (m/s).
    pub agitation: [f32; 4],
    /// x the water's clock (s, folded), y the frame's step (s).
    pub clock: [f32; 4],
    /// w, h, 1/w, 1/h of the target.
    pub screen: [f32; 4],
    /// The camera's unjittered view projection now and a frame earlier.
    pub motion: [[[f32; 4]; 4]; 2],
}

/// `FormBlock` in water_surface.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(crate) struct FormGpu {
    /// xy texel (0, 0)'s centre (frame xz), z the texel (m), w what the
    /// form map holds (`MAP_*`).
    pub map: [f32; 4],
    /// xy its texels, z the shore trains' wavenumber, w their amplitude.
    pub map_size: [f32; 4],
    /// x the trains' angular frequency, y their phase now, z their
    /// strength, w a river's deepest (m).
    pub trains: [f32; 4],
    /// The disturbance's square: xy its centre, z one over its side, w 1
    /// over this body.
    pub stir: [f32; 4],
    /// og.WaterSurface's heights: x its side (m), y its points along a
    /// side, z 1 with them.
    pub heights: [f32; 4],
}

/// The forms as `BodyGpu::kind.x` names them.
pub(crate) const FORM_SEA: f32 = 0.0;
pub(crate) const FORM_LAKE_CLIP: f32 = 1.0;
pub(crate) const FORM_LAKE_MESH: f32 = 2.0;
pub(crate) const FORM_RIVER: f32 = 3.0;

/// What the form map holds (`FormGpu::map[3]`).
pub(crate) const MAP_NONE: f32 = 0.0;
pub(crate) const MAP_SHORE: f32 = 1.0;
pub(crate) const MAP_RIVER: f32 = 2.0;

/// `WaterUniform` in water_surface.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct WaterGpu {
    pub body: BodyGpu,
    pub waves: super::waves::WavesGpu,
    pub foam: super::foam::FoamGpu,
    pub form: FormGpu,
}

/// The water's clock folds over this many seconds (f64 on the CPU, so a
/// long game keeps its precision in the shader's f32): a whole number of
/// every period the shaders drive by it.
pub(crate) const CLOCK_FOLD: f64 = 4096.0;

/// The water's clock at the tick's `seconds`, folded.
pub(crate) fn clock(seconds: f64) -> f32 {
    seconds.rem_euclid(CLOCK_FOLD) as f32
}
