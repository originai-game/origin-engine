//! og.Grass (og-render's `blades.rs`: blades generated on the GPU over a
//! terrain's grass layer) on the island's meadow: `vegetation-grass`, with
//! `@mid`, `@far`, `@backlit` and `@cards`.

use crate::registry::GfxScene;
use crate::review::terrain::island::camera_at;
use crate::review::terrain::meadow::{MEADOW_EYE, View, island_view};
use crate::stage::island::island_height;
use glam::Vec3;
use og_render::{ColorSpace, DirectionalLight, Grass, GrassDraw};

/// The ground's height on the island under `(x, z)`.
fn ground(x: f32, z: f32) -> f32 {
    island_height(x, z)
}

/// `vegetation-grass`: a default og.Grass (a zero-value og.Grass is a
/// meadow) over the island's grass layer, casting into the first cascade,
/// at eye height on the meadow: curved blades in clumps, dark at their
/// roots, bright and some dry at their tips, the boulders' and the blades'
/// own shadows on them, the full-detail blades of the nearest ring.
pub fn grass(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = island_view(View::Near)?;
    scene.world.grass.push(GrassDraw {
        terrain: 0,
        grass: Grass {
            ..Default::default()
        },
    });
    g.scene = scene;
    Ok(())
}

/// `vegetation-grass@mid`: 12 m up across 100 m of meadow: thinner, wider
/// blades past 30 m, the ground between them grass-coloured, no ring where
/// the blades' levels of detail change.
pub fn mid(g: &mut GfxScene) -> Result<(), String> {
    let (x, z) = (MEADOW_EYE.x, MEADOW_EYE.y);
    g.scene.frame.camera = camera_at(
        Vec3::new(x, ground(x, z) + 12.0, z),
        Vec3::new(x - 30.0, ground(x - 30.0, z - 90.0) + 2.0, z - 90.0),
    );
    Ok(())
}

/// `vegetation-grass@far`: 40 m up towards the mountains: the meadow reads
/// as grass to the slopes with no seam where its blades end (150 m), only
/// rock and snow above.
pub fn far(g: &mut GfxScene) -> Result<(), String> {
    let (x, z) = (MEADOW_EYE.x, MEADOW_EYE.y);
    g.scene.frame.camera = camera_at(
        Vec3::new(x, ground(x, z) + 40.0, z + 40.0),
        Vec3::new(-110.0, ground(-110.0, 60.0) + 10.0, 60.0),
    );
    Ok(())
}

/// `vegetation-grass@backlit`: at eye height into a low, warm late
/// afternoon sun (west, 12° up, over the meadow where no ridge stands in
/// its way), its disc just in frame: the blades glow yellow-green where it
/// shines through them, their edges brightest.
pub fn backlit(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    // The sun 12° up: the air reddens it.
    let sun = Vec3::new(-0.978, 0.208, 0.0).normalize();
    let shadows = scene.lighting.light;
    crate::stage::light::physical_light_under(scene, sun);
    scene.lighting.light = DirectionalLight {
        max_shadow_distance: shadows.max_shadow_distance,
        cast_shadows: shadows.cast_shadows,
        ..scene.lighting.light
    };
    let (x, z) = (MEADOW_EYE.x, MEADOW_EYE.y);
    scene.frame.camera = camera_at(
        Vec3::new(x, ground(x, z) + 1.2, z),
        Vec3::new(x - 30.0, ground(x - 30.0, z - 5.0) + 0.6, z - 5.0),
    );
    Ok(())
}

