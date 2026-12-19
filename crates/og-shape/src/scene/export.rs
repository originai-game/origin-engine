//! Named mesh parts shared by export and preview.

use std::collections::BTreeSet;
use std::fmt;

use crate::math::DVec3;
use crate::mesh::Solid;
use crate::scene::image::Texture;

/// Millimetres to metres: glTF and OBJ write metres.
pub const METRES: f64 = 1e-3;

/// Kernel Z-up `(x, y, z)` to glTF / OBJ Y-up `(x, z, -y)` (right-handed).
pub fn y_up(v: DVec3) -> DVec3 {
    DVec3::new(v.x, v.z, -v.y)
}

/// How a [`Material`]'s `color` and `emissive` are given (three.js's
/// colour spaces).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorSpace {
    /// sRGB components, as a person picks them (three.js
    /// `SRGBColorSpace`); written to glTF converted to linear.
    #[default]
    Srgb,
    /// Linear components, as glTF's factors are (three.js
    /// `LinearSRGBColorSpace`); written as they are. An import gives this,
    /// so a file's factors go out unchanged.
    Linear,
}

/// What a part is made of: glTF's metallic-roughness model with
/// three.js's `MeshStandardMaterial` names. The zero value is three.js's
/// default material (white, roughness 1, not metal, opaque).
///
/// Every map is sampled at the solid's [`Solid::uvs`] (glTF `texCoord`
/// 0); a part with a map and no UVs is [`ExportError::BadTexture`], as is
/// a map that is not PNG or JPEG.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Material {
    /// The material's name in the file; empty takes the part's name.
    pub name: String,
    /// Base colour, components in 0..=1 in `color_space` (three.js
    /// `color`); `None` is white.
    pub color: Option<[f64; 3]>,
    /// 0 dielectric, 1 metal (three.js `metalness`).
    pub metalness: f64,
    /// 0 mirror, 1 matte (three.js `roughness`); `None` is 1.
    pub roughness: Option<f64>,
    /// Light given off, components in 0..=1 in `color_space` (three.js
    /// `emissive`).
    pub emissive: [f64; 3],
    /// 1 opaque, 0 invisible (three.js `opacity`); `None` is 1. Below 1
    /// the material blends, unless `transparent` says otherwise.
    pub opacity: Option<f64>,
    /// Base-colour texture (three.js `map`).
    pub map: Option<Texture>,
    /// How `color` and `emissive` are given.
    pub color_space: ColorSpace,
    /// Multiplies `emissive` (three.js `emissiveIntensity`); `None` is 1.
    /// Above 1 it is written with `KHR_materials_emissive_strength`.
    pub emissive_intensity: Option<f64>,
    /// Blending (glTF `alphaMode` `BLEND`) or not (`OPAQUE`); `None`
    /// blends when `opacity` is below 1 (three.js `transparent`).
    pub transparent: Option<bool>,
    /// Texels whose alpha is below this are cut out (glTF `MASK` with
    /// this `alphaCutoff`; three.js `alphaTest`). Overrides `transparent`.
    pub alpha_test: Option<f64>,
    /// Both sides drawn (glTF `doubleSided`; three.js `side: DoubleSide`).
    pub double_sided: bool,
    /// glTF's `metallicRoughnessTexture`: roughness in green, metalness in
    /// blue, multiplied by `roughness` and `metalness` (three.js sets it
    /// as both `roughnessMap` and `metalnessMap`).
    pub metalness_map: Option<Texture>,
    /// A tangent-space normal map (three.js `normalMap`).
    pub normal_map: Option<Texture>,
    /// The normal map's strength (glTF `normalTexture.scale`, three.js
    /// `normalScale`); `None` is 1.
    pub normal_scale: Option<f64>,
    /// Emissive texture, multiplied by `emissive` (three.js
    /// `emissiveMap`).
    pub emissive_map: Option<Texture>,
    /// Ambient occlusion in red (glTF `occlusionTexture`, three.js
    /// `aoMap`).
    pub ao_map: Option<Texture>,
    /// The occlusion's strength (glTF `occlusionTexture.strength`, three.js
    /// `aoMapIntensity`); `None` is 1.
    pub ao_map_intensity: Option<f64>,
    /// A clear layer over the surface, 0 none to 1
    /// (`KHR_materials_clearcoat`'s factor; three.js `clearcoat`).
    pub clearcoat: f64,
    /// That layer's roughness, 0 mirror to 1 (three.js
    /// `clearcoatRoughness`).
    pub clearcoat_roughness: f64,
    /// The colour of the soft light cloth gives at grazing angles,
    /// linear (`KHR_materials_sheen`'s colour; three.js `sheenColor`
    /// with `sheen` 1). Black is none.
    pub sheen: [f64; 3],
    /// How wide that light spreads, 0 to 1 (three.js `sheenRoughness`).
    pub sheen_roughness: f64,
    /// How much of the light that is not reflected passes through, 0
    /// to 1 (`KHR_materials_transmission`; three.js `transmission`).
    pub transmission: f64,
    /// A thin film's colours over the reflection, 0 none to 1
    /// (`KHR_materials_iridescence`'s factor; three.js `iridescence`).
    pub iridescence: f64,
    /// The index of refraction, 1 and up (`KHR_materials_ior`; three.js
    /// `ior`); `None` is glTF's 1.5.
    pub ior: Option<f64>,
    /// Scales a dielectric's specular reflection, 0 to 1
    /// (`KHR_materials_specular`'s factor; three.js `specularIntensity`);
    /// `None` is 1.
    pub specular: Option<f64>,
    /// Tints a dielectric's specular reflection, linear, components in
    /// 0..=1 (`KHR_materials_specular`'s colour factor; three.js
    /// `specularColor`); `None` is white.
    pub specular_color: Option<[f64; 3]>,
}

