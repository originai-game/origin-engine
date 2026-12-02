//! How much the clouds' cover dims the sun and the sky's light under it
//! ([`Clouds::light`]), and how a scene is lit under them.

use super::layers::Clouds;
use glam::Vec3;

/// The sun's direct beam through a closed deck of full thickness (an
/// optical depth of 7): [`Clouds::light`]'s least, never 0, so the clouds'
/// own lighting can undo the dimming (sky_look.wgsl, sky.wgsl).
const DECK_BEAM: f32 = 9.1e-4;

impl Clouds {
    /// How much of the sun's light (and, its second value, of the sky's)
    /// reaches the ground under this cover: a scattered sky keeps the sun
    /// (the clouds passing over it hide a share, `0.8 k`, of a sun whose
    /// clouds cast no shadow: [`Clouds::shadows`]), and a deck that
    /// closes the sky, as the sky draws it closing (sky_look.wgsl `cloud_deck`,
    /// over 0.6 to 0.95 cover), hides it: its direct beam through a deck
    /// of full thickness is the e⁻⁷ of an optical depth of some 7, and the
    /// light under it is the dimmer, flatter sky light. A thin deck (low
    /// density or height) hides it only in part; each volumetric layer
    /// hides its share of what the one over it left, and a veil of
    /// cirrostratus a little. Every lit surface takes it, so under an
    /// overcast nothing is sunlit.
    pub fn light(&self) -> (f32, f32) {
        let on = [self.low.drawn(), self.middle.drawn(), self.high.drawn()];
        let mut open = 1.0;
        for (layer, on) in [(&self.low, on[0]), (&self.middle, on[1])] {
            if on {
                let k = (layer.coverage.clamp(0.0, 1.0).powi(3) * layer.thick().min(1.0))
                    .clamp(0.0, 1.0);
                open *= 1.0 - k;
            }
        }
        if on[2] {
            open *=
                1.0 - 0.15 * self.high.coverage.clamp(0.0, 1.0) * self.high.opacity.clamp(0.0, 1.0);
        }
        let k = 1.0 - open;
        // (What the clouds passing over the sun hide is their shadow on
        // the world where they cast one, not a dimmer sun everywhere.)
        let passing = 0.8 * k * (1.0 - self.shadows.clamp(0.0, 1.0));
        let hidden = passing.max(self.closed()).min(1.0 - DECK_BEAM);
        (1.0 - hidden, self.under())
    }

    /// How much of the sky's light reaches under the volumetric layers: all
    /// of it through each one's gaps, and through its clouds what a
    /// diffusing slab of their depth lets through, 1 / (1 + 0.75 (1 - g) τ)
    /// (sky.wgsl `cloud_under`, the light the clouds' bases and the air under
    /// them are lit by): under a closed deck of nimbostratus a fifth, of
    /// fair cumulus nine tenths.
    pub(crate) fn under(&self) -> f32 {
        let mut under = 1.0;
        for layer in [&self.low, &self.middle] {
            if layer.drawn() {
                let depth =
                    layer.density.max(0.0) * layer.height() * 0.7 * layer.kind.shape().erode[2];
                let through = 1.0 / (1.0 + 0.1125 * depth);
                under *= 1.0 - layer.coverage.clamp(0.0, 1.0) * (1.0 - through);
            }
        }
        under
    }

    /// How far the cover has closed into a deck (0 broken, 1 closed), as
    /// the sky draws the lowest layer closing over 0.6 to 0.95 cover, with
    /// the layer over it closing what it leaves; a thin deck never closes
    /// whole.
    pub(crate) fn closed(&self) -> f32 {
        let mut open = 1.0;
        for layer in [&self.low, &self.middle] {
            if layer.drawn() {
                let t = ((layer.coverage.clamp(0.0, 1.0) - 0.6) / 0.35).clamp(0.0, 1.0);
                open *= 1.0 - t * t * (3.0 - 2.0 * t) * layer.thick().min(1.0);
            }
        }
        1.0 - open
    }

    /// Dims `scene`'s light under this cover, as every scene with clouds
    /// is lit: the sun by [`Clouds::light`]'s first value (its shadow
    /// softened and filled in by what the cover scattered,
    /// [`crate::DirectionalLight::cover`]); the image-based
    /// light by its second only where that light is not the live sky's
    /// capture ([`RenderScene::sky_captured`]), which holds the clouds
    /// already (dimmed twice, an overcast noon drew as night).
    /// Tint existing plain fog under the same cover. Lit fog scatters the
    /// dimmed lights directly; its albedo does not change with the weather.
    /// Call once after constructing
    /// the scene's light and fog, before adding weather's own atmosphere.
    pub fn light_scene(&self, scene: &mut crate::RenderScene) {
        let (sun, sky) = self.light();
        scene.lighting.light.cover(sun);
        if !scene.sky_captured() {
            scene.lighting.environment.intensity *= sky;
        }
        if let Some(fog) = &mut scene.atmosphere.fog {
            (fog.color, fog.sun_color) = self.fog_under(fog.color, fog.sun_color);
        }
    }

    /// A fog's colour and its colour looking into the sun under this cover:
    /// the air under an overcast is lit by the deck, grey and as dim as the
    /// sky light [`Clouds::light`] leaves, with no glow towards the hidden
    /// sun (a clear sky's bright horizon haze under a storm read as a clear
    /// band at the horizon).
    pub fn fog_under(&self, color: Vec3, sun_color: Vec3) -> (Vec3, Vec3) {
        let (sun, sky) = self.light();
        let k = ((1.0 - sky) / 0.6).min(1.0);
        let grey = |c: Vec3| {
            c.lerp(
                Vec3::splat(c.dot(Vec3::new(0.2126, 0.7152, 0.0722))),
                (1.1 * k).min(1.0),
            )
        };
        (grey(color) * sky, grey(sun_color) * sky * sun)
    }
}
