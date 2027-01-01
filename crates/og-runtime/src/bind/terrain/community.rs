//! What an og.GroundCover without a form grows: a meadow of several
//! species. Each is a field of its own, so each keeps to its own ground
//! (damp, dry, under trees, off the roads) and its own patches, inside
//! what the cover asks for.

use crate::host::wire::record;
use glam::Vec3;
use og_render::{Grass, RenderScene, TextureHandle};
use og_shape::generators::plant::{Herbs, LeafOutline, herb_cards};

/// Plants drawn of each herb.
pub(super) const PLANTS: u32 = 3;
pub(super) const TEXELS: u32 = 256;

/// The pictures the meadow's herbs wear, one a field.
#[derive(Clone, Copy)]
pub(crate) struct Pictures {
    litter: TextureHandle,
    bents: TextureHandle,
    low: TextureHandle,
    tall: TextureHandle,
    flowers: TextureHandle,
    shade: TextureHandle,
}

const LEAF: LeafOutline = LeafOutline {
    lobes: 0,
    lobe_depth: 0.0,
    lobe_round: 0.5,
    vein_angle: 45.0,
    teeth: 0,
    tooth_depth: 0.0,
    widest: 0.4,
    tip: 0.7,
    base: 0.5,
};
const HERB: Herbs = Herbs {
    seed: 0,
    variants: PLANTS,
    texels: TEXELS,
    stems: 0,
    leaves: 16,
    fallen: false,
    drawn: false,
    length: 0.5,
    width: 0.5,
    droop: 0.5,
    outline: LEAF,
    spike: 0.0,
    petals: 0,
    leaf_color: [1.0; 3],
    spike_color: [1.0; 3],
};
const GREEN: [f64; 3] = [0.125, 0.195, 0.055];

/// Needles, bits of bark and the twigs that came down with them: what lies
/// under any trees. The leaves of those that shed lie over it
/// ([`super::litter`]).
const LITTER: [Herbs; 2] = [
    Herbs {
        seed: 49,
        stems: 7,
        leaves: 190,
        fallen: true,
        drawn: false,
        length: 0.2,
        width: 0.085,
        leaf_color: [0.27, 0.155, 0.075],
        spike_color: [0.15, 0.09, 0.05],
        ..HERB
    },
    Herbs {
        seed: 51,
        stems: 10,
        leaves: 150,
        fallen: true,
        drawn: false,
        length: 0.15,
        width: 0.13,
        leaf_color: [0.22, 0.14, 0.08],
        spike_color: [0.12, 0.08, 0.05],
        ..HERB
    },
];
/// Bents and fescues gone to seed.
const BENTS: [Herbs; 1] = [Herbs {
    seed: 21,
    stems: 7,
    leaves: 60,
    length: 0.6,
    width: 0.028,
    droop: 0.45,
    spike: 0.24,
    leaf_color: [0.34, 0.33, 0.14],
    spike_color: [0.46, 0.34, 0.18],
    ..HERB
}];
/// Clover, silverweed and plantain.
const LOW: [Herbs; 3] = [
    Herbs {
        seed: 5,
        leaves: 34,
        length: 0.24,
        width: 0.95,
        droop: 0.3,
        outline: LeafOutline {
            widest: 0.6,
            tip: 0.0,
            base: 0.2,
            ..LEAF
        },
        ..HERB
    },
    Herbs {
        seed: 7,
        leaves: 14,
        length: 0.85,
        droop: 0.7,
        outline: LeafOutline {
            lobes: 7,
            lobe_depth: 0.8,
            lobe_round: 0.3,
            vein_angle: 60.0,
            ..LEAF
        },
        ..HERB
    },
    Herbs {
        seed: 27,
        leaves: 13,
        length: 0.8,
        width: 0.3,
        droop: 0.6,
        ..HERB
    },
];
/// Dock in seed and nettles.
const TALL: [Herbs; 2] = [
    Herbs {
        seed: 13,
        stems: 3,
        leaves: 20,
        length: 0.42,
        width: 0.3,
        droop: 0.7,
        spike: 0.42,
        leaf_color: GREEN,
        spike_color: [0.2, 0.085, 0.045],
        ..HERB
    },
    Herbs {
        seed: 9,
        stems: 4,
        leaves: 44,
        length: 0.32,
        width: 0.6,
        droop: 0.7,
        outline: LeafOutline {
            teeth: 12,
            tooth_depth: 0.25,
            tip: 0.8,
            base: 0.0,
            ..LEAF
        },
        leaf_color: GREEN,
        ..HERB
    },
];
/// Loosestrife, goldenrod and meadowsweet.
const FLOWERS: [Herbs; 3] = [
    Herbs {
        seed: 11,
        stems: 4,
        leaves: 50,
        length: 0.26,
        width: 0.24,
        spike: 0.3,
        leaf_color: GREEN,
        spike_color: [0.34, 0.1, 0.27],
        ..HERB
    },
    Herbs {
        seed: 31,
        stems: 5,
        leaves: 44,
        length: 0.24,
        width: 0.24,
        spike: 0.2,
        leaf_color: GREEN,
        spike_color: [0.55, 0.36, 0.04],
        ..HERB
    },
    Herbs {
        seed: 33,
        stems: 4,
        leaves: 30,
        length: 0.34,
        spike: 0.16,
        outline: LeafOutline {
            lobes: 5,
            lobe_depth: 0.6,
            lobe_round: 0.3,
            vein_angle: 55.0,
            ..LEAF
        },
        leaf_color: GREEN,
        spike_color: [0.58, 0.54, 0.4],
        ..HERB
    },
];
/// Lobed and broad leaves of a wood's floor.
const SHADE: [Herbs; 2] = [
    Herbs {
        seed: 35,
        leaves: 22,
        length: 0.3,
        width: 0.85,
        droop: 0.4,
        outline: LeafOutline {
            lobes: 3,
            tip: 0.1,
            base: 0.2,
            widest: 0.55,
            ..LEAF
        },
        ..HERB
    },
    Herbs {
        seed: 37,
        leaves: 12,
        length: 0.62,
        width: 0.5,
        droop: 0.6,
        ..HERB
    },
];

