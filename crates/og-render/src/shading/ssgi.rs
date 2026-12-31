//! Screen-space global illumination: the ambient
//! occlusion pass's place in the frame, before the main pass
//! (`FramePass::Ao` drawing `fs_ssgi`, `ssgi.wgsl` after `fxpost.wgsl`).
//!
//! Each pixel gathers the light the screen shows around it over horizon
//! slices through its view ray, as GTAO gathers its visibility, after
//! Therrien, Levesque and Gilet, "Screen Space Indirect Lighting with
//! Visibility Bitmask" (2023): [`RAYS`] directions, two to a slice, each
//! walked [`STEPS`] taps through the prepass's view depth. A tap's
//! surface, taken [`THICKNESS`] deep, covers the sectors of the slice's
//! half circle about the normal it spans, and the sectors nothing nearer
//! covered take the light that surface sent towards the camera on the
//! previous frame, where it faces the pixel. That light is read from the
//! previous frame's lit image, where the prepass velocity says the tap's
//! pixel was then: TAA's history under TAA, else a copy of the lit image
//! the main pass leaves. Reading last frame's light makes each frame one
//! more bounce: light converges over a few frames to many bounces, and a
//! surface lit this frame lights its neighbours the next.
//!
//! It is the irradiance field's near-field correction
//! ([`crate::GlobalIllumination`], drawn where `RenderQuality::ssgi` says,
//! the high preset): the gather reaches one spacing of the field's first
//! entry, which the probes cannot resolve, and the sectors it lights
//! replace the field's light from their directions and no more (ssgi.wgsl).
//!
//! Its few rays a pixel are noise, moved every frame; the denoiser
//! (`post/gi_denoise.rs`, a compute pass in the AO blur's place, so a
//! device without compute draws no screen GI) accumulates it over frames
//! and filters it across the surface by its measured variance.
//!
//! The sectors' sum is the light a diffuse surface receives from what
//! the screen shows around it: the lit passes add it times the albedo
//! (as the diffuse image-based light, `pbr_fs.wgsl`), and the covered
//! sectors take their share from the ambient light, which the bounce
//! replaces. With [`crate::PostEffects::ao`] the AO's own term does that
//! instead.
//!
//! og-tests' `gi-ssgi` scene draws it in a coloured atrium.
//!
//! The result shares the AO's targets (`ao.raw`, `ao.blur`, `ao`), as
//! [`GI_FORMAT`] instead of the AO's R8: r the occlusion (what every lit
//! pass reads as the AO), gba the bounce. So the lit passes read it through
//! the effect group's AO texture and no binding is added to them.
//!
//! Cost: the gather's [`RAYS`] × [`STEPS`] depth taps a texel at the GI's
//! resolution and one gather of the field, then the denoiser's
//! reprojection and four 5 x 5 iterations on the same texels. The quality
//! sets the resolution (`RenderQuality::ao_resolution`), else the scene's
//! ambient occlusion does (half without).

/// The AO targets' format while the frame draws screen-space GI: r the
/// ambient occlusion, gba the bounced light (linear, before exposure).
pub(crate) const GI_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// How far the gather reaches, in metres, at most: a direction also ends
/// where it leaves the screen (its taps are spread over what it crosses
/// on screen) and one spacing of the field's first entry past its pixel.
const MAX_DISTANCE: f32 = 16.0;
/// How far behind the depth buffer a surface is taken to extend (m).
const THICKNESS: f32 = 0.5;
/// Depth taps along each direction.
const STEPS: u32 = 16;
/// Directions gathered per pixel, two to a slice through the view ray.
const RAYS: u32 = 2;

/// The screen's near-field bounce a frame draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ScreenSpaceGlobalIllumination {
    /// Scales the bounced light (1 physical; the field's intensity).
    pub intensity: f32,
    /// Full resolution, or half (a quarter of the pixels gather, then the
    /// AO's depth-aware upsample).
    pub resolution: crate::AoResolution,
}

/// What `fs_ssgi` takes its ambient occlusion from (`FxPost.gi1.w`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GiOcclusion {
    /// The gather's own covered sectors.
    Rays,
    /// The scene's GTAO.
    Gtao,
    /// The scene's SSAO or screen AO (`fxp.ao2.y` tells them apart).
    Ssao,
}

impl ScreenSpaceGlobalIllumination {
    /// `FxPost`'s `gi0` and `gi1` rows: (max distance, thickness,
    /// intensity, steps), (rays, the noise's frame, 1 when the
    /// previous frame's lit image is there to read, where the occlusion
    /// comes from: 0 the rays, 1 GTAO, 2 SSAO), and `gi2`: (the
    /// exposure: 0 manual, 1 auto, 2 auto and the frame before's lost; the
    /// frame filling y, z, and w, whether the denoiser's history is last
    /// frame's).
    pub(crate) fn rows(
        g: Option<&ScreenSpaceGlobalIllumination>,
        frame: u64,
        history: bool,
        ao: GiOcclusion,
    ) -> [[f32; 4]; 3] {
        match g {
            Some(g) => [
                [MAX_DISTANCE, THICKNESS, g.intensity.max(0.0), STEPS as f32],
                [
                    RAYS as f32,
                    noise_offset(frame),
                    history as u32 as f32,
                    match ao {
                        GiOcclusion::Rays => 0.0,
                        GiOcclusion::Gtao => 1.0,
                        GiOcclusion::Ssao => 2.0,
                    },
                ],
                [0.0; 4],
            ],
            None => [[0.0; 4]; 3],
        }
    }
}

/// The frame the pixels' noise is stepped to (`ssgi.wgsl` `gi_noise`),
/// so a pixel's slices, taps and sector dither differ over the frames the
/// denoiser accumulates; repeating every 64 frames so the f32 stays exact.
pub(crate) fn noise_offset(frame: u64) -> f32 {
    (frame % 64) as f32
}
