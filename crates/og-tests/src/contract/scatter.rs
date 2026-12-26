//! The browser's scatter check (`og_gfx_check_scatter`): every visible
//! scattered copy reaches the drawn image, not just the cull's counters (a
//! browser's scan once counted right but wrote copies at corrupt offsets,
//! leaving holes in the drawn grass).

use glam::Vec2;
use og_render::{
    Antialias, Background, Camera, Exposure, Material, Projection, RenderDesc, RenderScene,
    RgbaImage, Terrain, TerrainData, TerrainScatter, Tonemap, shapes,
};

/// The frame's side in pixels.
const SIZE: u32 = 256;
/// The orthographic view's height in metres.
const VIEW: f32 = 40.0;

/// The scatter check's scene and the copies it must show.
pub struct ScatterCheck {
    /// Glowing red cubes scattered over a flat 32 m terrain, seen straight
    /// down on black, unlit and untonemapped.
    pub scene: RenderScene,
    /// Where the copies stand (x, z): the placement kernel's CPU answer,
    /// the same bits the GPU places.
    expected: Vec<Vec2>,
}

impl ScatterCheck {
    pub fn new() -> Self {
        let mut scene = RenderScene::new();
        let data = TerrainData::flat([32.0; 2].into(), 33, 33);
        let ground = scene.add_terrain(data.clone());
        scene.world.terrains.push(Terrain {
            cast_shadows: false,
            ..Terrain::new(ground)
        });
        let cube = scene.add_mesh(shapes::cuboid([1.0; 3].into()));
        let red = scene.add_material(Material {
            base_color: [0.0, 0.0, 0.0, 1.0],
            emissive: [8.0, 0.0, 0.0],
            ..Default::default()
        });
        let scatter = TerrainScatter {
            layers: 0,
            density: 0.3,
            scale: [0.75; 2],
            seed: 5,
            ..Default::default()
        };
        scene.world.scatters.push(og_render::ScatterDraw {
            id: 0,
            terrain: 0,
            mesh: cube,
            material: red,
            scatter,
            impostor: None,
            with: None,
            lods: Default::default(),
            lod_materials: Default::default(),
            instances: None,
        });
        scene.frame.camera = Camera {
            position: [0.0, 60.0, 0.0].into(),
            target: [0.0; 3].into(),
            up: [0.0, 0.0, -1.0].into(),
            projection: Projection::Orthographic { height: VIEW },
            exposure: Exposure::linear(1.0),
            ..Default::default()
        };
        scene.lighting.environment.background = Background::Color([0.0; 3].into());
        scene.lighting.light.cast_shadows = false;
        scene.look.post.tonemap = Tonemap::None;
        scene.atmosphere.fog = None;
        let expected = placed(&scatter, 32.0);
        ScatterCheck { scene, expected }
    }

    /// The renderer it is drawn with: square, unantialiased.
    pub fn desc() -> RenderDesc {
        RenderDesc {
            width: SIZE,
            height: SIZE,
            antialias: Antialias::Off,
            ..crate::registry::default_desc()
        }
    }

    /// The copies in view when every one of them is red in `image`, or
    /// how many are missing.
    pub fn verify(&self, image: &RgbaImage) -> Result<u32, String> {
        let px = SIZE as f32 / VIEW;
        let missing = self
            .expected
            .iter()
            .filter(|p| {
                let x = (SIZE as f32 * 0.5 + p.x * px).floor() as usize;
                let y = (SIZE as f32 * 0.5 + p.y * px).floor() as usize;
                let pixel = &image.pixels[(y * SIZE as usize + x) * 4..][..4];
                pixel[0] < 200 || u16::from(pixel[0]) < 2 * u16::from(pixel[1])
            })
            .count();
        if missing != 0 || self.expected.len() < 128 {
            return Err(format!(
                "scatter lost {missing} of {} visible copies",
                self.expected.len()
            ));
        }
        Ok(self.expected.len() as u32)
    }
}

impl Default for ScatterCheck {
    fn default() -> Self {
        Self::new()
    }
}

/// Where `scatter` places its copies over a flat terrain `side` metres
/// square centred at the origin (x, z): og-cover's CPU placement of its
/// rule, which the renderer's GPU placement matches bit for bit.
fn placed(scatter: &TerrainScatter, side: f32) -> Vec<Vec2> {
    use og_cover::fixed::UNITS;
    use og_cover::grid::{Area, place, reach};
    use og_cover::raster::{Rasters, Texels};
    struct NoTexels;
    impl Texels for NoTexels {
        fn texel(&self, _: u32, _: u32, _: u32) -> u32 {
            0
        }
    }
    let rules = [scatter.rule()];
    let ground = og_cover::rules::Ground {
        height: None,
        hole: None,
        layers: Vec::new(),
        clearings: Vec::new(),
        water: og_cover::rules::Water::default(),
        moisture: og_cover::rules::Moisture::default(),
    };
    let own = Area {
        lo: [0, 0],
        hi: [(side * UNITS as f32) as i32; 2],
    };
    let area = own.grown(reach(&rules) as i32 + 1);
    let rasters = Rasters {
        table: &[],
        texels: &NoTexels,
    };
    place(&ground, &rules, &rasters, area, own)
        .unwrap_or_default()
        .iter()
        .map(|c| Vec2::new(c.x as f32, c.z as f32) / UNITS as f32 - side * 0.5)
        .collect()
}
