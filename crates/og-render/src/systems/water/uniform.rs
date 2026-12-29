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
    /// reflections traced for it), z unused, w
    /// the mips of the scene's copy past its first the refraction blurs by.
    pub look: [f32; 4],
    /// x how agitated (0..1; a river's is read from its flow map), y the
    /// waves' significant height (m), z a river's fastest current (m/s).
    pub agitation: [f32; 4],
    /// x the water's clock (s, folded), y the frame's step (s), w 1 with the
    /// eye under the surface.
    pub clock: [f32; 4],
    /// The surface at the lens ([`super::extent::lens`]).
    pub lens: [f32; 4],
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
    /// xy its texels along x and y, zw unused.
    pub map_size: [f32; 4],
    /// The disturbance's square: xy its centre, z one over its side, w 1
    /// over this body.
    pub stir: [f32; 4],
    /// og.WaterSurface's heights: x its side (m), y its points along a
    /// side, z 1 with them.
    pub heights: [f32; 4],
    /// Where falls land, under a toon style ([`BodyLook::falls`]).
    pub falls: [[[f32; 4]; 2]; FALLS],
}

/// The most falls a drawn surface froths under: the nearest to the eye.
pub(crate) const FALLS: usize = 16;

/// Where the falls that struck pools at `impacts` land, the nearest to `eye`
/// first: the centre and the radius, then the line from the centre to an end
/// (frame xz), how white the plunge is (0 for none) and how far over or under
/// the centre its pool may stand.
pub(crate) fn falls_gpu(
    impacts: &[super::foam::FoamImpact],
    eye: glam::Vec3,
) -> [[[f32; 4]; 2]; FALLS] {
    let mut nearest: Vec<_> = impacts.iter().filter(|i| i.strength > 0.0).collect();
    nearest.sort_by(|a, b| {
        let [a, b] = [a, b].map(|i| i.centre.distance_squared(eye));
        a.total_cmp(&b)
    });
    let mut falls = [[[0.0; 4]; 2]; FALLS];
    for (fall, i) in falls.iter_mut().zip(nearest) {
        *fall = [
            i.centre.extend(i.radius).to_array(),
            [i.line.x, i.line.y, i.strength, i.within],
        ];
    }
    falls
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

/// What a body's own block reads of the frame ([`body_gpu`]).
pub(crate) struct BodyLook {
    /// The target's width and height.
    pub screen: (u32, u32),
    /// The world's wind (og.Wind): a lake's and a river's.
    pub wind: Option<crate::Wind>,
    /// The camera's unjittered view projection now and a frame earlier.
    pub motion: [glam::Mat4; 2],
    /// The water's clock (s, the tick's) and the frame's step (s).
    pub seconds: f64,
    pub dt: f32,
    /// The scene's copy's mips past its first the refraction blurs by.
    pub blur_mips: u32,
    /// Where falls land ([`falls_gpu`]), none but under a toon style: the
    /// foam field holds their froth otherwise.
    pub falls: [[[f32; 4]; 2]; FALLS],
}

/// Body `body`'s own block with its `waves` (its block of the composer):
/// `planar` drawn with the planar reflection, `traced` in the prepass with
/// the screen's reflections traced for it, `lens` the surface at the lens
/// ([`super::extent::lens`]), `within` with the eye under it.
pub(crate) fn body_gpu(
    body: &super::body::WaterBody,
    waves: &super::waves::WavesGpu,
    look: &BodyLook,
    planar: bool,
    traced: bool,
    lens: [f32; 4],
    within: bool,
) -> BodyGpu {
    use super::body::{LakeOutline, WaterForm};
    let (w, h) = (look.screen.0 as f32, look.screen.1 as f32);
    let inland = look.wind.as_ref().map_or((glam::Vec2::X, 0.0), |wind| {
        (
            glam::Vec2::new(wind.direction.x, wind.direction.z)
                .try_normalize()
                .unwrap_or(glam::Vec2::X),
            wind.speed.max(0.0),
        )
    });
    let (form, endless, half, wind, agitation) = match &body.form {
        WaterForm::Sea(s) => {
            let hs = waves.stats[0];
            (
                FORM_SEA,
                s.endless,
                s.size * 0.5,
                [waves.tail[2], waves.tail[3], waves.stats[2], 1.0],
                [(hs / 3.0).clamp(0.0, 1.0), hs, 0.0, 0.0],
            )
        }
        WaterForm::Lake(l) => {
            let exposure = l.exposure.clamp(0.0, 1.0);
            let (form, half) = match l.outline {
                LakeOutline::Rect(size) => (FORM_LAKE_CLIP, size * 0.5),
                LakeOutline::Mesh { .. } => (FORM_LAKE_MESH, glam::Vec2::ZERO),
            };
            (
                form,
                false,
                half,
                [inland.0.x, inland.0.y, inland.1, exposure],
                [
                    (inland.1 * exposure / 8.0).clamp(0.0, 1.0),
                    waves.stats[0],
                    0.0,
                    0.0,
                ],
            )
        }
        WaterForm::River(r) => {
            let top = r.course.top_speed().max(1.0);
            (
                FORM_RIVER,
                false,
                glam::Vec2::ZERO,
                [inland.0.x, inland.0.y, inland.1, 1.0],
                [0.0, waves.stats[0], top, 0.0],
            )
        }
    };
    // A river's course is in the scene's frame: its model is the identity.
    let model = match body.form {
        WaterForm::River(_) => glam::Mat4::IDENTITY,
        _ => body.transform,
    };
    BodyGpu {
        model: model.to_cols_array_2d(),
        inverse: model.inverse().to_cols_array_2d(),
        kind: [form, f32::from(u8::from(endless)), half.x, half.y],
        absorption: body.optics.absorption.extend(body.foam.max(0.0)).to_array(),
        scattering: body.optics.scattering.extend(0.0).to_array(),
        foam_color: body.foam_color.extend(body.disturbance.max(0.0)).to_array(),
        wind,
        look: [
            f32::from(u8::from(planar)),
            f32::from(u8::from(traced)),
            0.0,
            look.blur_mips as f32,
        ],
        agitation,
        clock: [
            clock(look.seconds),
            look.dt,
            0.0,
            f32::from(u8::from(within)),
        ],
        lens,
        screen: [w, h, 1.0 / w.max(1.0), 1.0 / h.max(1.0)],
        motion: look.motion.map(|m| m.to_cols_array_2d()),
    }
}
