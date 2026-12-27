//! What the ground cover may cost (`RenderQuality::vegetation`, the API's
//! RenderSettings.vegetationQuality): a preset's row of [`VegetationBudget`].
//! Every row draws the same cover to the horizon; a lower one hands each
//! form to its next representation (blades to strips, copies to the
//! cover field's colour) sooner and casts fewer shadows. No author sets a
//! distance: a copy's reach is where it shrinks to [`min_pixels`] on
//! screen, held under [`max_copies`] per cover.
//!
//! [`min_pixels`]: VegetationBudget::min_pixels
//! [`max_copies`]: VegetationBudget::max_copies

use crate::QualityPreset;

/// One row of the ground cover's costs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VegetationBudget {
    /// Blades drawn one by one, times the field's density.
    pub blade_density: f32,
    /// Maximum extent of geometric grass (metres).
    pub blade_reach: f32,
    /// Segments along a near blade.
    pub blade_segments: u32,
    /// The shadow cascades blades cast into (0: none, the field's own
    /// canopy alone shades them).
    pub blade_cascades: u32,
    /// The cascades a copy under [`SMALL_COPY`] metres casts into.
    pub small_cascades: u32,
    /// The cascades a copy above it casts into (`u32::MAX`: every one).
    pub large_cascades: u32,
    /// The least a copy's bounding sphere spans on screen (pixels) before
    /// the cover field's colour takes it.
    pub min_pixels: f32,
    /// A mesh level's or an impostor's error on screen (pixels) the next
    /// coarser representation may show in the main camera's passes
    /// (`scatter_cull.rs`: the passes off it take a coarser one). Coarser
    /// than a model's one pixel (`lod.rs`) below the high row: a level of
    /// thinned leaves keeps the canopy's cover, and its error is how far a
    /// leaf's corner moved, not a hole in the silhouette.
    pub lod_pixels: f32,
    /// The most copies one cover places around the camera: past it its
    /// reach shrinks until its disc holds this many.
    pub max_copies: u32,
    /// The cover field's levels and their side in texels
    /// (`systems/cover/field.rs`).
    pub field_levels: u32,
    pub field_size: u32,
    /// Impostor cards' depth parallax steps (0: flat cards), and whether
    /// cards seen from below march their depth.
    pub card_parallax: u32,
    pub card_march: bool,
    /// Whether copies of a model draw in planar reflections (as impostors).
    pub reflected: bool,
}

/// A copy's height (metres) below which it casts only into
/// [`VegetationBudget::small_cascades`]: flowers, tufts, stones.
pub const SMALL_COPY: f32 = 0.5;

impl VegetationBudget {
    /// The preset's row.
    pub fn of(preset: QualityPreset) -> VegetationBudget {
        match preset {
            QualityPreset::Low => VegetationBudget {
                blade_density: 0.25,
                blade_reach: 40.0,
                blade_segments: 3,
                blade_cascades: 0,
                small_cascades: 0,
                large_cascades: 2,
                min_pixels: 6.0,
                lod_pixels: 4.0,
                max_copies: 24_000,
                field_levels: 4,
                field_size: 128,
                card_parallax: 0,
                card_march: false,
                reflected: false,
            },
            QualityPreset::Medium => VegetationBudget {
                blade_density: 0.5,
                blade_reach: 64.0,
                blade_segments: 5,
                blade_cascades: 1,
                small_cascades: 1,
                large_cascades: u32::MAX,
                min_pixels: 3.0,
                lod_pixels: 2.0,
                max_copies: 80_000,
                field_levels: 4,
                field_size: 256,
                card_parallax: 2,
                card_march: false,
                reflected: false,
            },
            QualityPreset::High => VegetationBudget {
                blade_density: 1.0,
                blade_reach: 160.0,
                blade_segments: 7,
                blade_cascades: 2,
                small_cascades: u32::MAX,
                large_cascades: u32::MAX,
                min_pixels: 2.0,
                lod_pixels: 1.0,
                max_copies: 200_000,
                field_levels: 4,
                field_size: 512,
                card_parallax: 2,
                card_march: true,
                reflected: true,
            },
        }
    }

    /// A single handoff for the terrain's composite meadow, its blades'. A
    /// field of cards ends within it ([`Self::cards_reach`]) and sets it only
    /// where no field has blades. Orthographic views have effectively
    /// infinite focal length.
    pub(crate) fn meadow_reach(&self, scene: &crate::RenderScene, focal: f32) -> f32 {
        let all = scene.world.grass.iter().map(|d| &d.grass);
        let fields = || all.clone().filter(|g| !g.undergrowth);
        let blades = fields().any(|g| g.texture.is_none());
        fields()
            .filter(|g| g.texture.is_none() == blades)
            .map(|g| self.stands_to(g, focal))
            .fold(40.0_f32, f32::max)
            .min(self.blade_reach)
    }

    /// How far a field of cards is drawn where the meadow ends at `meadow`.
    pub(crate) fn cards_reach(&self, g: &super::blades::Grass, focal: f32, meadow: f32) -> f32 {
        self.stands_to(g, focal).max(40.0).min(meadow)
    }

    /// How far a field under the meadow's taller ones is drawn: while it
    /// stands two pixels high.
    pub(crate) fn undergrowth_reach(&self, g: &super::blades::Grass, focal: f32) -> f32 {
        let mean = g.tallest() * (1.0 - 0.5 * g.height_variation.clamp(0.0, 1.0));
        (0.5 * mean * focal).min(45.0).min(self.blade_reach)
    }

    /// The distance to which a field's tallest stand averages over four
    /// pixels high or its broadest blades are over a quarter pixel wide. A
    /// card's width is its whole picture's, not a leaf's, so its height
    /// alone counts.
    fn stands_to(&self, g: &super::blades::Grass, focal: f32) -> f32 {
        let mean = g.tallest() * (1.0 - 0.5 * g.height_variation.clamp(0.0, 1.0));
        let wide = if g.texture.is_none() { g.widest() } else { 0.0 };
        focal * (0.25 * mean).max(4.0 * wide)
    }

    /// How far a copy of bounding radius `radius` (metres) stands before
    /// it spans fewer than [`Self::min_pixels`] at a focal length of
    /// `focal` pixels, held so a cover of `density` copies per square
    /// metre places at most [`Self::max_copies`] within it.
    pub fn reach(&self, radius: f32, focal: f32, density: f32) -> f32 {
        let seen = 2.0 * radius.max(0.0) * focal / self.min_pixels;
        let held = (self.max_copies as f32 / (std::f32::consts::PI * density.max(1e-6))).sqrt();
        seen.min(held)
    }
}