/// The open flowers of a drawn meadow: a few large blooms to a plant, white,
/// yellow and blue.
const BLOOMS: [Herbs; 3] = [
    Herbs {
        seed: 61,
        stems: 6,
        leaves: 12,
        length: 0.3,
        width: 0.2,
        spike: 0.085,
        petals: 7,
        leaf_color: GREEN,
        spike_color: [0.9, 0.88, 0.78],
        ..HERB
    },
    Herbs {
        seed: 63,
        stems: 5,
        leaves: 12,
        length: 0.3,
        width: 0.24,
        spike: 0.08,
        petals: 5,
        leaf_color: GREEN,
        spike_color: [0.95, 0.68, 0.06],
        ..HERB
    },
    Herbs {
        seed: 67,
        stems: 6,
        leaves: 12,
        length: 0.3,
        width: 0.2,
        spike: 0.085,
        petals: 5,
        leaf_color: GREEN,
        spike_color: [0.24, 0.32, 0.9],
        ..HERB
    },
];
/// The broad-leaved bushes among its grass.
const BUSHES: [Herbs; 2] = [
    Herbs {
        seed: 71,
        stems: 13,
        leaves: 150,
        length: 0.15,
        width: 0.75,
        droop: 0.35,
        ..HERB
    },
    Herbs {
        seed: 73,
        stems: 11,
        leaves: 110,
        length: 0.18,
        width: 0.68,
        droop: 0.5,
        ..HERB
    },
];

/// The pictures a drawn meadow's plants wear.
#[derive(Clone, Copy)]
pub(crate) struct Drawn {
    blooms: TextureHandle,
    bushes: TextureHandle,
}

impl Drawn {
    pub(crate) fn draw(scene: &mut RenderScene, waiting: impl FnMut()) -> Drawn {
        let [blooms, bushes] = pictures(scene, [&BLOOMS, &BUSHES], waiting);
        Drawn { blooms, bushes }
    }
}