/// The kinds of map a [`Material`] carries, in the order reports list
/// them: three.js's names.
pub const MAP_KINDS: [&str; 5] = [
    "map",
    "metalness_map",
    "normal_map",
    "emissive_map",
    "ao_map",
];

impl Material {
    /// Each map the material has, with its kind ([`MAP_KINDS`]).
    pub fn maps(&self) -> Vec<(&'static str, &Texture)> {
        self.map_slots()
            .into_iter()
            .filter_map(|(k, t)| Some((k, t.as_ref()?)))
            .collect()
    }

    /// Each map slot, filled or not, with its kind.
    pub fn map_slots(&self) -> [(&'static str, &Option<Texture>); 5] {
        [
            (MAP_KINDS[0], &self.map),
            (MAP_KINDS[1], &self.metalness_map),
            (MAP_KINDS[2], &self.normal_map),
            (MAP_KINDS[3], &self.emissive_map),
            (MAP_KINDS[4], &self.ao_map),
        ]
    }

    /// Each map slot, mutably.
    pub fn maps_mut(&mut self) -> [(&'static str, &mut Option<Texture>); 5] {
        [
            (MAP_KINDS[0], &mut self.map),
            (MAP_KINDS[1], &mut self.metalness_map),
            (MAP_KINDS[2], &mut self.normal_map),
            (MAP_KINDS[3], &mut self.emissive_map),
            (MAP_KINDS[4], &mut self.ao_map),
        ]
    }

    /// Whether a map of this kind holds colour (sRGB: base colour and
    /// emissive) rather than data (metalness-roughness, normals,
    /// occlusion).
    pub fn is_color_map(kind: &str) -> bool {
        kind == "map" || kind == "emissive_map"
    }
}

/// A world-space solid and its material.
#[derive(Clone, Debug)]
pub struct Part<'a> {
    /// Unique among the scene's parts: the node's and the mesh's name.
    pub name: String,
    /// Its geometry in millimetres, Z up.
    pub solid: &'a Solid,
    /// Skin and morph animation in the same space as the geometry.
    pub clips: &'a [crate::mesh::SkinClip],
    /// What it is made of.
    pub material: Material,
    /// Write `TANGENT` (on a solid with UVs), as `og_interop::PlainGlb`
    /// does: the frame a baked normal map was baked in.
    pub tangents: bool,
}

impl<'a> Part<'a> {
    /// A part with three.js's default material.
    pub fn new(name: &str, solid: &'a Solid) -> Part<'a> {
        Part {
            name: name.to_string(),
            solid,
            clips: &[],
            material: Material::default(),
            tangents: false,
        }
    }
}

/// The parts to export or preview.
#[derive(Clone, Debug, Default)]
pub struct Scene<'a> {
    /// The scene's name in the file.
    pub name: String,
    /// Parts in output order.
    pub parts: Vec<Part<'a>>,
}

/// Check the names and world-space positions shared by all scene writers.
pub fn check(scene: &Scene) -> Result<(), ExportError> {
    let mut names = BTreeSet::new();
    for part in &scene.parts {
        if !names.insert(&part.name) {
            return Err(ExportError::DuplicatePart(part.name.clone()));
        }
        if part.solid.positions.iter().any(|p| !p.is_finite()) {
            return Err(ExportError::NotFinite(format!(
                "a position of part {:?}",
                part.name
            )));
        }
    }
    Ok(())
}

/// Why a scene could not be written.
#[derive(Clone, Debug, PartialEq)]
pub enum ExportError {
    /// Two parts share a name.
    DuplicatePart(String),
    /// A value was NaN or infinite (where, named).
    NotFinite(String),
    /// A preview asked for more than it draws: the limit that was passed
    /// and what was asked.
    TooLarge(String),
    /// A clip cannot be written: which, and why.
    BadClip {
        /// The clip's name.
        clip: String,
        /// What is wrong with it.
        why: String,
    },
    /// A part's skin cannot be written.
    BadSkin {
        /// The part.
        part: String,
        /// Why.
        why: String,
    },
    /// A part's texture cannot be written: not PNG or JPEG, or the part
    /// has no UVs to sample it with.
    BadTexture {
        /// The part.
        part: String,
        /// Why.
        why: String,
    },
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExportError::DuplicatePart(n) => write!(f, "two parts are named {n:?}"),
            ExportError::NotFinite(w) => write!(f, "{w} is not finite"),
            ExportError::BadClip { clip, why } => write!(f, "clip {clip:?}: {why}"),
            ExportError::TooLarge(why) => write!(f, "the preview is too large: {why}"),
            ExportError::BadSkin { part, why } => write!(f, "part {part:?}: its skin: {why}"),
            ExportError::BadTexture { part, why } => {
                write!(f, "part {part:?}: its texture: {why}")
            }
        }
    }
}

impl std::error::Error for ExportError {}

#[doc(hidden)]
pub fn finite(v: f64, what: impl Fn() -> String) -> Result<f64, ExportError> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(ExportError::NotFinite(what()))
    }
}
