use super::*;

/// Mesh processing (meshoptimizer).
#[derive(Clone, Debug, PartialEq)]
pub struct MeshOptions {
    /// LOD levels including the full mesh (LOD 0).
    pub lod_levels: u32,
    /// Each LOD targets this fraction of the previous one's triangles.
    pub lod_ratio: f32,
    /// The largest simplification error allowed, relative to the mesh extent.
    pub lod_max_error: f32,
    /// How much vertex-cache efficiency overdraw ordering may give up (1.05 = 5 %).
    pub overdraw_threshold: f32,
    /// Generate MikkTSpace tangents for normal-mapped primitives that lack them.
    pub tangents: bool,
    /// Rebuild shading across UV seams before look conformance.
    pub smooth_normals: bool,
    /// Each level's fraction of the full mesh's triangles, the first 1: a
    /// model's import settings (`model { lods 1 0.5 0.25 }`). `None`: the
    /// levels `lod_levels` and `lod_ratio` give (1, 0.5, 0.25 by default).
    pub lods: Option<Vec<f32>>,
    /// Cook each primitive's raycast BVH (og.render.raycast) into the
    /// model's blob, so a raycast never builds one at run time. `og cook`
    /// sets it only for a project whose sources name `raycast`; a model's
    /// import settings set it either way (`model { raycast true|false }`).
    /// Without one, the first og.render.raycast that reaches the model
    /// builds it (about 13 bytes a triangle saved).
    pub raycast: bool,
    /// Cut each level into meshlet clusters (the blob's `clusters` and
    /// `cluster_indices`, og-render's `meshlet`), which the meshlet path
    /// draws in a frame culled on the GPU. project.ts's `cook { clusters
    /// false }` cooks none, for a game whose frames are not culled on the
    /// GPU (`Culling.auto` below `GPU_CULLING_MIN_INSTANCES` instances),
    /// saving their bytes (a garden of 1072 cells: 36 MB of 307 brotli'd);
    /// its models then draw on the per-instance path in every frame.
    pub clusters: bool,
    /// Bake each primitive's triangle-mesh collider shape (rapier's mesh
    /// with its BVH, over LOD 0 as the runtime decodes it, or the proxy's
    /// level for a streamed model) into the blob, so a SHAPE_TRIMESH
    /// collider at any scale naming one of its geometries builds nothing in
    /// the tick that first needs it: `model { collider true }`. Off by
    /// default: it takes about 90 bytes a triangle.
    pub collider: bool,
    pub collider_kind: og_physics_data::trimesh::BakeKind,
    /// The project's art contract as models are held to it (`conform::mesh`): set by the cook from project.ts's `look`
    /// for every asset that does not opt out; `None` conforms nothing.
    pub conform: Option<conform::mesh::Conform>,
    /// Bake the model's octahedral impostor (`model { impostor true
    /// impostorGrid 8 impostorSize 128 impostorBelow false }`): two
    /// atlases, `<id>#impostor` and `<id>#impostor-normal`, drawn as the
    /// model's last level far away. Off by default.
    pub impostor: Option<model::ImpostorBake>,
    /// A rigid import may need a distant card if its mesh reduction stalls.
    pub fallback_card: bool,
}

impl Default for MeshOptions {
    fn default() -> Self {
        MeshOptions {
            lod_levels: 3,
            lod_ratio: 0.5,
            lod_max_error: 0.05,
            overdraw_threshold: 1.05,
            tangents: true,
            smooth_normals: false,
            lods: None,
            raycast: true,
            clusters: true,
            collider: false,
            collider_kind: og_physics_data::trimesh::BakeKind::Trimesh,
            conform: None,
            impostor: None,
            fallback_card: false,
        }
    }
}

