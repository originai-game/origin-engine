//! What a library's wall wears when its author names no map: the normal and
//! roughness of trowelled render, made with the model that wears them.
use og_api::wire::{self, SurfaceDesc, SurfacePattern};
use og_core::form::Form;

use crate::cook::source_schemas::world::materials::{LibraryMaterial, Material, Variation};
use crate::cook::surface::{self, Map};

/// The metres of wall one repeat covers.
pub(crate) const TILE: [f64; 2] = [2.4; 2];
/// The roughness the pattern's own varies about.
const ROUGHNESS: f64 = 0.88;
const COLOR: &str = "og-plaster/color";
const NORMAL: &str = "og-plaster/normal";
const ORM: &str = "og-plaster/orm";

/// Whether a material of `labels` is a bare wall: opaque, not metal, naming
/// no map.
pub(super) fn covers(labels: &[String], m: &Material) -> bool {
    labels.iter().any(|l| l == "wall")
        && [&m.map, &m.normal_map, &m.metalness_map, &m.ao_map]
            .iter()
            .all(|map| map.is_none())
        && m.opacity.is_none_or(|o| o >= 1.0)
        && [m.metalness, m.transmission]
            .iter()
            .all(|v| v.is_none_or(|v| v <= 0.0))
}

/// Dresses `m` as plaster: its relief, its roughness still the mean of the
/// map's, and its years, each field its author wrote left as written. In a
/// style's `form` that draws it, its tones are a map of their own.
pub(super) fn wear(m: &mut LibraryMaterial, form: Form) {
    let years = m.wear.unwrap_or(1.0);
    let s = &mut m.surface;
    if s.normal_scale != Some(0.0) {
        let [w, h] = *m.tile.get_or_insert(TILE);
        if og_generation::drawn(SurfacePattern::Plaster, form) {
            s.map = Some(format!("{COLOR}-{w}x{h}"));
        }
        s.normal_map = Some(format!("{NORMAL}-{w}x{h}"));
        s.metalness_map = Some(format!("{ORM}-{w}x{h}"));
        s.roughness = Some((s.roughness.unwrap_or(1.0) / ROUGHNESS).min(1.0));
    }
    if years > 0.0 {
        s.grime.get_or_insert(0.65 * years);
        s.grime_height.get_or_insert(1.7);
        s.grime_color.get_or_insert([0.085, 0.07, 0.05]);
        s.scuffs.get_or_insert(0.5 * years);
        s.stains.get_or_insert(0.3 * years);
        m.vary.get_or_insert(Variation {
            value: Some(0.08),
            warmth: Some(0.03),
        });
    }
}

/// The image `path` names over a `tile`, if it is one of these.
pub(crate) fn image(path: &str, tile: [f64; 2], form: Form) -> Option<Vec<u8>> {
    let map = if path.starts_with(COLOR) {
        Map::Color
    } else if path.starts_with(NORMAL) {
        Map::Normal
    } else if path.starts_with(ORM) {
        Map::Orm
    } else {
        return None;
    };
    let desc = SurfaceDesc {
        pattern: SurfacePattern::Plaster,
        seed: 7,
        side: 1024,
        size: glam::DVec2::from_array(tile).as_vec2(),
        relief: 0.009,
        // A drawn wall says its age in bare brick; the grime tells the other's.
        weathering: match og_generation::drawn(SurfacePattern::Plaster, form) {
            true => 0.5,
            false => 0.0,
        },
        // The tones alone: the wall has a colour.
        color: wire::Color {
            r: 0.8,
            g: 0.8,
            b: 0.8,
        },
        ..Default::default()
    };
    Some(surface::pack(
        None,
        &surface::Recipe::Made(Box::new(desc)),
        form,
        map,
    ))
}
