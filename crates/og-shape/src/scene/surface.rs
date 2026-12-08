//! Procedural surface layer descriptors attached to a [`crate::scene::Material`].
//! The offline texture baker lives in `og-shape-tools::paint`.

use crate::math::DVec3;

/// What a layer draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pattern {
    /// Fractal noise, mottling (`scale` its largest blotch); with a
    /// `threshold`, patches (frost, grime, lichen).
    #[default]
    Noise,
    /// Ridged fractal noise: crests and cracks.
    Ridged,
    /// Bowls with raised rims (`scale` the lattice): pocked rock, a moon.
    /// The mask is the bowls; `relief` raises the rims and sinks the
    /// bowls.
    Craters,
    /// Bands across `axis` every `scale`, each its own tone, warped by
    /// noise, `width` the blend between bands: sediment, ice layers.
    Strata,
    /// Lines across `axis` every `scale`, `width` wide: trim, hazard and
    /// light lines.
    Stripes,
    /// Seams of a grid of panels `scale` wide and `cell` tall (`width`
    /// the seam), projected along the normal's main axis; the tone is the
    /// panel's own.
    Panels,
    /// Domes `width` across, `scale` apart, along the edges of panels
    /// `cell` wide, `inset` in from them.
    Rivets,
    /// Thin branching lines where noise crosses zero (`width` their
    /// width): ice veins, cracks, circuitry glow.
    Veins,
    /// Convex edges and bends: sharp edges within `width`, and the
    /// surface's bend: worn paint, chipped rims, frost on crests.
    Edges,
    /// Concave edges and hollows, the same way: dirt, soot, shadowed
    /// seams.
    Cavities,
    /// Where the surface faces `axis`: 1 facing it, 0 facing away (shaped
    /// by `threshold`): frost and dust on tops, dark undersides, a value
    /// step per face of a faceted part.
    Facing,
    /// Along `axis` across every part painted with the material, 0 at its
    /// lowest point and 1 at its highest (shaped by `threshold`): a dark
    /// foot and a pale crown, soot rising up a tower.
    Gradient,
}

impl Pattern {
    /// The pattern a name gives.
    pub fn parse(s: &str) -> Option<Pattern> {
        Some(match s {
            "noise" => Pattern::Noise,
            "ridged" => Pattern::Ridged,
            "craters" => Pattern::Craters,
            "strata" => Pattern::Strata,
            "stripes" => Pattern::Stripes,
            "panels" => Pattern::Panels,
            "rivets" => Pattern::Rivets,
            "veins" => Pattern::Veins,
            "edges" => Pattern::Edges,
            "cavities" => Pattern::Cavities,
            "facing" => Pattern::Facing,
            "gradient" => Pattern::Gradient,
            _ => return None,
        })
    }

    /// The names [`Pattern::parse`] takes.
    pub const NAMES: &str = "noise, ridged, craters, strata, stripes, panels, rivets, veins, edges, cavities, facing or gradient";
}

/// One layer of a [`Surface`]. Lengths are metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// What it draws.
    pub pattern: Pattern,
    /// Its size: the noise's largest feature, the band or stripe period,
    /// the panel width, the rivet spacing, the veins' cell.
    pub scale: f64,
    /// Line, seam, rivet, vein and band-blend width; for edges and
    /// cavities, how far the wear reaches.
    pub width: f64,
    /// Panels: their height (0 is `scale`); rivets: the panel width they
    /// line (0 is four `scale`).
    pub cell: f64,
    /// Rivets: from the panel edge (0 is the rivet's width).
    pub inset: f64,
    /// Strata and stripes run across this direction, facing and gradient
    /// along it (model axes, Z up).
    pub axis: DVec3,
    /// Noise, ridged and veins: octaves; 0 is four, at most eight.
    pub octaves: u32,
    /// Noise, ridged, facing and gradient: the value (0..1) above which the mask is 1, with
    /// `softness` either side; `None` is the value itself.
    pub threshold: Option<f64>,
    /// The blend either side of `threshold`; 0 is 0.05.
    pub softness: f64,
    /// Picks another field of the same pattern.
    pub seed: u32,
    /// The mask's strength, 0..1.
    pub amount: f64,
    /// Breaks the mask up by noise of `width` × 4 (edges, cavities,
    /// veins…), 0..1.
    pub breakup: f64,
    /// sRGB colour mixed in by the mask.
    pub color: Option<[f64; 3]>,
    /// Brightness varied by the pattern's tone over the whole layer, 0..1
    /// (each panel, band or blotch a little lighter or darker).
    pub jitter: f64,
    /// Roughness mixed in by the mask.
    pub roughness: Option<f64>,
    /// Metalness mixed in by the mask.
    pub metalness: Option<f64>,
    /// sRGB emission mixed in by the mask.
    pub emissive: Option<[f64; 3]>,
    /// The emission's strength; above 1 it blooms.
    pub glow: f64,
    /// Height added by the mask, metres (negative cuts a groove).
    pub relief: f64,
}

