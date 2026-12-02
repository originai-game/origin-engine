//! og.Grass (og-render's `blades.rs`: blades generated on the GPU over a
//! terrain's grass layer) on the island's meadow: `vegetation-grass`, with
//! `@mid`, `@far` and `@backlit`.

use crate::registry::GfxScene;
use crate::review::terrain::island::camera_at;
use crate::review::terrain::meadow::{MEADOW_EYE, View, island_view};
use crate::stage::island::island_height;
use glam::Vec3;
use og_render::{DirectionalLight, Grass, GrassDraw};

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
