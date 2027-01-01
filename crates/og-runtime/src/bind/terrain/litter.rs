//! The leaves that lie under the trees a file.scatter stands, of every
//! species that sheds: its own leaves in its own colours, as many as its
//! year has brought down, on whatever ground they fall on. And what of them
//! comes down now.

use super::community::{PLANTS, TEXELS, pictures};
use crate::present::extract::RenderState;
use glam::Vec3;
use og_env::season::LeafYear;
use og_render::foliage::{LeafCalendar, LeafFall, LeafSeason};
use og_render::{Grass, MeshData, MeshHandle, TextureHandle, Vertex};
use og_shape::generators::plant::{Herbs, LeafOutline, leaf_margin};

/// The most species whose leaves lie apart: each is a field of its own on
/// every terrain. The first to stand are kept.
const SPECIES: usize = 4;
/// A card of strewn leaves is so wide (m), and so many lie on a square metre
/// where they lie thickest.
const CARD: f32 = 0.3;
const CARDS: f32 = 64.0;
/// What part of a card its leaves cover.
const COVERED: f32 = 0.62;
/// Under a stylised look petals lie in even patches, of cards so wide (m), so
/// many on a square metre where they lie thickest, half of them of a few petals
/// apart, and a petal is drawn so much larger than it is.
const PATCH: f32 = 0.5;
const PATCHES: f32 = 16.0;
const BOLD: f32 = 2.0;
/// How many petals fall for a leaf that does, how heavy one is for its face
/// against a leaf and how much light it lets through.
const PETALS: [f32; 3] = [40.0, 0.2, 0.6];
/// The brightest channel of a leaf that lies dry (linear): it pales as it
/// loses its water, whatever its colour was.
const DRY: f32 = 0.42;
/// A dead leaf's colour (linear), as foliage_season.wgsl's.
const DEAD: Vec3 = Vec3::new(0.19, 0.08, 0.026);
/// A leaf's that has lain out a winter (linear).
const LEACHED: Vec3 = Vec3::new(0.135, 0.1, 0.07);

/// The pictures of what each of the world's `sheds` dropped.
#[derive(Default)]
pub(crate) struct Litter {
    /// Each with whether it was drawn for a stylised look.
    pictures: Vec<(TextureHandle, bool)>,
    /// A leaf of each.
    leaves: Vec<MeshHandle>,
}

/// A leaf of colour `c` once dry.
fn dried(c: Vec3) -> Vec3 {
    c * (DRY / c.max_element().max(1e-3))
}

/// How much of its leaves a species whose drawn leaves are of colour
/// `drawn` has on the ground, and their colour.
fn lies(s: &LeafSeason, drawn: Vec3, calendar: Option<LeafCalendar>) -> (f32, Vec3) {
    if s.bloom > 0.0 {
        // Petals lie as they fell. In steps, as leaves do.
        return ((petals(s, calendar)[0] * 16.0).round() / 16.0, drawn);
    }
    let Some(LeafCalendar { year, day }) = calendar else {
        // Without a calendar its leaves are what they are painted: those in
        // their autumn colours are falling.
        let turned = ((drawn.x / drawn.y.max(1e-4) - 0.95) / 0.3).clamp(0.0, 1.0);
        return (turned * s.season, dried(drawn));
    };
    let [share, browned, leached] = LeafYear::litter(&year, og_env::season::wrap(day - s.shift));
    let fresh = 0.5 * (Vec3::from(s.autumn_color) + Vec3::from(s.autumn_color2));
    // In steps, so that a field is strewn anew some dozen times a year.
    let step = |v: f32| (v * 16.0).round() / 16.0;
    let brown = (0.65 * dried(DEAD)).lerp(LEACHED, step(leached));
    (
        step(share) * s.season,
        dried(fresh).lerp(brown, step(browned)),
    )
}

/// What lies of a flowering species' petals and how fast they fall
/// ([`LeafYear::petals`]); without a calendar it stands in full flower, and
/// some are down.
fn petals(s: &LeafSeason, calendar: Option<LeafCalendar>) -> [f32; 2] {
    calendar.map_or([0.5, 0.6], |c| {
        c.year
            .petals(og_env::season::wrap(c.day - s.shift), s.bloom)
    })
}

