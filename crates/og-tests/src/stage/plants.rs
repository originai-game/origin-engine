//! Plants the cook grows (a checked `file.model` plant item, og-shape's
//! `plant`): og-tests' assets/plants, the plant kinds (each asset a `kind`
//! and nothing else, two with a colour of their own), cooked in a project
//! of their own, the oak, the pine and the shrub with their impostors; and
//! how a scene adds one: as placed models ([`Plant::place`], og.Model) or
//! as a model cover over a terrain ([`Plant::cover`], og.GroundCover with
//! og.CoverModel). Native only: the cook makes them as the scene is built.

use glam::Mat4;
use og_cook::runtime::Bundle;
use og_render::{
    Impostor, MaterialHandle, MeshHandle, RenderScene, ScatterDraw, StandardMaterial,
    TerrainScatter,
};
use std::path::PathBuf;
use std::sync::OnceLock;

/// The plants cooked once per process; each source owns its mesh options.
const PLANTS: [&str; 14] = [
    "oak",
    "pine",
    "bush",
    "daisy",
    "palm",
    "birch",
    "willow",
    "bamboo",
    "cactus",
    "fern",
    "reed",
    "tulip",
    "tulip-yellow",
    "birch-autumn",
];

/// The plants' project, cooked once per process.
fn cooked() -> Result<&'static PathBuf, String> {
    static ROOT: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    ROOT.get_or_init(|| {
        let mut files = Vec::new();
        for name in PLANTS {
            let file = format!("{name}.ts");
            let text = crate::stage::assets::asset(&format!("plants/{file}"))?;
            files.push((format!("content/plants/{file}"), text.into_owned()));
        }
        crate::stage::assets::cook("plants", files)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The cooked plants' bundle.
pub fn bundle() -> Result<Bundle, String> {
    Bundle::open(&cooked()?.join("cooked")).map_err(|e| e.to_string())
}

/// A cooked plant in a scene: its parts (the wood first) and its impostor
/// when it was cooked with one.
pub struct Plant {
    pub parts: Vec<(MeshHandle, MaterialHandle, Mat4)>,
    /// Per part, its mesh's coarser levels ([`ScatterDraw::lods`]): the
    /// cook's thinned leaves and simplified wood.
    pub levels: Vec<Levels>,
    pub level_materials: Vec<[Option<MaterialHandle>; og_render::SCATTER_LEVELS - 1]>,
    pub impostor: Option<Impostor>,
}

pub type Levels = og_render::ScatterLevels;

/// The cooked plant `name` added to `scene` as og-runtime adds a model.
pub fn plant(scene: &mut RenderScene, bundle: &Bundle, name: &str) -> Result<Plant, String> {
    let id = format!("base/plants/{name}");
    let model = bundle.load_model(&id).map_err(|e| format!("{id}: {e}"))?;
    let texture = |t: &str| {
        bundle
            .load_texture(t)
            .and_then(|t| t.to_texture_source(None))
            .map_err(|e| format!("{t}: {e}"))
    };
    let sources: Vec<_> = model
        .textures
        .iter()
        .map(|t| texture(&t.id))
        .collect::<Result<_, _>>()?;
    let (added, meshes) = model.add_to_cached(scene, &sources, None);
    let parts = added.parts;
    let level_materials = parts
        .iter()
        .map(|&(mesh, ..)| {
            let mut materials = [None; og_render::SCATTER_LEVELS - 1];
            if let Some(p) = meshes.iter().position(|&m| m == mesh) {
                for (to, level) in materials
                    .iter_mut()
                    .zip(model.primitives[p].lods.iter().skip(1))
                {
                    *to = level.material.map(|m| added.materials[m]);
                }
            }
            materials
        })
        .collect();
    // Each part's own levels, as og-runtime gives a scattered model whose
    // parts stand as made (terrain.rs `extract`).
    let coarser = model.add_lod_levels(scene);
    let levels = parts
        .iter()
        .map(|&(mesh, ..)| {
            let mut levels = Levels::default();
            let own = meshes.iter().position(|&m| m == mesh);
            for (to, &level) in levels.iter_mut().zip(own.iter().flat_map(|&p| &coarser[p])) {
                *to = Some(level);
            }
            levels
        })
        .collect();
    // The card, as og-runtime makes it (assets.rs `insert_model`).
    let impostor = match &model.impostor {
        Some(i) => {
            let albedo = scene.add_texture_source(texture(&i.albedo)?);
            let normal = scene.add_texture_source(texture(&i.normal)?);
            let atlas = match &i.material {
                Some(m) => Some(scene.add_texture_source(texture(m)?)),
                None => None,
            };
            let material = scene.add_standard_material(StandardMaterial {
                map: albedo.slot(),
                normalMap: normal.slot(),
                roughnessMap: atlas.map_or(0, |a| a.slot()),
                alphaTest: 0.5,
                side: 2,
                roughness: 0.85,
                ..Default::default()
            });
            Some(Impostor {
                material,
                grid: i.grid.clamp(2, og_render::MAX_IMPOSTOR_GRID),
                center: i.center,
                radius: i.radius,
                material_atlas: atlas.is_some(),
                front_depth: i.front_depth,
                below: i.below,
                trim: i.trim,
                error: i.error,
            })
        }
        None => None,
    };
    Ok(Plant {
        parts,
        levels,
        level_materials,
        impostor,
    })
}

/// Where a card's texel covers one pixel of the capture (720 rows, 50
/// degrees of them, the cook's 128 texel frame across the sphere): the
/// nearest a card is as sharp as its mesh, 12 radii here.
pub fn card_distance(impostor: Impostor) -> f32 {
    const ROWS: f32 = 720.0;
    const FRAME: f32 = 128.0;
    impostor.radius * ROWS / (FRAME * 25f32.to_radians().tan())
}

/// An og.GroundCover with an og.CoverModel at their defaults, as
/// og-runtime places its copies (bind/terrain/draw.rs `cover_placement`):
/// on layer 0, 0.02 copies a square metre, each its own tone (colour
/// variation 0.3), swaying as og.Wind blows. A scene sets what its subject
/// needs over it.
pub fn model_cover() -> TerrainScatter {
    TerrainScatter {
        density: 0.02,
        sway: 1.0,
        tint: [0.3, 0.0],
        ..TerrainScatter::default()
    }
}

impl Plant {
    /// Adds the plant at `at` as an og.Model does: each part an instance,
    /// swaying by `sway` in og.Wind (og.Model.sway; 0 still).
    pub fn place(&self, scene: &mut RenderScene, at: Mat4, sway: f32) {
        for &(mesh, material, local) in &self.parts {
            scene.add_instance(mesh, material, at * local);
            scene.objects.instances.last_mut().expect("added").sway = sway;
        }
    }

    /// Grows the plant over terrain `terrain` (an index into the scene's
    /// terrains) by `scatter`, as og-runtime makes an og.CoverModel's
    /// copies (bind/terrain/draw.rs `cover_model`): one `ScatterDraw` per
    /// part, the first placing the copy and the rest drawn `with` it, each
    /// with its cooked levels and the plant's impostor card.
    pub fn cover(
        &self,
        scene: &mut RenderScene,
        name: &str,
        terrain: usize,
        scatter: TerrainScatter,
    ) -> Result<(), String> {
        let first = scene.world.scatters.len();
        for (k, &(mesh, material, local)) in self.parts.iter().enumerate() {
            // A scatter draws a part as it is made: a grown plant's stand
            // at its origin (og-runtime skips a model whose nodes move
            // its parts and that has no impostor).
            if local != Mat4::IDENTITY {
                return Err(format!("{name}: a part is moved by its node"));
            }
            scene.world.scatters.push(ScatterDraw {
                id: 0,
                terrain,
                mesh,
                material,
                scatter,
                impostor: self.impostor,
                with: (k > 0).then_some(first),
                lods: self.levels[k],
                lod_materials: self.level_materials[k],
                instances: None,
            });
        }
        Ok(())
    }
}
