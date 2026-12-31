//! The leaves that lie under the trees a file.scatter stands, of every
//! species that sheds: its own leaves in its own colours, as many as its
//! year has brought down, on whatever ground they fall on.

use super::community::{PLANTS, TEXELS, pictures};
use crate::present::extract::RenderState;
use glam::Vec3;
use og_env::season::LeafYear;
use og_render::foliage::{LeafCalendar, LeafSeason};
use og_render::{Grass, TextureHandle};
use og_shape::generators::plant::{Herbs, LeafOutline};

/// The most species whose leaves lie apart: each is a field of its own on
/// every terrain. The first to stand are kept.
const SPECIES: usize = 4;
/// A card of strewn leaves is so wide (m), and so many lie on a square metre
/// where they lie thickest.
const CARD: f32 = 0.3;
const CARDS: f32 = 64.0;
/// What part of a card its leaves cover.
const COVERED: f32 = 0.62;
/// The brightest channel of a leaf that lies dry (linear): it pales as it
/// loses its water, whatever its colour was.
const DRY: f32 = 0.42;
/// A dead leaf's colour (linear), as foliage_season.wgsl's.
const DEAD: Vec3 = Vec3::new(0.19, 0.08, 0.026);

/// The pictures of what each of the world's `sheds` dropped.
#[derive(Default)]
pub(crate) struct Litter {
    pictures: Vec<TextureHandle>,
}

/// A leaf of colour `c` once dry.
fn dried(c: Vec3) -> Vec3 {
    c * (DRY / c.max_element().max(1e-3))
}

/// How much of its leaves a species whose drawn leaves are of colour
/// `drawn` has on the ground, and their colour.
fn lies(s: &LeafSeason, drawn: Vec3, calendar: Option<LeafCalendar>) -> (f32, Vec3) {
    let Some(LeafCalendar { year, day }) = calendar else {
        // Without a calendar its leaves are what they are painted: those in
        // their autumn colours are falling.
        let turned = ((drawn.x / drawn.y.max(1e-4) - 0.95) / 0.3).clamp(0.0, 1.0);
        return (turned * s.season, dried(drawn));
    };
    let [share, browned] = LeafYear::litter(&year, og_env::season::wrap(day - s.shift));
    let fresh = 0.5 * (Vec3::from(s.autumn_color) + Vec3::from(s.autumn_color2));
    // In steps, so that a field is strewn anew some dozen times a year.
    let step = |v: f32| (v * 16.0).round() / 16.0;
    let brown = 0.65 * dried(DEAD);
    (
        step(share) * s.season,
        dried(fresh).lerp(brown, step(browned)),
    )
}

/// A species' leaves strewn over cards, near white for its colour to tint.
fn cards(s: &LeafSeason) -> [Herbs; 2] {
    let l = &s.litter;
    let [long, wide] = l.size.map(|v| (v / CARD).clamp(0.04, 0.6));
    let [
        lobes,
        lobe_depth,
        lobe_round,
        vein_angle,
        teeth,
        tooth_depth,
        widest,
        tip,
        base,
    ] = l.outline.map(f64::from);
    let card = Herbs {
        seed: 61,
        variants: PLANTS,
        texels: TEXELS,
        stems: 1,
        // They lie at three quarters of their width and two thirds of a box.
        leaves: (COVERED / (0.5 * long * wide)).clamp(8.0, 160.0) as u32,
        fallen: true,
        length: f64::from(long),
        width: f64::from(wide / long),
        droop: 0.0,
        outline: LeafOutline {
            lobes: lobes as u32,
            lobe_depth,
            lobe_round,
            vein_angle,
            teeth: teeth as u32,
            tooth_depth,
            widest,
            tip,
            base,
        },
        spike: 0.0,
        petals: 0,
        leaf_color: [1.0, 1.0, 1.0],
        spike_color: [0.74, 0.5, 0.42],
    };
    [
        card,
        Herbs {
            seed: 67,
            leaves: card.leaves * 2 / 3,
            leaf_color: [0.88, 0.74, 0.62],
            spike_color: [0.46, 0.36, 0.36],
            ..card
        },
    ]
}