impl MeshOptions {
    pub(crate) fn for_input(
        &self,
        input: Option<&crate::cook::source_schemas::world::model::ModelOptions>,
    ) -> Result<Self, String> {
        use crate::cook::source_schemas::world::import::{Collider, ColliderMethod};
        let mut o = self.clone();
        let Some(d) = input else { return Ok(o) };
        o.smooth_normals = d.smooth_normals.unwrap_or(o.smooth_normals);
        if let Some(lods) = &d.lods {
            if lods.first() != Some(&1.0)
                || lods.len() > 8
                || !lods.windows(2).all(|w| w[1] > 0.0 && w[1] < w[0])
            {
                return Err(
                    "lods needs at most eight decreasing fractions beginning at one".into(),
                );
            }
            o.lods = Some(lods.clone());
        }
        if let Some(error) = d.lod_error {
            o.lod_max_error = error;
        }
        if let Some(raycast) = d.raycast {
            o.raycast = raycast;
        }
        if let Some(on) = d.impostor {
            o.impostor = on.then(model::ImpostorBake::default);
        }
        if d.impostor_grid.is_some() || d.impostor_size.is_some() || d.impostor_below.is_some() {
            let bake = o
                .impostor
                .as_mut()
                .ok_or("impostor sizing requires impostor: true")?;
            if let Some(grid) = d.impostor_grid {
                bake.grid = grid;
            }
            if let Some(size) = d.impostor_size {
                bake.frame = size;
            }
            if let Some(below) = d.impostor_below {
                bake.below = below;
            }
        }
        if o.impostor
            .is_some_and(|bake| bake.columns() * bake.frame > 4096)
        {
            return Err("impostor atlas width exceeds 4096 pixels".into());
        }
        if let Some(collider) = &d.collider {
            use og_physics_data::trimesh::BakeKind;
            (o.collider, o.collider_kind) = match collider {
                Collider::Enabled(on) => (*on, BakeKind::Trimesh),
                Collider::Method(ColliderMethod::Convex) => (true, BakeKind::Convex),
                Collider::Method(ColliderMethod::Vhacd) => (true, BakeKind::Vhacd),
                Collider::Method(ColliderMethod::Coacd) => (true, BakeKind::Coacd),
            };
        }
        Ok(o)
    }

    /// Each level's fraction of the full mesh's triangles, level 0 first (1).
    pub fn fractions(&self) -> Vec<f32> {
        match &self.lods {
            Some(l) => l.clone(),
            None => (0..self.lod_levels.max(1))
                .map(|k| self.lod_ratio.powi(k as i32))
                .collect(),
        }
    }

    /// These options as a model's stamp holds them: every one its blob
    /// follows, so two cooks that would write different blobs never share
    /// a stamp. The art contract is the stamp's own part
    /// (`Conform::model_desc`); a setting left at its default adds nothing.
    pub(crate) fn describe(&self) -> String {
        let mut d = format!(
            "lods {} ratio {} error {} overdraw {} tangents {} (bitangent up the image) quantize 16/oct16/uv16/rgba8 with sparse exact positions codec meshopt-v1 sparse paired UV seams, protected boundary fans, switch-footprint shared-source baked fallback and authored-chart atlas repacking (S20), solid clusters in a DAG, thinned pieces simplified{}",
            self.lod_levels,
            self.lod_ratio,
            self.lod_max_error,
            self.overdraw_threshold,
            self.tangents,
            if self.clusters { "" } else { " clusters off" }
        );
        // `og cook` turns the raycast BVH off for a game whose code never
        // raycasts: without this in the stamp, code that began to raycast
        // kept every model as cooked, without one.
        if !self.raycast {
            d.push_str(" raycast off");
        }
        if self.smooth_normals {
            d.push_str(" smooth normals across UV seams");
        }
        if let Some(lods) = &self.lods {
            d.push_str(&format!(" fractions {lods:?}"));
        }
        if self.collider {
            d.push_str(&format!(" collider {:?}", self.collider_kind));
        }
        if let Some(b) = self.impostor {
            d.push_str(&format!(" impostor {} {} {}", b.grid, b.frame, b.below));
        }
        d
    }
}