/// What share of its leaves comes down today, against the day most do, and
/// between which colours they are ([`lies`]'s arguments).
fn falls(s: &LeafSeason, drawn: Vec3, calendar: Option<LeafCalendar>) -> (f32, [Vec3; 2]) {
    if s.bloom > 0.0 {
        let pale = drawn.lerp(Vec3::splat(drawn.max_element()), 0.5);
        return (petals(s, calendar)[1], [drawn, pale]);
    }
    let Some(LeafCalendar { year, day }) = calendar else {
        return (lies(s, drawn, None).0, [drawn, drawn.lerp(DEAD, 0.4)]);
    };
    (
        year.falling(og_env::season::wrap(day - s.shift)) * s.season,
        [
            Vec3::from(s.autumn_color),
            Vec3::from(s.autumn_color2).lerp(DEAD, 0.5),
        ],
    )
}

/// A species' outline.
fn outline(s: &LeafSeason) -> LeafOutline {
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
    ] = s.litter.outline.map(f64::from);
    LeafOutline {
        lobes: lobes as u32,
        lobe_depth,
        lobe_round,
        vein_angle,
        teeth: teeth as u32,
        tooth_depth,
        widest,
        tip,
        base,
    }
}

/// One leaf of a species a metre long ([`LeafFall::mesh`]): cupped about its
/// midrib and drooping to its ends, as it dries, its midrib pale.
fn leaf(s: &LeafSeason) -> MeshData {
    // A petal is a few pixels, and thousands are in the air.
    let rows = if s.bloom > 0.0 { 5 } else { 24 };
    let [long, wide] = s.litter.size.map(f64::from);
    let half = leaf_margin(&outline(s), wide / long.max(1e-3), rows);
    let mut m = MeshData::default();
    for side in [1.0f32, -1.0] {
        let first = m.vertices.len() as u32;
        for (j, half) in half.iter().enumerate() {
            let along = j as f32 / rows as f32;
            let x = along - 0.5;
            for across in [-1.0f32, 0.0, 1.0] {
                let z = across * (*half as f32).max(0.006);
                // Up at its sides, down at its ends.
                let normal = side * Vec3::new(0.8 * x, 1.0, -0.45 * across).normalize();
                let pale = if across == 0.0 { 1.15 } else { 0.9 };
                m.vertices.push(Vertex {
                    position: [x, 0.45 * z.abs() - 0.4 * x * x, z],
                    normal: normal.to_array(),
                    uv: [along, 0.5 + z],
                    color: [pale, pale, pale, 1.0],
                    ..Vertex::default()
                });
            }
        }
        for j in 0..rows as u32 {
            for i in 0..2 {
                let [a, b] = [first + j * 3 + i, first + j * 3 + i + 1];
                let (c, d) = (a + 3, b + 3);
                m.indices.extend(if side > 0.0 {
                    [a, b, c, c, b, d]
                } else {
                    [a, c, b, c, d, b]
                });
            }
        }
    }
    m
}

