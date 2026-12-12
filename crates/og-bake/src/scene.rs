//! What the tracer sees: the static geometry in world space with its
//! materials, the lights, and the sky.
//!
//! Units and lights are the renderer's (`og_render_data::light`): a light's radiance is its colour times its
//! intensity, a surface lit with irradiance E sends out `albedo / π × E`,
//! a point or spot light gives `radiance × window / (d² + radius²)` in its
//! cone ([`LightDesc::falloff`], [`LightDesc::cone`]), a directional light
//! its radiance over the plane facing it.

use crate::sky::SkyModel;
use glam::{Vec2, Vec3};
use og_render_data::light::{DirectionalLight, LightDesc};

/// An RGBA8 image a material samples (rows top to bottom, uv (0, 0) at its
/// top left, repeat addressing, bilinear).
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// Linear RGBA, one f32 per channel (sRGB decoded on load).
    pub texels: Vec<[f32; 4]>,
}

impl Image {
    /// Bilinear, repeating.
    pub fn sample(&self, uv: Vec2) -> [f32; 4] {
        if self.width == 0 || self.height == 0 {
            return [1.0; 4];
        }
        let (w, h) = (self.width as i64, self.height as i64);
        let x = uv.x * w as f32 - 0.5;
        let y = uv.y * h as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |i: i64, j: i64| self.texels[(j.rem_euclid(h) * w + i.rem_euclid(w)) as usize];
        let (x0, y0) = (x0 as i64, y0 as i64);
        let (a, b, c, d) = (
            at(x0, y0),
            at(x0 + 1, y0),
            at(x0, y0 + 1),
            at(x0 + 1, y0 + 1),
        );
        std::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * fx;
            let bottom = c[k] + (d[k] - c[k]) * fx;
            top + (bottom - top) * fy
        })
    }
}

/// A surface's diffuse response and emission.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    /// Linear base colour (times the map and the vertex colour).
    pub base_color: Vec3,
    pub base_map: Option<usize>,
    /// Metalness: a metal reflects no diffuse light.
    pub metallic: f32,
    /// Emitted radiance (linear, times the map).
    pub emissive: Vec3,
    pub emissive_map: Option<usize>,
    /// Lit and hit from both sides (an open surface).
    pub double_sided: bool,
    /// Alpha cutout threshold (`0.0`: opaque; `> 0.0`: rays pass through
    /// texels where `base_map.a * vertex_opacity < alpha_cutoff`).
    pub alpha_cutoff: f32,
}

impl Default for Material {
    fn default() -> Self {
        Material {
            base_color: Vec3::ONE,
            base_map: None,
            metallic: 0.0,
            emissive: Vec3::ZERO,
            emissive_map: None,
            double_sided: false,
            alpha_cutoff: 0.0,
        }
    }
}

/// One mesh in world space.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// Authored/MikkTSpace tangent and handedness; empty derives a frame
    /// from the triangle's UVs, with the bitangent up the image.
    pub tangents: Vec<glam::Vec4>,
    /// The material's uvs (empty: none).
    pub uvs: Vec<Vec2>,
    /// Independently transformed emission coordinates (empty: share `uvs`).
    pub emissive_uvs: Vec<Vec2>,
    /// Linear vertex colours (empty: white).
    pub colors: Vec<Vec3>,
    /// Vertex colour alpha (empty: opaque).
    pub opacity: Vec<f32>,
    pub indices: Vec<u32>,
    pub material: usize,
    /// Whether the mesh receives a lightmap (a static entity's part); every
    /// mesh casts and bounces light.
    pub lightmapped: bool,
}

impl Mesh {
    pub(crate) fn emissive_uvs(&self) -> &[Vec2] {
        if self.emissive_uvs.len() == self.positions.len() {
            &self.emissive_uvs
        } else {
            &self.uvs
        }
    }
}

/// Everything the bake lights and traces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
    pub images: Vec<Image>,
    /// The point, spot and rect lights whose light is baked (none movable,
    /// [`og_render_data::light::LightMobility`]): every one's bounce, a
    /// static one's direct light too.
    pub lights: Vec<LightDesc>,
    /// The directional light the frame keys (`og_render::key_light`), when
    /// its light is baked.
    pub sun: Option<DirectionalLight>,
    /// Sky/environment radiance model evaluated whenever a ray leaves the scene.
    pub sky: SkyModel,
}