/// Texture compression (Basis Universal).
#[derive(Clone, Debug, PartialEq)]
pub struct TextureOptions {
    /// ETC1S quality 1..=255 (colour).
    pub etc1s_quality: u32,
    /// UASTC pack level 0..=4 (normals, linear data).
    pub uastc_level: u32,
    /// UASTC rate-distortion optimisation quality scalar (lower = higher quality), or none.
    pub uastc_rdo: Option<f32>,
    /// Zstandard supercompression of UASTC levels.
    pub zstd: bool,
    pub mipmaps: bool,
    /// Encode colour textures as UASTC (without ETC1S 4x4 block colour loss on
    /// foliage, bark and stone detail). On by default; project.ts's
    /// `cook { color_textures etc1s }` or `publish { color_textures etc1s }` can
    /// opt into ETC1S explicitly (og-cli's `cook::texture_options`).
    pub color_uastc: bool,
    /// ETC1S for derived material and normal maps. Source maps stay UASTC.
    /// Normal maps use RGB = X, alpha = Y.
    pub data_etc1s: bool,
    /// This texture is a cut-out, the base colour of an alpha-tested material (a glTF material's `alphaMode`
    /// `MASK`), and the least alpha byte the material keeps: its mips are og-render-data's `cutout_mips` and
    /// `keep_coverage`, so each level keeps at least the share of texels at or above the cut-off that the
    /// first has, where the encoder's own filter spreads a card's alpha into the transparent texels around it
    /// until minified levels fall under the cut-off. Set per texture by the cook (execute.rs), not a project
    /// setting.
    pub cutout: Option<u8>,
    /// Independent masks per axis in a generated leaf atlas.
    pub cutout_tiles: u32,
    /// This colour texture's alpha is a height, not coverage: its colour is seen where the height is
    /// 0 and stays as it is there. Set by the cook, as `cutout` is.
    pub height_alpha: bool,
}

impl Default for TextureOptions {
    fn default() -> Self {
        TextureOptions {
            etc1s_quality: 128,
            // Level 1 with RDO 1.0: preserves crisp UASTC quality while
            // conditioning blocks so Zstd supercompression shrinks web payloads.
            uastc_level: 1,
            uastc_rdo: Some(1.0),
            zstd: true,
            mipmaps: true,
            color_uastc: true,
            data_etc1s: false,
            cutout: None,
            cutout_tiles: 1,
            height_alpha: false,
        }
    }
}

impl TextureOptions {
    pub(crate) fn uastc(&self, kind: u32) -> bool {
        if kind == crate::format::kind::COLOR {
            self.color_uastc
        } else {
            !self.data_etc1s
        }
    }

    pub(crate) fn describe(&self) -> String {
        format!(
            "etc1s {} uastc {} rdo {} zstd {} mips {} normal y in alpha{}{}",
            self.etc1s_quality,
            self.uastc_level,
            self.uastc_rdo.map_or("off".to_string(), |r| r.to_string()),
            self.zstd,
            self.mipmaps,
            if self.color_uastc {
                " colour uastc"
            } else {
                ""
            },
            if self.data_etc1s {
                " data etc1s xyra"
            } else {
                ""
            }
        )
    }
}

/// A font's import settings (from `file.import({ kind: "font", ... })`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FontSettings {
    /// A pixel font's grid, its pixels to the em (`pixel 12`; 0: an
    /// outline font): the raster snaps the face to the grid at whole
    /// multiples of it, with no anti-aliasing.
    pub pixel: u32,
}

impl FontSettings {
    pub(crate) fn describe(&self) -> String {
        format!("pixel {}", self.pixel)
    }
}