impl Default for Layer {
    fn default() -> Self {
        Layer {
            pattern: Pattern::Noise,
            scale: 0.0,
            width: 0.0,
            cell: 0.0,
            inset: 0.0,
            axis: DVec3::Z,
            octaves: 0,
            threshold: None,
            softness: 0.0,
            seed: 0,
            amount: 1.0,
            breakup: 0.0,
            color: None,
            jitter: 0.0,
            roughness: None,
            metalness: None,
            emissive: None,
            glow: 1.0,
            relief: 0.0,
        }
    }
}

/// A material's procedural surface: layers over its own factors, cooked
/// at `density` texels per metre.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    /// Texels per metre on the surface; 0 is 256.
    pub density: f64,
    /// Added to every layer's seed.
    pub seed: u32,
    /// Drawn in order, each over the ones before.
    pub layers: Vec<Layer>,
    /// The normal map's strength; 0 is 1.
    pub normal_scale: f64,
}

impl Surface {
    /// Why the surface cannot be painted, if it cannot.
    pub fn check(&self) -> Result<(), String> {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        if !(self.density == 0.0 || pos(self.density)) {
            return Err("density: texels per metre, positive".into());
        }
        if !(self.normal_scale == 0.0 || pos(self.normal_scale)) {
            return Err("normalScale: positive".into());
        }
        for (i, l) in self.layers.iter().enumerate() {
            let at = |w: &str| format!("layer {i} ({:?}): {w}", l.pattern);
            let needs_scale = !matches!(
                l.pattern,
                Pattern::Edges | Pattern::Cavities | Pattern::Facing | Pattern::Gradient
            );
            if needs_scale && !pos(l.scale) {
                return Err(at("scale must be positive (metres)"));
            }
            let needs_width = matches!(
                l.pattern,
                Pattern::Stripes
                    | Pattern::Panels
                    | Pattern::Rivets
                    | Pattern::Veins
                    | Pattern::Edges
                    | Pattern::Cavities
            );
            if needs_width && !pos(l.width) {
                return Err(at("width must be positive (metres)"));
            }
            for (k, v) in [
                ("width", l.width),
                ("cell", l.cell),
                ("inset", l.inset),
                ("softness", l.softness),
            ] {
                if !(v.is_finite() && v >= 0.0) {
                    return Err(at(&format!("{k} must be 0 or positive")));
                }
            }
            for (k, v) in [
                ("amount", l.amount),
                ("breakup", l.breakup),
                ("jitter", l.jitter),
            ] {
                if !(v.is_finite() && (0.0..=1.0).contains(&v)) {
                    return Err(at(&format!("{k} must be 0..1")));
                }
            }
            for (k, v) in [("roughness", l.roughness), ("metalness", l.metalness)] {
                if v.is_some_and(|v| !(v.is_finite() && (0.0..=1.0).contains(&v))) {
                    return Err(at(&format!("{k} must be 0..1")));
                }
            }
            if l.threshold.is_some_and(|v| !v.is_finite()) {
                return Err(at("threshold must be finite"));
            }
            if !(l.glow.is_finite() && l.glow >= 0.0) || !l.relief.is_finite() {
                return Err(at("glow 0 or positive, relief finite"));
            }
            if l.breakup > 0.0 && !(pos(l.width) || pos(l.scale)) {
                return Err(at("breakup needs a width or a scale (its noise's size)"));
            }
            if l.octaves > crate::edit::MAX_OCTAVES {
                return Err(at("octaves at most 8"));
            }
            if !(l.axis.is_finite() && l.axis.length() > 0.0) {
                return Err(at("axis must be a direction"));
            }
            for c in l.color.iter().chain(l.emissive.iter()).flatten() {
                if !c.is_finite() {
                    return Err(at("colours must be finite"));
                }
            }
        }
        Ok(())
    }
}