/// The herbs' atlas: four tiles side by side, each 64 by 256 with its root
/// along the bottom edge (a broad leaf, a yellow flower on its stalk, a
/// fan of three leaflets, a violet spike), cut out by their alpha.
fn herbs(u: f32, v: f32) -> [u8; 4] {
    let tile = (u * 4.0).floor().min(3.0);
    // Across the tile from its middle (-0.5..0.5) and up it from the root.
    let (x, t) = (u * 4.0 - tile - 0.5, 1.0 - v);
    let within = |cx: f32, ct: f32, rx: f32, rt: f32| {
        ((x - cx) / rx).powi(2) + ((t - ct) / rt).powi(2) < 1.0
    };
    let stalk = |top: f32| x.abs() < 0.045 && t < top;
    let (leaf, bloom) = match tile as u32 {
        0 => (within(0.0, 0.5, 0.4, 0.5), false),
        1 => (stalk(0.75), within(0.0, 0.82, 0.3, 0.13)),
        2 => (
            stalk(0.55)
                || within(0.0, 0.76, 0.17, 0.22)
                || within(-0.26, 0.6, 0.2, 0.15)
                || within(0.26, 0.6, 0.2, 0.15),
            false,
        ),
        _ => (
            stalk(0.5),
            (0..5).any(|k| {
                within(
                    0.1 * (k % 2) as f32 - 0.05,
                    0.52 + 0.1 * k as f32,
                    0.16,
                    0.07,
                )
            }),
        ),
    };
    // The rib of a leaf lighter, a bloom in its own colour; the texels
    // cut away keep the leaf's green, so no dark rim filters in.
    let green = [58.0 + 60.0 * t, 118.0 + 50.0 * t, 40.0 + 20.0 * t];
    let rgb = match (bloom, tile as u32) {
        (true, 1) => [236.0, 196.0, 48.0],
        (true, _) => [150.0, 110.0, 210.0],
        _ if x.abs() < 0.03 => green.map(|c| c + 30.0),
        _ => green,
    };
    let alpha = if leaf || bloom { 255 } else { 0 };
    [rgb[0] as u8, rgb[1] as u8, rgb[2] as u8, alpha]
}

/// `vegetation-grass@cards`: three og.Grass over the one meadow, each
/// cover a layer of its own: the default sward everywhere, reeds (plain
/// blades as wide at their tips as 0.4 of their roots, crossed) in their
/// patches, and herbs in others: crossed cards cut from a four-tile atlas,
/// one tile to a clump, white so the atlas shows as painted. 2 m up across
/// 20 m: each tile's outline whole and unbled into its neighbour's, the
/// cards full from every side, the patches fraying into the sward, the
/// ground between the blades in the same tones.
pub fn cards(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    let atlas = scene.add_texture(crate::stage::textures::texture(
        256,
        ColorSpace::Srgb,
        herbs,
    ));
    scene.world.grass.push(GrassDraw {
        terrain: 0,
        grass: Grass {
            noise_scale: 9.0,
            noise_threshold: 0.55,
            density: 70.0,
            height: 0.95,
            width: 0.03,
            tip_width: 0.4,
            crossed: true,
            curve: 0.2,
            tip_color: Vec3::new(0.3, 0.42, 0.16),
            seed: 7,
            ..Default::default()
        },
    });
    scene.world.grass.push(GrassDraw {
        terrain: 0,
        grass: Grass {
            noise_scale: 6.0,
            noise_threshold: 0.5,
            density: 45.0,
            height: 0.42,
            height_variation: 0.3,
            width: 0.13,
            crossed: true,
            curve: 0.1,
            clump_size: 0.5,
            tufts: 0.4,
            base_color: Vec3::ONE,
            tip_color: Vec3::ONE,
            dry_color: Vec3::ONE,
            dryness: 0.0,
            texture: Some(atlas),
            variants: 4,
            variant_by_clump: true,
            seed: 3,
            ..Default::default()
        },
    });
    let (x, z) = (MEADOW_EYE.x, MEADOW_EYE.y);
    scene.frame.camera = camera_at(
        Vec3::new(x, ground(x, z) + 2.0, z),
        Vec3::new(x - 8.0, ground(x - 8.0, z - 12.0) + 0.2, z - 12.0),
    );
    Ok(())
}