/// Everything the cook's output depends on besides the sources.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CookOptions {
    /// Prepare only these content roots and their schema-reference closure,
    /// retaining unrelated payloads from the existing cook.
    pub roots: Option<Vec<String>>,
    /// Build only this delivery pack and its declared prerequisites. Other
    /// packs' retained payloads are not validated as current by this cook.
    pub pack: Option<String>,
    /// Worker threads (0 = the machine's parallelism). Does not change output.
    pub threads: usize,
    /// Progress on stderr while a cook runs long: each stage and output
    /// that took 5 s or more, and every 10 s how many outputs are cooked
    /// and the one running longest. Does not change output.
    pub progress: bool,
    pub mesh: MeshOptions,
    pub texture: TextureOptions,
    pub font: FontSettings,
    /// Reflected component schemas scene tables are packed with (the engine's
    /// and the game's, as `og schema` exports them). Components without one
    /// get a layout inferred from the scene text.
    pub schemas: Vec<Schema>,
    /// A publish's cook (`og build --publish`): a prefab override that no
    /// longer does anything is refused instead of noted.
    pub publish: bool,
    /// A run or entry build cooks its reference closure; catalogue tooling
    /// (`og cook`) still prepares all content for inspection and authoring.
    pub entry_only: bool,
    /// The isolated UI workbench: select presentation declarations before raw asset import.
    pub ui_only: bool,
    /// What the game's code reaches, as its bundle resolved it
    /// ([`CodeGraph`]): the built-in UI and string tables the cook adds.
    /// Default: code that reaches none of them.
    pub code: CodeGraph,
}

/// An asset's own conform opt-out, in its checked model
/// declaration or its import settings: why it
/// keeps its source as made. Read before the 2D pass takes the line out
/// of a sheet's text.
pub(crate) fn own_conform_off(s: &Source) -> Option<String> {
    if let Some(model) = &s.authored_model {
        return matches!(
            model.conform(),
            Some(super::super::source_schemas::world::model::Conform::Off)
        )
        .then(|| format!("conform off ({})", s.path.display()));
    }
    use super::super::source_schemas::world::{import::TextureConform, model::Conform};
    let off = s.settings.conform_off
        || s.settings
            .model()
            .is_some_and(|d| matches!(d.conform, Some(Conform::Off)))
        || s.settings
            .texture()
            .is_some_and(|d| matches!(d.conform, Some(TextureConform::Off)));
    off.then(|| format!("conform off ({})", s.rel))
}

/// Whether the 3D pass keeps `s` as made: its own `conform off` or
/// project.ts's `conform { off ... }` (`conform::mesh::Conform::off`).
pub(crate) fn conform_off(s: &Source, options: &CookOptions) -> bool {
    options
        .mesh
        .conform
        .as_ref()
        .is_some_and(|c| c.off.contains_key(&s.rel))
}

/// The art contract a texture `s` cooks under as a mesh's texture
/// (`conform::TextureRole::Mesh`): none when it is not one, opted out, or
/// the contract leaves textures as they are.
///
/// Without the look's paint: paint is for a model's own colour textures,
/// and one no model claims (a sprite in a 3D game, the look's own canvas)
/// keeps its strokes as drawn.
pub(crate) fn mesh_texture(s: &Source, options: &CookOptions) -> Option<conform::mesh::Conform> {
    options
        .mesh
        .conform
        .as_ref()
        .filter(|c| c.textures.contains(&s.rel))
        .filter(|_| !conform_off(s, options))
        .map(|c| conform::mesh::Conform {
            paint: None,
            ..c.clone()
        })
        .filter(|c| !c.texture_desc().is_empty())
}