/// Strews over each of `terrains` what the trees that stand have shed.
pub(crate) fn lay(rs: &mut RenderState, terrains: &[usize]) {
    // A stylised look draws no litter.
    if rs.scene.look.stylise.is_active() {
        return;
    }
    let calendar = rs.scene.atmosphere.leaves;
    for (species, mesh) in rs.scene.shedding() {
        let Some(f) = rs.scene.mesh_foliage(mesh) else {
            continue;
        };
        let season = f.season;
        let (share, color) = lies(&season, season.drawn(f.albedo), calendar);
        let held = rs.scene.world.sheds.iter().position(|s| *s == species);
        // One whose leaves hang yet takes no place from another.
        if share <= 0.0 {
            continue;
        }
        let at = match held {
            Some(at) => at,
            None if rs.scene.world.sheds.len() < SPECIES => {
                let [drawn] = pictures(&mut rs.scene, [&cards(&season)], || {
                    crate::present::extract::waiting(&mut rs.backend);
                });
                rs.terrain.litter.pictures.push(drawn);
                rs.scene.world.sheds.push(species);
                rs.scene.world.sheds.len() - 1
            }
            None => continue,
        };
        let grass = Grass {
            layers: 0,
            fallen: Some(at as u32),
            undergrowth: true,
            density: CARDS * share * season.litter.amount,
            height: CARD,
            height_variation: 0.35,
            width: CARD,
            curve: 0.0,
            lean: 5.0,
            // In drifts, with gaps between them.
            noise_scale: 1.7,
            noise_threshold: 0.4,
            clump_lean: 0.0,
            sway: 0.0,
            flutter: 0.0,
            seasonal: false,
            dryness: 0.0,
            roughness: 0.9,
            translucency: 0.2,
            base_color: color,
            tip_color: color,
            texture: rs.terrain.litter.pictures.get(at).copied(),
            variants: 2 * PLANTS,
            // Off the water, thin where wheels run and off what is steep.
            water_depth: [f32::MIN, 0.0],
            road: [-0.5, 1000.0],
            road_fade: 1.2,
            slope: [0.0, 32.0],
            slope_fade: 16.0,
            seed: 7919 * (at as u32 + 11),
            ..Grass::default()
        };
        for &terrain in terrains {
            rs.scene
                .world
                .grass
                .push(og_render::GrassDraw { terrain, grass });
            rs.ids.grass.push(rs.ids.terrains[terrain]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without a calendar only leaves painted in autumn colours fall; by one,
    /// what they are painted says nothing. An evergreen sheds in neither.
    #[test]
    fn leaves_fall_where_it_is_autumn_for_them() {
        let oak = LeafSeason {
            season: 1.0,
            ..LeafSeason::EVERGREEN
        };
        let (green, amber) = (Vec3::new(0.05, 0.075, 0.015), Vec3::new(0.16, 0.1, 0.02));
        assert_eq!(lies(&oak, green, None).0, 0.0);
        assert_eq!(lies(&oak, amber, None), (1.0, dried(amber)));
        assert_eq!(lies(&LeafSeason::EVERGREEN, amber, None).0, 0.0);
        let climate = og_env::season::Climate {
            mean: 10.0,
            range: 20.0,
            day_range: 8.0,
        };
        let on = |day| {
            Some(LeafCalendar {
                year: og_env::season::leaf_year(&climate),
                day,
            })
        };
        assert_eq!(lies(&oak, amber, on(190.0)).0, 0.0);
        let (share, color) = lies(&oak, green, on(330.0));
        assert!(share > 0.8 && color.x > color.y, "{share} {color}");
    }
}