/// A picture of each of `kinds`: its herbs side by side in one. An herb takes
/// a tenth of a second to draw, so all of them are drawn at once, `waiting`
/// asked every few milliseconds meanwhile.
pub(super) fn pictures<const N: usize>(
    scene: &mut RenderScene,
    kinds: [&[Herbs]; N],
    mut waiting: impl FnMut(),
) -> [TextureHandle; N] {
    let herbs = kinds.concat();
    let draw = || og_lanes::map(og_lanes::Site::Extract, &herbs, 1, herb_cards);
    #[cfg(not(target_arch = "wasm32"))]
    let mut drawn = std::thread::scope(|s| {
        let drawing = s.spawn(draw);
        while !drawing.is_finished() {
            waiting();
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        drawing
            .join()
            .unwrap_or_else(|e| std::panic::resume_unwind(e))
    });
    #[cfg(target_arch = "wasm32")]
    let mut drawn = {
        waiting();
        draw()
    };
    kinds.map(|herbs| {
        let rest = drawn.split_off(herbs.len());
        side_by_side(scene, &std::mem::replace(&mut drawn, rest))
    })
}

fn side_by_side(scene: &mut RenderScene, each: &[Vec<u8>]) -> TextureHandle {
    let row = (PLANTS * TEXELS * 4) as usize;
    let rgba = (0..TEXELS as usize)
        .flat_map(|y| each.iter().flat_map(move |p| &p[y * row..(y + 1) * row]))
        .copied()
        .collect();
    scene.add_texture(og_render::TextureData {
        width: PLANTS * TEXELS * each.len() as u32,
        height: TEXELS,
        rgba,
        color_space: og_render::ColorSpace::Srgb,
        mips: og_render::Mips::Cutout { tiles: 1 },
    })
}

impl Pictures {
    pub(crate) fn draw(scene: &mut RenderScene, waiting: impl FnMut()) -> Pictures {
        let all: [&[Herbs]; 6] = [&LITTER, &BENTS, &LOW, &TALL, &FLOWERS, &SHADE];
        let [litter, bents, low, tall, flowers, shade] = pictures(scene, all, waiting);
        Pictures {
            litter,
            bents,
            low,
            tall,
            flowers,
            shade,
        }
    }
}

/// The part of `asked` that `own` holds too, and the fade of whichever
/// bounds it.
fn within(asked: ([f32; 2], f32), own: ([f32; 2], f32)) -> ([f32; 2], f32) {
    let ([a, b], [c, d]) = (asked.0, own.0);
    let both = [a.max(c), b.min(d)];
    (both, if both == own.0 { own.1 } else { asked.1 })
}

/// A field of crossed cards, each a picture of one of `kinds` herbs.
fn card(texture: TextureHandle, kinds: usize) -> Grass {
    Grass {
        texture: Some(texture),
        variants: PLANTS * kinds as u32,
        variant_by_clump: kinds > 1,
        crossed: true,
        curve: 0.3,
        lean: 0.3,
        stiffness: 0.7,
        height_variation: 0.5,
        dryness: 0.0,
        shade: [0.0, 0.5],
        shade_fade: 0.3,
        ..Grass::default()
    }
}

/// `g` as painted, darker towards the roots.
fn painted(g: Grass) -> Grass {
    Grass {
        base_color: Vec3::splat(0.45),
        tip_color: Vec3::ONE,
        ..g
    }
}

/// The meadow under a stylised look: one even sward dense enough to read as a
/// single surface, and gathered in patches over it, never sown evenly, tall
/// tufts, drifts of flowers of one kind each, and low bushes.
pub(crate) fn drawn(v: &record::GroundCover, rules: Grass, p: Drawn) -> Vec<Grass> {
    let species = [
        (
            0,
            Grass {
                density: 340.0,
                height: 0.5,
                height_variation: 0.3,
                width: 0.026,
                curve: 0.6,
                lean: 0.35,
                clump_size: 2.4,
                clump_lean: 0.0,
                tufts: 0.0,
                base_color: Vec3::new(0.065, 0.17, 0.04),
                tip_color: Vec3::new(0.3, 0.5, 0.115),
                dry_color: Vec3::new(0.55, 0.5, 0.2),
                dryness: 0.05,
                translucency: 0.7,
                ..Grass::default()
            },
        ),
        (
            1,
            Grass {
                undergrowth: true,
                density: 60.0,
                height: 0.95,
                height_variation: 0.45,
                width: 0.044,
                curve: 0.75,
                lean: 0.3,
                clump_size: 1.5,
                clump_lean: 0.8,
                tufts: 0.8,
                noise_scale: 15.0,
                noise_threshold: 0.54,
                base_color: Vec3::new(0.02, 0.075, 0.03),
                tip_color: Vec3::new(0.12, 0.27, 0.065),
                dryness: 0.05,
                translucency: 0.7,
                shade: [0.0, 0.6],
                shade_fade: 0.3,
                ..Grass::default()
            },
        ),
        (
            2,
            Grass {
                undergrowth: true,
                density: 9.0,
                height: 0.7,
                height_variation: 0.3,
                width: 0.32,
                clump_size: 6.0,
                noise_scale: 12.0,
                noise_threshold: 0.54,
                ..painted(card(p.blooms, BLOOMS.len()))
            },
        ),
        (
            3,
            Grass {
                undergrowth: true,
                density: 0.7,
                height: 1.0,
                height_variation: 0.35,
                width: 1.2,
                clump_size: 4.5,
                clump_lean: 0.5,
                tufts: 0.85,
                noise_scale: 26.0,
                noise_threshold: 0.5,
                base_color: Vec3::new(0.012, 0.045, 0.015),
                tip_color: Vec3::new(0.075, 0.18, 0.035),
                ..card(p.bushes, BUSHES.len())
            },
        ),
    ];
    placed(v, &rules, species)
}

/// The meadow's fields inside the cover `v`, whose own rules `rules` holds.
pub(crate) fn fields(v: &record::GroundCover, rules: Grass, p: Pictures) -> Vec<Grass> {
    // The dry ground's patches, which its grass and its bents share.
    let dry = Grass {
        noise_scale: 9.0,
        noise_threshold: 0.54,
        moisture: [0.0, 0.6],
        moisture_fade: 0.08,
        ..Grass::default()
    };
    let species = [
        // Taller grass in patches of its own.
        Grass {
            density: 300.0,
            leaves: 2,
            height: 0.5,
            height_variation: 0.75,
            dryness: 0.35,
            tufts: 0.2,
            noise_scale: 6.0,
            noise_threshold: 0.44,
            shade: [0.0, 0.55],
            shade_fade: 0.3,
            ..Grass::default()
        },
        // Fescue gone to straw.
        Grass {
            density: 260.0,
            leaves: 2,
            height: 0.38,
            width: 0.01,
            tufts: 0.3,
            clump_size: 0.6,
            base_color: Vec3::new(0.1, 0.095, 0.035),
            tip_color: Vec3::new(0.4, 0.35, 0.155),
            shade: [0.0, 0.4],
            shade_fade: 0.2,
            ..dry
        },
        Grass {
            density: 9.0,
            height: 0.72,
            width: 0.5,
            clump_size: 0.9,
            stiffness: 0.35,
            noise_scale: dry.noise_scale,
            noise_threshold: dry.noise_threshold,
            moisture: dry.moisture,
            moisture_fade: dry.moisture_fade,
            ..painted(card(p.bents, BENTS.len()))
        },
        Grass {
            undergrowth: true,
            roughness: 0.95,
            density: 26.0,
            height: 0.16,
            width: 0.21,
            clump_size: 1.2,
            noise_scale: 3.0,
            noise_threshold: 0.4,
            base_color: Vec3::new(0.045, 0.075, 0.022),
            tip_color: Vec3::new(0.16, 0.25, 0.07),
            ..card(p.low, LOW.len())
        },
        Grass {
            density: 9.0,
            height: 0.75,
            width: 0.5,
            clump_size: 2.2,
            noise_scale: 9.0,
            noise_threshold: 0.6,
            moisture: [0.62, 1.0],
            moisture_fade: 0.08,
            road: [0.4, 16.0],
            ..painted(card(p.tall, TALL.len()))
        },
        Grass {
            density: 6.0,
            height: 0.62,
            width: 0.42,
            clump_size: 3.0,
            noise_scale: 11.0,
            noise_threshold: 0.62,
            road: [0.4, 16.0],
            ..painted(card(p.flowers, FLOWERS.len()))
        },
        Grass {
            undergrowth: true,
            roughness: 0.95,
            density: 16.0,
            height: 0.18,
            height_variation: 0.65,
            width: 0.23,
            clump_size: 1.6,
            noise_scale: 4.0,
            noise_threshold: 0.42,
            base_color: Vec3::new(0.04, 0.07, 0.022),
            tip_color: Vec3::new(0.14, 0.225, 0.065),
            shade: [0.35, 1.0],
            shade_fade: 0.2,
            ..card(p.shade, SHADE.len())
        },
        // The wood's floor: needles and twigs, and moss in patches.
        Grass {
            undergrowth: true,
            roughness: 0.95,
            density: 55.0,
            height: 0.32,
            height_variation: 0.4,
            width: 0.32,
            crossed: false,
            curve: 0.0,
            lean: 9.0,
            clump_lean: 0.0,
            sway: 0.0,
            flutter: 0.0,
            seasonal: false,
            shade: [0.3, 1.0],
            shade_fade: 0.25,
            base_color: Vec3::ONE,
            tip_color: Vec3::ONE,
            ..card(p.litter, LITTER.len())
        },
        Grass {
            undergrowth: true,
            roughness: 0.95,
            density: 700.0,
            leaves: 3,
            height: 0.045,
            height_variation: 0.7,
            width: 0.014,
            clump_size: 0.35,
            tufts: 0.25,
            sway: 0.0,
            dryness: 0.2,
            noise_scale: 2.5,
            noise_threshold: 0.5,
            base_color: Vec3::new(0.035, 0.045, 0.01),
            tip_color: Vec3::new(0.2, 0.24, 0.05),
            seasonal: false,
            shade: [0.35, 1.0],
            shade_fade: 0.25,
            ..Grass::default()
        },
        // The turf in what the others leave, close enough to hide the soil.
        Grass {
            undergrowth: true,
            roughness: 0.95,
            density: 750.0,
            leaves: 3,
            height: 0.16,
            height_variation: 0.6,
            width: 0.014,
            clump_size: 0.6,
            tufts: 0.25,
            dryness: 0.35,
            base_color: Vec3::new(0.05, 0.075, 0.022),
            tip_color: Vec3::new(0.25, 0.34, 0.1),
            shade: [0.0, 0.75],
            shade_fade: 0.25,
            ..Grass::default()
        },
    ];
    // Which patches each keeps to: the straw and the bents share theirs.
    let patches = [1u32, 2, 2, 3, 4, 5, 6, 7, 8, 0];
    placed(v, &rules, patches.into_iter().zip(species))
}

/// `species`, each beside the patches it keeps to, inside the cover `v`. A
/// cover gathered into patches has all of them in its patches.
fn placed(
    v: &record::GroundCover,
    rules: &Grass,
    species: impl IntoIterator<Item = (u32, Grass)>,
) -> Vec<Grass> {
    species
        .into_iter()
        .map(|(k, own)| {
            let gathered = v.patch_threshold > 0.0;
            let (water_depth, water_depth_fade) = within(
                (rules.water_depth, rules.water_depth_fade),
                ([f32::MIN, 0.0], 0.0),
            );
            let (shade, shade_fade) =
                within((rules.shade, rules.shade_fade), (own.shade, own.shade_fade));
            let (moisture, moisture_fade) = within(
                (rules.moisture, rules.moisture_fade),
                (own.moisture, own.moisture_fade),
            );
            let (road, road_fade) =
                within((rules.road, rules.road_fade), (own.road, own.road_fade));
            Grass {
                layers: rules.layers,
                edge: rules.edge,
                noise_scale: if gathered {
                    rules.noise_scale
                } else {
                    own.noise_scale
                },
                noise_threshold: if gathered {
                    rules.noise_threshold
                } else {
                    own.noise_threshold
                },
                // One seed, one set of patches.
                seed: if gathered {
                    rules.seed
                } else {
                    rules.seed.wrapping_add(k * 7919)
                },
                color_variation: rules.color_variation,
                seasonal: rules.seasonal && own.seasonal,
                density_map: rules.density_map,
                slope: rules.slope,
                slope_fade: rules.slope_fade,
                water_depth,
                water_depth_fade,
                shade,
                shade_fade,
                moisture,
                moisture_fade,
                road,
                road_fade,
                ..own
            }
        })
        .filter(|g| {
            [g.water_depth, g.shade, g.moisture, g.road]
                .iter()
                .all(|[lo, hi]| lo <= hi)
        })
        .collect()
}