/// The mesh options of a model `s` under the art contract: its import
/// settings', with the contract unless the model opts out.
pub(crate) fn mesh_for(s: &Source, options: &CookOptions) -> Result<MeshOptions, CookError> {
    let input = match &s.authored_model {
        Some(model) => model.options(),
        None => s.settings.model().map(|d| &d.options),
    };
    let mut m = options.mesh.for_input(input).map_err(CookError)?;
    // A plant bakes its impostor unless it says otherwise: a wood's far
    // copies draw as cards (impostor.rs).
    if let Some(model) = &s.authored_model
        && model.grows_plant()
        && model.options().and_then(|o| o.impostor).is_none()
    {
        m.impostor = Some(model::ImpostorBake::default());
    }
    // The atlas carries leaf translucency, not emitted light or glass.
    // Keep these models on the mesh-only cache key as well.
    m.fallback_card = m.impostor.is_none()
        && input.is_none_or(|d| d.impostor.is_none())
        && s.gltf.as_ref().is_some_and(|g| {
            g.doc.meshes().flat_map(|m| m.primitives()).all(|p| {
                let mat = p.material();
                mat.alpha_mode() == gltf::material::AlphaMode::Opaque
                    && mat.emissive_factor() == [0.; 3]
                    && mat.emissive_texture().is_none()
                    && mat.extension_value("KHR_materials_transmission").is_none()
                    && mat
                        .extension_value("KHR_materials_diffuse_transmission")
                        .is_none()
            })
        });
    if conform_off(s, options) {
        m.conform = None;
    }
    Ok(m)
}

pub(crate) fn texture_kind(s: &Source) -> Result<u32, String> {
    use super::super::source_schemas::world::import::TextureUsage;
    if s.settings.pixel {
        return Ok(format::kind::PIXEL);
    }
    Ok(match s.settings.texture().and_then(|d| d.usage.as_ref()) {
        None | Some(TextureUsage::Color | TextureUsage::Cutout) => format::kind::COLOR,
        Some(TextureUsage::Normal) => format::kind::NORMAL,
        Some(TextureUsage::Linear) => format::kind::LINEAR,
        Some(TextureUsage::Single) => format::kind::SINGLE,
        Some(TextureUsage::Pixel) => format::kind::PIXEL,
    })
}

/// The least alpha byte kept of a texture file cut out by its alpha
/// (`usage: "cutout"`), what an alpha test at half keeps.
pub(crate) fn texture_cutout(s: &Source) -> Option<u8> {
    use super::super::source_schemas::world::import::TextureUsage;
    let usage = s.settings.texture().and_then(|d| d.usage.as_ref());
    matches!(usage, Some(TextureUsage::Cutout)).then_some(128)
}

/// A texture file's `texture { stream true }`: its levels above
/// the mip tail stream (`<id>` holds the tail, `<id>#mips` the whole
/// chain). False or absent: one output, as ever. A `kind pixel` texture
/// has no mips to stream and is refused.
pub(crate) fn texture_stream(s: &Source, k: u32) -> Result<bool, String> {
    let on = s.settings.texture().and_then(|d| d.stream).unwrap_or(false);
    if on && k == format::kind::PIXEL {
        return Err("stream: true needs mip levels; a pixel texture has none".into());
    }
    Ok(on)
}

/// A model's `model { stream_textures true }`: its glTF textures stream
/// their levels above the mip tail, as a texture file's `texture { stream
/// true }` does.
pub(crate) fn model_stream_textures(s: &Source) -> Result<bool, String> {
    if let Some(model) = &s.authored_model {
        return Ok(model
            .options()
            .and_then(|o| o.stream_textures)
            .unwrap_or(false));
    }
    Ok(s.settings
        .model()
        .and_then(|d| d.options.stream_textures)
        .unwrap_or(false))
}

pub(crate) fn anim_settings(s: &Source) -> Result<anim::AnimSettings, String> {
    if let Some(model) = &s.authored_model {
        return anim::AnimSettings::from_input(model.options().and_then(|o| o.animation.as_ref()));
    }
    anim::AnimSettings::from_input(
        s.settings
            .model()
            .and_then(|d| d.options.animation.as_ref()),
    )
}

pub(crate) fn font_settings(s: &Source, base: &FontSettings) -> Result<FontSettings, String> {
    let mut f = base.clone();
    if let Some(pixel) = s.settings.font().and_then(|d| d.pixel) {
        f.pixel = pixel;
    }
    Ok(f)
}