/// A species' leaves strewn over cards, near white for its colour to tint.
fn cards(s: &LeafSeason) -> [Herbs; 2] {
    let [long, wide] = s.litter.size.map(|v| (v / CARD).clamp(0.04, 0.6));
    let card = Herbs {
        seed: 61,
        variants: PLANTS,
        texels: TEXELS,
        stems: 1,
        // They lie at three quarters of their width and two thirds of a box.
        leaves: (COVERED / (0.5 * long * wide)).clamp(8.0, 160.0) as u32,
        fallen: true,
        drawn: false,
        length: f64::from(long),
        width: f64::from(wide / long),
        droop: 0.0,
        outline: outline(s),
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

/// Petals as a drawn look strews them: heaps that close into one patch, and a
/// few apart, all of one colour.
fn patches(s: &LeafSeason) -> [Herbs; 2] {
    let [single, _] = cards(s);
    let apart = Herbs {
        drawn: true,
        stems: 0,
        leaves: 6,
        length: f64::from(BOLD * s.litter.size[0] / PATCH),
        ..single
    };
    let heap = Herbs {
        leaves: 90,
        length: 0.2,
        ..apart
    };
    [heap, apart]
}

/// Strews over each of `terrains` what the trees that stand have shed.
pub(crate) fn lay(rs: &mut RenderState, terrains: &[usize]) {
    rs.scene.world.leaf_falls.clear();
    // A stylised look strews no leaves, but petals.
    let stylised = rs.scene.look.stylise.is_active();
    let calendar = rs.scene.atmosphere.leaves;
    let still = |mesh: MeshHandle| LeafFall {
        mesh,
        length: 0.0,
        width: 0.0,
        colors: [Vec3::ZERO; 2],
        amount: 0.0,
        share: 0.0,
        weight: 1.0,
        translucency: 0.35,
    };
    let leaves = rs.terrain.litter.leaves.iter().copied();
    rs.scene.world.leaf_falls.extend(leaves.map(still));
    for (species, mesh) in rs.scene.shedding() {
        let Some(f) = rs.scene.mesh_foliage(mesh) else {
            continue;
        };
        let season = f.season;
        if stylised && season.bloom <= 0.0 {
            continue;
        }
        let drawn = season.drawn(f.albedo);
        let (share, color) = lies(&season, drawn, calendar);
        let held = rs.scene.world.sheds.iter().position(|s| *s == species);
        // One whose leaves hang yet takes no place from another.
        if share <= 0.0 && held.is_none() {
            continue;
        }
        let at = match held {
            Some(at) => at,
            None if rs.scene.world.sheds.len() < SPECIES => {
                let strewn = strewn(rs, &season, stylised);
                rs.terrain.litter.pictures.push((strewn, stylised));
                let leaf = rs.scene.add_mesh(leaf(&season));
                rs.terrain.litter.leaves.push(leaf);
                rs.scene.world.leaf_falls.push(still(leaf));
                rs.scene.world.sheds.push(species);
                rs.scene.world.sheds.len() - 1
            }
            None => continue,
        };
        let (falling, colors) = falls(&season, drawn, calendar);
        let [many, weight, translucency] = match season.bloom > 0.0 {
            true => PETALS,
            false => [1.0, 1.0, 0.35],
        };
        rs.scene.world.leaf_falls[at] = LeafFall {
            length: season.litter.size[0],
            width: season.litter.size[1],
            colors,
            amount: season.litter.amount * many,
            share: falling,
            weight,
            translucency,
            ..rs.scene.world.leaf_falls[at]
        };
        if share <= 0.0 {
            continue;
        }
        let (mut picture, drawn_so) = rs.terrain.litter.pictures[at];
        if drawn_so != stylised {
            rs.scene.remove_texture(picture);
            picture = strewn(rs, &season, stylised);
            rs.terrain.litter.pictures[at] = (picture, stylised);
        }
        // Drawn, they lie flat in patches apart, of a fuller colour than in
        // the air: against the ground a pale one is snow.
        let (color, [card, cards, lean, drift, gaps]) = if stylised {
            let full = color * color / color.max_element().max(1e-3);
            (full, [PATCH, PATCHES, 40.0, 3.0, 0.5])
        } else {
            (color, [CARD, CARDS, 5.0, 1.7, 0.4])
        };
        let grass = Grass {
            layers: 0,
            fallen: Some(at as u32),
            undergrowth: true,
            density: cards * share * season.litter.amount,
            height: card,
            height_variation: 0.35,
            width: card,
            curve: 0.0,
            lean,
            // In drifts, with gaps between them.
            noise_scale: drift,
            noise_threshold: gaps,
            clump_lean: 0.0,
            sway: 0.0,
            flutter: 0.0,
            seasonal: false,
            dryness: 0.0,
            roughness: 0.9,
            translucency: 0.2,
            base_color: color,
            tip_color: color,
            texture: Some(picture),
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

/// The picture of what a species sheds, on cards.
fn strewn(rs: &mut RenderState, season: &LeafSeason, stylised: bool) -> TextureHandle {
    let herbs = if stylised {
        patches(season)
    } else {
        cards(season)
    };
    let [strewn] = pictures(&mut rs.scene, [&herbs], || {
        crate::present::extract::waiting(&mut rs.backend);
    });
    strewn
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

        // A cherry's petals: in its spring, not with the leaves in autumn, and
        // where no calendar tells the day, since it then stands in flower.
        let cherry = LeafSeason {
            season: 1.0,
            bloom: 14.0,
            shift: -16.0,
            ..LeafSeason::EVERGREEN
        };
        let pink = Vec3::new(0.88, 0.7, 0.75);
        let falling = |day| falls(&cherry, pink, day).0;
        assert!(falling(on(93.0)) > 0.9 && falling(None) > 0.0);
        assert_eq!([falling(on(80.0)), falling(on(300.0))], [0.0; 2]);
        let (share, color) = lies(&cherry, pink, on(97.0));
        assert!(share > 0.8 && color == pink, "{share} {color}");
        assert_eq!(lies(&cherry, pink, on(300.0)).0, 0.0);
    }
}
