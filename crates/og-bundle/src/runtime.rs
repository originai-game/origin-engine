//! The runtime loaders: `cooked/` blobs into the renderer's input types and
//! plain scene data. Nothing here touches the ECS or the GPU; the host spawns
//! what [`SceneDesc`] describes and adds what [`CookedModel::add_to`] returns.
//!
//! A [`Bundle`] is the cook manifest (`cooked/bundle.ogb`) read as an index:
//! asset id to output file, type and cook stamp. Every load names an asset id
//! (the source path under `assets/`, `assets/` prefix optional; a glTF's
//! textures are `<model>#tex<n>`, or [`gltf_texture_id`] where the cook
//! writes one per image and use), finds the output in the manifest and
//! refuses a blob whose layout-derived type hash or cook stamp disagrees with it.
//! Bytes come from the host (`fetch` on the web); on
//! native targets [`Bundle::open`] and the `load_*` methods read files.

use crate::format::{self, *};
use crate::{ktx2, meshopt_codec, qoa};
use glam::{Mat4, Quat, Vec3};
use og_blob::{Blob, BlobError, Expect};
use og_core::capsule::Capsule;
use og_render_data::{
    AlphaMode, ColorSpace, Material, MaterialHandle, MeshData, MeshHandle, Mips,
    PhysicalExtensions, SceneResources, StandardMaterial, TextureData, TextureDesc, TextureFormat,
    TextureFormats, TextureHandle, TextureSource, TextureUpload, Vertex,
};
use std::collections::BTreeMap;
use std::fmt;

mod hdr;
mod manifest;
mod media;
mod model;
mod scene;
mod terrain;
mod tilemap;
mod uncooked;

impl Bundle {
    /// A lossless scalar/vector lattice; no GPU allocation or normalization.
    pub fn field(&self, id: &str, bytes: &[u8]) -> Result<crate::field::FieldData, LoadError> {
        let blob = self.blob::<format::Field>(id, bytes)?;
        let meta = one::<format::FieldMeta>(&blob)?;
        let raw = blob.raw("values")?;
        if !raw.len().is_multiple_of(4) {
            return Err(invalid(&blob, "field values are cut short"));
        }
        let field = crate::field::FieldData {
            dimensions: [meta.width, meta.height, meta.depth],
            channels: meta.channels,
            origin: [meta.origin_x, meta.origin_y, meta.origin_z],
            spacing: [meta.spacing_x, meta.spacing_y, meta.spacing_z],
            values: raw
                .as_chunks::<4>()
                .0
                .iter()
                .map(|v| f32::from_le_bytes(*v))
                .collect(),
        };
        field.validate().map_err(|e| invalid(&blob, e))?;
        Ok(field)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_field(&self, id: &str) -> Result<crate::field::FieldData, LoadError> {
        self.field(id, &self.read(id)?)
    }
}

pub use hdr::{HdrRows, exr_size, hdr_size, is_exr, is_hdr};
pub use manifest::*;
pub use media::*;
pub use model::*;
pub use scene::*;
pub use terrain::*;
pub use uncooked::{DetailNormal, SurfaceExtras, UncookedGltf, leaf_season};

/// The manifest's file name inside `cooked/`.
pub const MANIFEST: &str = "bundle.ogb";

/// The cooked file suffix of a font pack's face (`<id>.face.ogb`):
/// the web boot leaves these out and the engine reads one when the
/// locale's chain or a frame's text first needs it.
pub const FONT_PACK_FACE: &str = "face.ogb";

/// The cooked file suffix of a default UI asset no class names
/// (`<id>.later.ogb`: the icon set, the input glyphs, the interaction
/// sounds): the web boot leaves these out too, and the UI reads them once
/// the bundle is open.
pub const UI_LATER: &str = "later.ogb";

/// Whether the web reads cooked `file` after its boot unless the manifest's
/// `preload` lists it.
pub fn after_boot(file: &str) -> bool {
    [FONT_PACK_FACE, UI_LATER].iter().any(|suffix| {
        file.strip_suffix(suffix)
            .is_some_and(|id| id.ends_with('.'))
    })
}

/// The cooked file suffix of a font pack's ICU word dictionary
/// (`<pack>.<dictionary>.words.ogb`, output `<pack>#<dictionary>`): the web
/// boot leaves these out and the engine installs one once it has landed.
pub const WORD_DICTIONARY: &str = "words.ogb";

/// Why a load was refused. Converts into `og_core::Error` for the API.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// The manifest has no such asset: it was never cooked or failed to cook.
    NotCooked { id: String },
    /// The blob was refused (stale stamp, wrong type, damaged).
    Blob(BlobError),
    /// Reading a file failed.
    Io { path: String, reason: String },
    /// The blob is structurally valid but its content is not.
    Invalid { path: String, reason: String },
    /// The manifest could not be read.
    Manifest(String),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::NotCooked { id } => write!(
                f,
                "{id}: not in the prepared bundle; check its content declaration and the preparation diagnostics from og dev, run, build or test"
            ),
            LoadError::Blob(e) => e.fmt(f),
            LoadError::Io { path, reason } => write!(f, "{path}: {reason}"),
            LoadError::Invalid { path, reason } => write!(f, "{path}: {reason}"),
            LoadError::Manifest(reason) => write!(f, "cooked/{MANIFEST}: {reason}"),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<BlobError> for LoadError {
    fn from(e: BlobError) -> LoadError {
        LoadError::Blob(e)
    }
}

impl From<LoadError> for og_core::Error {
    fn from(e: LoadError) -> og_core::Error {
        let kind = match &e {
            LoadError::NotCooked { .. } => og_core::ErrorKind::NotFound,
            LoadError::Blob(BlobError::StampMismatch { .. })
            | LoadError::Blob(BlobError::TypeMismatch { .. }) => og_core::ErrorKind::Schema,
            _ => og_core::ErrorKind::Parse,
        };
        og_core::Error::new(kind, e.to_string())
    }
}

/// Normalises an asset id: `assets/x` and `x` name the same asset.
pub fn asset_id(path: &str) -> &str {
    path.strip_prefix("assets/").unwrap_or(path)
}

/// The model that holds individual `at` of plant model `id`'s set
/// (`plant.variants`); 0 is the model itself.
pub fn individual_id(id: &str, at: usize) -> String {
    if at == 0 {
        id.to_string()
    } else {
        format!("{id}#individual-{at}")
    }
}

/// The animation blob id of a model id (`models/x.glb` → `models/x.glb#anim`).
pub fn anim_id(id: &str) -> String {
    let id = asset_id(id);
    if id.ends_with("#anim") {
        id.to_string()
    } else {
        format!("{id}#anim")
    }
}

/// The cooked bundle a game loads from.
#[derive(Clone, Debug)]
pub struct Bundle {
    manifest: Manifest,
    index: BTreeMap<String, usize>,
    assets: BTreeMap<String, usize>,
    outputs: Vec<ManifestOutput>,
    #[cfg(not(target_arch = "wasm32"))]
    dir: Option<std::path::PathBuf>,
    #[cfg(not(target_arch = "wasm32"))]
    canon_dir: Option<std::path::PathBuf>,
}

impl Bundle {
    /// A bundle from the manifest blob (the host fetched `cooked/bundle.ogb`).
    pub fn from_manifest(bytes: &[u8]) -> Result<Bundle, LoadError> {
        let manifest = Manifest::from_bytes(bytes)?;
        let outputs: Vec<ManifestOutput> = manifest.outputs().cloned().collect();
        let mut identities = std::collections::BTreeSet::new();
        for output in &outputs {
            if !identities.insert(output.id.to_lowercase()) {
                return Err(LoadError::Manifest(format!(
                    "duplicate global asset identity {}",
                    output.id
                )));
            }
        }
        let index = og_core::sort::map(outputs.iter().enumerate().map(|(i, o)| (o.id.clone(), i)));
        let assets = og_core::sort::map(
            manifest
                .assets
                .iter()
                .enumerate()
                .map(|(i, a)| (a.source.clone(), i)),
        );
        Ok(Bundle {
            manifest,
            index,
            assets,
            outputs,
            #[cfg(not(target_arch = "wasm32"))]
            dir: None,
            #[cfg(not(target_arch = "wasm32"))]
            canon_dir: None,
        })
    }

    /// Opens `cooked/` on disk (native targets).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(cooked: &std::path::Path) -> Result<Bundle, LoadError> {
        let path = cooked.join(MANIFEST);
        Self::open_manifest(cooked, &path)
    }

    /// A tooling manifest whose output files live at `cooked` (the cook's
    /// aggregate build index need not be a runtime delivery bundle).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_manifest(
        cooked: &std::path::Path,
        path: &std::path::Path,
    ) -> Result<Bundle, LoadError> {
        let bytes = std::fs::read(path).map_err(|e| LoadError::Io {
            path: path.display().to_string(),
            reason: format!(
                "{e}; og dev, run, build and test prepare project content automatically"
            ),
        })?;
        let mut b = Bundle::from_manifest(&bytes)?;
        b.dir = Some(cooked.to_path_buf());
        b.canon_dir = std::fs::canonicalize(cooked).ok();
        Ok(b)
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// The streaming groups (phase 3), by name.
    pub fn streams(&self) -> &[ManifestStream] {
        &self.manifest.streams
    }

    /// The manifest entry of a source asset (`base/scenes/hall`; the
    /// `assets/` prefix optional): its source hash and its outputs.
    pub fn asset(&self, source: &str) -> Result<&ManifestAsset, LoadError> {
        let source = asset_id(source);
        self.assets
            .get(source)
            .map(|&i| &self.manifest.assets[i])
            .ok_or_else(|| LoadError::NotCooked {
                id: source.to_string(),
            })
    }

    /// The manifest entry of an asset id.
    pub fn output(&self, id: &str) -> Result<&ManifestOutput, LoadError> {
        let id = asset_id(id);
        self.index
            .get(id)
            .map(|&i| &self.outputs[i])
            .ok_or_else(|| LoadError::NotCooked { id: id.to_string() })
    }

    /// Reads an asset's blob from `cooked/` into 16-aligned memory (native).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read(&self, id: &str) -> Result<og_blob::AlignedBytes, LoadError> {
        let out = self.output(id)?;
        if !is_confined_relative_path(&out.file) {
            return Err(LoadError::Invalid {
                path: out.file.clone(),
                reason: "output file path escapes bundle directory".into(),
            });
        }
        let dir = self.dir.as_ref().ok_or_else(|| LoadError::Io {
            path: out.file.clone(),
            reason: "the bundle was not opened from a directory".into(),
        })?;
        let path = dir.join(&out.file);
        let canon_dir = match &self.canon_dir {
            Some(c) => std::borrow::Cow::Borrowed(c.as_path()),
            None => {
                std::borrow::Cow::Owned(std::fs::canonicalize(dir).map_err(|e| LoadError::Io {
                    path: dir.display().to_string(),
                    reason: e.to_string(),
                })?)
            }
        };
        let canon_path = std::fs::canonicalize(&path).map_err(|e| LoadError::Io {
            path: path.display().to_string(),
            reason: e.to_string(),
        })?;
        if !canon_path.starts_with(canon_dir.as_ref()) {
            return Err(LoadError::Invalid {
                path: out.file.clone(),
                reason: "resolved output file escapes bundle directory".into(),
            });
        }
        og_blob::AlignedBytes::from_file(&canon_path).map_err(|e| LoadError::Io {
            path: path.display().to_string(),
            reason: e.to_string(),
        })
    }

    /// Validates `bytes` as the blob of `id`: layout-derived type hash and the
    /// manifest's cook stamp.
    pub fn blob<'a, K: BlobKind>(&self, id: &str, bytes: &'a [u8]) -> Result<Blob<'a>, LoadError> {
        let out = self.output(id)?;
        if out.ty != K::NAME {
            return Err(LoadError::Invalid {
                path: format!("cooked/{}", out.file),
                reason: format!("is a {}, not a {}", out.ty, K::NAME),
            });
        }
        let expect = Expect {
            type_hash: K::type_hash(),
            stamp: Some(out.stamp),
        };
        Ok(Blob::open(bytes, &format!("cooked/{}", out.file), &expect)?)
    }

    /// Decodes a model blob with mandatory `expected_stamp` verification
    /// (eliminating the `stamp: None` runtime bypass). 16-aligned `bytes`.
    pub fn decode_model(
        id: &str,
        bytes: &[u8],
        expected_stamp: u64,
    ) -> Result<CookedModel, LoadError> {
        let expect = Expect {
            type_hash: format::Model::type_hash(),
            stamp: Some(expected_stamp),
        };
        let blob = Blob::open(bytes, id, &expect)?;
        CookedModel::decode(asset_id(id), &blob)
    }

    /// Offline inspection helper (tools only): decodes a model blob without
    /// verifying a manifest stamp. Never call on the runtime load path.
    pub fn inspect_model_unchecked(id: &str, bytes: &[u8]) -> Result<CookedModel, LoadError> {
        let expect = Expect {
            type_hash: format::Model::type_hash(),
            stamp: None,
        };
        let blob = Blob::open(bytes, id, &expect)?;
        CookedModel::decode(asset_id(id), &blob)
    }

    /// Decodes a persisted `og.WorldSemantics` blob.
    pub fn world_semantics(
        &self,
        id: &str,
        bytes: &[u8],
    ) -> Result<format::CookedWorldSemantics, LoadError> {
        let blob = self.blob::<format::WorldSemantics>(id, bytes)?;
        format::CookedWorldSemantics::from_blob(&blob).map_err(|r| invalid(&blob, r))
    }

    /// Decodes a model blob.
    pub fn model(&self, id: &str, bytes: &[u8]) -> Result<CookedModel, LoadError> {
        let blob = self.blob::<format::Model>(id, bytes)?;
        CookedModel::decode(asset_id(id), &blob)
    }

    /// Decodes a texture blob (the KTX2 stays encoded until
    /// [`CookedTexture::to_texture_data`]).
    pub fn texture(&self, id: &str, bytes: &[u8]) -> Result<CookedTexture, LoadError> {
        let blob = self.blob::<format::Texture>(id, bytes)?;
        let meta = one::<TextureMeta>(&blob)?;
        let ktx2 = blob.raw("ktx2")?.to_vec();
        ktx2::parse(&ktx2).map_err(|reason| invalid(&blob, reason))?;
        let mips = match blob.raw_opt("mips") {
            Some(b) => Some(
                MipChain::from_bytes(b)
                    .ok_or_else(|| invalid(&blob, "its `mips` section is not 12 bytes"))?,
            ),
            None => None,
        };
        let orientation = match blob.raw_opt("orientation") {
            Some(b) => b
                .try_into()
                .map(u32::from_le_bytes)
                .map_err(|_| invalid(&blob, "its `orientation` section is not 4 bytes"))?,
            None => 1,
        };
        Ok(CookedTexture::new(
            asset_id(id).to_string(),
            meta,
            ktx2,
            mips,
            orientation,
        ))
    }

    /// The parts of a `#sway` texture blob ([`sway_id`]); `None` for a
    /// texture without them.
    pub fn sway(&self, id: &str, bytes: &[u8]) -> Result<Option<SwayParts>, LoadError> {
        let blob = self.blob::<format::Texture>(id, bytes)?;
        match blob.raw_opt("sway") {
            Some(b) => SwayParts::from_bytes(b)
                .map(Some)
                .ok_or_else(|| invalid(&blob, "its `sway` section is not whole parts")),
            None => Ok(None),
        }
    }

    /// Decodes a colour LUT blob.
    pub fn lut(&self, id: &str, bytes: &[u8]) -> Result<og_render_data::ColorLut, LoadError> {
        let blob = self.blob::<format::Lut>(id, bytes)?;
        let meta = one::<format::LutMeta>(&blob)?;
        let rgba = blob.raw("rgba")?.to_vec();
        let n = meta.size as usize;
        if rgba.len() != n * n * n * 4 {
            return Err(invalid(
                &blob,
                format!(
                    "a {n}³ LUT holds {} bytes, not {}",
                    n * n * n * 4,
                    rgba.len()
                ),
            ));
        }
        Ok(og_render_data::ColorLut {
            size: meta.size,
            rgba,
        })
    }

    /// Native emitter fields and blob-local resource bindings.
    pub fn emitter(&self, id: &str, bytes: &[u8]) -> Result<crate::fx::cooked::Emitter, LoadError> {
        let blob = self.blob::<format::Emitter>(id, bytes)?;
        let meta = one::<format::EmitterMeta>(&blob)?;
        let data = blob.raw("data")?;
        if data.len() != meta.data_bytes as usize {
            return Err(invalid(&blob, "the emitter data length is invalid"));
        }
        crate::fx::cooked::Emitter::from_bytes(data).map_err(|e| invalid(&blob, &e))
    }

    /// Native effect material fields and blob-local resource bindings.
    pub fn effect(&self, id: &str, bytes: &[u8]) -> Result<crate::fx::cooked::Effect, LoadError> {
        let blob = self.blob::<format::Effect>(id, bytes)?;
        let meta = one::<format::EffectMeta>(&blob)?;
        let data = blob.raw("data")?;
        if data.len() != meta.data_bytes as usize {
            return Err(invalid(&blob, "the effect data length is invalid"));
        }
        crate::fx::cooked::Effect::from_bytes(data).map_err(|e| invalid(&blob, &e))
    }

    /// Native composed-effect timeline.
    pub fn vfx(&self, id: &str, bytes: &[u8]) -> Result<crate::vfx::Vfx, LoadError> {
        let blob = self.blob::<format::Vfx>(id, bytes)?;
        let meta = one::<format::VfxMeta>(&blob)?;
        let data = blob.raw("data")?;
        if data.len() != meta.data_bytes as usize {
            return Err(invalid(&blob, "the vfx data length is invalid"));
        }
        crate::vfx::Vfx::from_bytes(data).map_err(|e| invalid(&blob, &e))
    }

    /// The material shader of a shader blob.
    pub fn shader(
        &self,
        id: &str,
        bytes: &[u8],
    ) -> Result<og_render_data::MaterialShader, LoadError> {
        let blob = self.blob::<format::Shader>(id, bytes)?;
        let meta = one::<format::ShaderMeta>(&blob)?;
        let (code, params) = crate::shader::read(&blob, meta.code_bytes)?;
        let mode = match meta.mode {
            0 => og_render_data::ShaderMode::Hooks,
            1 => og_render_data::ShaderMode::Full { lit: true },
            2 => og_render_data::ShaderMode::Full { lit: false },
            3 => og_render_data::ShaderMode::Sprite,
            _ => return Err(invalid(&blob, "invalid shader mode")),
        };
        let shader = og_render_data::MaterialShader {
            name: id.into(),
            code,
            params,
            mode,
        };
        shader.check().map_err(|e| invalid(&blob, e))?;
        Ok(shader)
    }

    /// The custom post pass of a post blob.
    pub fn post(&self, id: &str, bytes: &[u8]) -> Result<og_render_data::PostShader, LoadError> {
        let blob = self.blob::<format::Post>(id, bytes)?;
        let meta = one::<format::PostMeta>(&blob)?;
        let (code, params) = crate::shader::read(&blob, meta.code_bytes)?;
        let post = og_render_data::PostShader {
            name: id.into(),
            code,
            params,
        };
        post.check().map_err(|e| invalid(&blob, e))?;
        Ok(post)
    }

    /// The custom UI material of a UI material blob.
    pub fn ui_material(
        &self,
        id: &str,
        bytes: &[u8],
    ) -> Result<og_render_data::UiMaterialShader, LoadError> {
        let blob = self.blob::<format::UiMaterial>(id, bytes)?;
        let meta = one::<format::UiMaterialMeta>(&blob)?;
        let (code, params) = crate::shader::read(&blob, meta.code_bytes)?;
        let material = og_render_data::UiMaterialShader {
            name: id.into(),
            code,
            params,
        };
        material.check().map_err(|e| invalid(&blob, e))?;
        Ok(material)
    }

    /// A style pack's native payload, decoded by og-ui's Layer::from_bytes.
    pub fn pack_data(&self, id: &str, bytes: &[u8]) -> Result<Vec<u8>, LoadError> {
        let blob = self.blob::<format::Pack>(id, bytes)?;
        let meta = one::<format::PackMeta>(&blob)?;
        let data = blob.raw("data")?;
        if data.len() != meta.data_bytes as usize {
            return Err(invalid(
                &blob,
                "native pack payload length differs from metadata",
            ));
        }
        Ok(data.to_vec())
    }

    /// A UI layout's native payload, decoded by og-ui's Layout::from_bytes.
    pub fn layout_data(&self, id: &str, bytes: &[u8]) -> Result<Vec<u8>, LoadError> {
        let blob = self.blob::<format::UiLayout>(id, bytes)?;
        let meta = one::<format::LayoutMeta>(&blob)?;
        let data = blob.raw("data")?;
        if data.len() != meta.data_bytes as usize {
            return Err(invalid(
                &blob,
                "native layout payload length differs from metadata",
            ));
        }
        Ok(data.to_vec())
    }

    /// Decodes a sound blob (the QOA or Opus stays encoded until
    /// [`CookedSound::decode`]).
    pub fn sound(&self, id: &str, bytes: &[u8]) -> Result<CookedSound, LoadError> {
        let blob = self.blob::<format::Sound>(id, bytes)?;
        let meta = one::<SoundMeta>(&blob)?;
        let (qoa, opus) = match meta.codec {
            format::sound_codec::QOA => (blob.raw("qoa")?.to_vec(), Vec::new()),
            format::sound_codec::OPUS => (Vec::new(), blob.raw("opus")?.to_vec()),
            c => return Err(invalid(&blob, format!("unknown sound codec {c}"))),
        };
        Ok(CookedSound {
            id: asset_id(id).to_string(),
            meta,
            qoa,
            opus,
        })
    }

    /// Reads a video blob's meta row (a clip's frames are the texture array
    /// `<id>#frames`, a stream's the `og.VideoStream` `<id>#stream`; its
    /// sound `<id>#audio`).
    pub fn video(&self, id: &str, bytes: &[u8]) -> Result<format::VideoMeta, LoadError> {
        let blob = self.blob::<format::Video>(id, bytes)?;
        let meta = one::<format::VideoMeta>(&blob)?;
        if meta.frames == 0 || meta.fps == 0 {
            return Err(invalid(&blob, "a video with no frames or no rate"));
        }
        Ok(meta)
    }

    /// Reads a video stream's index: its shape, its codec configuration
    /// and each frame's place in its chunk ([`video_stream_of`] with this
    /// bundle's stamp).
    pub fn video_stream(&self, id: &str, bytes: &[u8]) -> Result<CookedVideoStream, LoadError> {
        let o = self.output(id)?;
        video_stream_of(bytes, &o.file, o.stamp, id)
    }

    /// Reads chunk `id` of a video stream ([`video_chunk_of`] with this
    /// bundle's stamp).
    pub fn video_chunk(&self, id: &str, bytes: &[u8]) -> Result<CookedVideoChunk, LoadError> {
        let o = self.output(id)?;
        video_chunk_of(bytes, &o.file, o.stamp)
    }

    /// Decodes a texture array blob: its shape and its layers' texture ids
    /// (each an `og.Texture` of its own, loaded as any texture).
    pub fn texture_array(&self, id: &str, bytes: &[u8]) -> Result<CookedTextureArray, LoadError> {
        let blob = self.blob::<format::TextureArray>(id, bytes)?;
        let meta = one::<format::TextureArrayMeta>(&blob)?;
        let rows = table::<format::ArrayLayerRow>(&blob, "layers")?;
        let strings = blob.raw("strings")?;
        let layers = rows
            .iter()
            .map(|r| {
                pool_str(strings, r.name_offset, r.name_len)
                    .map(str::to_string)
                    .ok_or_else(|| invalid(&blob, "layer name out of range"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if layers.len() != meta.layers as usize || layers.is_empty() {
            return Err(invalid(&blob, "layer count disagrees with the meta row"));
        }
        Ok(CookedTextureArray {
            id: asset_id(id).to_string(),
            meta,
            layers,
        })
    }

    /// Reads a chunk of a sound cooked in chunks (`<id>#chunk<n>`,
    /// [`chunk_id`]): its index and its QOA frames or Opus blocks.
    pub fn sound_chunk(&self, id: &str, bytes: &[u8]) -> Result<(u32, Vec<u8>), LoadError> {
        let blob = self.blob::<format::SoundChunk>(id, bytes)?;
        let meta = one::<format::SoundChunkMeta>(&blob)?;
        let data = blob.raw("opus").or_else(|_| blob.raw("qoa"))?;
        Ok((meta.chunk, data.to_vec()))
    }

    /// Decodes a font blob, inflating its atlas pages.
    pub fn font(&self, id: &str, bytes: &[u8]) -> Result<CookedFont, LoadError> {
        let blob = self.blob::<format::Font>(id, bytes)?;
        let meta = one::<FontMeta>(&blob)?;
        let glyphs = blob
            .table::<GlyphRow>("glyphs", row_hash::<GlyphRow>())?
            .into_owned();
        let mut pages = Vec::new();
        for p in 0..meta.page_count {
            let ktx = blob.raw(&format!("atlas.{p}"))?;
            let (width, height, rgba) =
                ktx2::decode_rgba8(ktx, 0).map_err(|r| invalid(&blob, r))?;
            pages.push(TextureData {
                width,
                height,
                rgba,
                color_space: ColorSpace::Linear,
                mips: Mips::None,
            });
        }
        let kerning = blob
            .table::<KernRow>("kerning", row_hash::<KernRow>())?
            .into_owned();
        Ok(CookedFont {
            id: asset_id(id).to_string(),
            meta,
            glyphs,
            kerning,
            pages,
            file: blob.raw_opt("file").map(<[u8]>::to_vec),
            pixel: blob
                .raw_opt("pixel")
                .and_then(|b| std::str::from_utf8(b).ok()?.parse().ok())
                .unwrap_or(0),
            names: blob
                .raw("names")
                .ok()
                .map(|b| {
                    String::from_utf8_lossy(b)
                        .split('\n')
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            tones: blob
                .raw_opt("tones")
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .unwrap_or_default(),
        })
    }

    /// Decodes a scene blob.
    pub fn scene(&self, id: &str, bytes: &[u8]) -> Result<SceneDesc, LoadError> {
        let blob = self.blob::<format::Scene>(id, bytes)?;
        SceneDesc::decode(asset_id(id), &blob)
    }

    /// The clip names of an animation blob (`<model>#anim`), in glTF order,
    /// without decoding its clips (what `GltfInfo.animations` lists).
    pub fn clip_names(&self, id: &str, bytes: &[u8]) -> Result<Vec<String>, LoadError> {
        let blob = self.blob::<format::Animation>(id, bytes)?;
        let clips = table::<ClipRow>(&blob, "clips")?;
        let strings = blob.raw("strings")?;
        clips
            .iter()
            .map(|c| {
                pool_str(strings, c.name_offset, c.name_len)
                    .map(str::to_string)
                    .ok_or_else(|| invalid(&blob, "clip name out of range"))
            })
            .collect()
    }

    /// Reads and decodes a model (native).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_model(&self, id: &str) -> Result<CookedModel, LoadError> {
        self.model(id, &self.read(id)?)
    }

    /// Reads a texture (native).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_texture(&self, id: &str) -> Result<CookedTexture, LoadError> {
        self.texture(id, &self.read(id)?)
    }

    /// Reads a texture array (native): its size, kind and layer ids.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_texture_array(&self, id: &str) -> Result<CookedTextureArray, LoadError> {
        self.texture_array(id, &self.read(id)?)
    }

    /// Reads a sound (native).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_sound(&self, id: &str) -> Result<CookedSound, LoadError> {
        self.sound(id, &self.read(id)?)
    }

    /// Reads a font (native).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_font(&self, id: &str) -> Result<CookedFont, LoadError> {
        self.font(id, &self.read(id)?)
    }

    /// Reads a scene (native).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_scene(&self, id: &str) -> Result<SceneDesc, LoadError> {
        self.scene(id, &self.read(id)?)
    }

    /// The hash a bake keys the static model `id` on:
    /// [`crate::lightmap::geometry_hash`] of the LOD-0 parts
    /// [`CookedModel::add_to`] adds, read from the blob (its textures are
    /// not decoded: the geometry does not depend on them).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn model_geometry_hash(&self, id: &str) -> Result<u64, LoadError> {
        let model = self.load_model(id)?;
        let mut scene = Meshes::default();
        let parts = model.add_to_with(&mut scene, &[]);
        Ok(crate::lightmap::geometry_hash(
            parts.parts.iter().filter_map(|&(m, _, _)| scene.mesh(m)),
        ))
    }

    /// Reads a model and transcodes its textures to RGBA8 (native, feature
    /// `transcode`): everything [`CookedModel::add_to`] needs.
    #[cfg(all(feature = "transcode", not(target_arch = "wasm32")))]
    pub fn load_model_with_textures(
        &self,
        id: &str,
    ) -> Result<(CookedModel, Vec<TextureData>), LoadError> {
        let model = self.load_model(id)?;
        let textures = model
            .textures
            .iter()
            .map(|t| self.load_texture(&t.id)?.to_texture_data())
            .collect::<Result<Vec<_>, _>>()?;
        Ok((model, textures))
    }
}

/// What [`Bundle::model_geometry_hash`] adds a model to: a scene that
/// keeps its meshes, as og-render's `RenderScene` holds them, and nothing
/// else (no texture, material or instance is read back).
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Meshes {
    meshes: Vec<MeshData>,
    materials: usize,
}

#[cfg(not(target_arch = "wasm32"))]
impl SceneResources for Meshes {
    fn add_texture_source(&mut self, _: TextureSource) -> TextureHandle {
        TextureHandle::from_index(0)
    }
    fn set_texture_filter(&mut self, _: TextureHandle, _: og_render_data::TextureFilter) -> bool {
        true
    }
    fn add_material(&mut self, _: Material) -> MaterialHandle {
        self.materials += 1;
        MaterialHandle::from_index(self.materials - 1)
    }
    fn add_standard_material(&mut self, _: StandardMaterial) -> MaterialHandle {
        self.materials += 1;
        MaterialHandle::from_index(self.materials - 1)
    }
    fn standard_material(&self, _: MaterialHandle) -> Option<&StandardMaterial> {
        None
    }
    fn alias_material_when_alike(&mut self, _: MaterialHandle, _: MaterialHandle) -> bool {
        false
    }
    fn add_mesh(&mut self, mesh: MeshData) -> MeshHandle {
        self.meshes.push(mesh);
        MeshHandle::from_index(self.meshes.len() - 1)
    }
    fn mesh(&self, handle: MeshHandle) -> Option<&MeshData> {
        self.meshes.get(handle.index())
    }
    fn mesh_foliage(&self, _: MeshHandle) -> Option<&og_render_data::meshlet::MeshFoliage> {
        None
    }
    fn set_mesh_clusters(
        &mut self,
        _: MeshHandle,
        _: Option<og_render_data::meshlet::MeshClusters>,
    ) -> bool {
        true
    }
    fn set_mesh_foliage(
        &mut self,
        _: MeshHandle,
        _: Option<og_render_data::meshlet::MeshFoliage>,
    ) -> bool {
        true
    }
    fn add_instance(&mut self, _: MeshHandle, _: MaterialHandle, _: Mat4) {}
}

/// A refusal of `blob`'s content, for the loaders other crates keep.
pub fn invalid(blob: &Blob, reason: impl Into<String>) -> LoadError {
    LoadError::Invalid {
        path: blob.path().to_string(),
        reason: reason.into(),
    }
}

/// The one row of `blob`'s `meta` section.
pub fn one<T: og_core::Reflect + bytemuck::Pod>(blob: &Blob) -> Result<T, LoadError> {
    let rows = blob.table::<T>("meta", row_hash::<T>())?;
    rows.first()
        .copied()
        .ok_or_else(|| invalid(blob, "empty meta section"))
}

/// The rows of `blob`'s section `name`, borrowed zero-copy when aligned.
pub fn table_cow<'a, T: og_core::Reflect + bytemuck::Pod>(
    blob: &'a Blob<'a>,
    name: &str,
) -> Result<std::borrow::Cow<'a, [T]>, LoadError> {
    Ok(blob.table::<T>(name, row_hash::<T>())?)
}

/// The rows of `blob`'s section `name`, checked against `T`'s row hash.
pub fn table<T: og_core::Reflect + bytemuck::Pod>(
    blob: &Blob,
    name: &str,
) -> Result<Vec<T>, LoadError> {
    Ok(blob.table::<T>(name, row_hash::<T>())?.into_owned())
}

fn opt(i: u32) -> Option<usize> {
    (i != NONE).then_some(i as usize)
}

// ── E6: behaviours and navmeshes ─────────────────────────────────────────

impl Bundle {
    /// Native behaviour fields; decode with og-ai's `Behaviour::from_bytes`.
    pub fn behaviour_data(&self, id: &str, bytes: &[u8]) -> Result<Vec<u8>, LoadError> {
        let blob = self.blob::<format::Behaviour>(id, bytes)?;
        let meta = one::<format::BehaviourMeta>(&blob)?;
        let data = blob.raw("data")?;
        if data.len() != meta.data_bytes as usize {
            return Err(invalid(
                &blob,
                "the behaviour data length differs from its metadata",
            ));
        }
        Ok(data.to_vec())
    }

    /// Native dialogue or quest payload. og-story decodes and validates its
    /// fields; this layer owns the enclosing cooked format, not the feature.
    pub fn story_data(&self, id: &str, bytes: &[u8]) -> Result<Vec<u8>, LoadError> {
        let (data, blob) = match self.output(id)?.ty.as_str() {
            "og.Dialogue" => {
                let blob = self.blob::<format::Dialogue>(id, bytes)?;
                let meta = one::<format::DialogueMeta>(&blob)?;
                (blob.raw("data")?, (meta.data_bytes, blob))
            }
            _ => {
                let blob = self.blob::<format::Quest>(id, bytes)?;
                let meta = one::<format::QuestMeta>(&blob)?;
                (blob.raw("data")?, (meta.data_bytes, blob))
            }
        };
        if data.len() != blob.0 as usize {
            return Err(invalid(
                &blob.1,
                "native story data length does not match metadata",
            ));
        }
        Ok(data.to_vec())
    }

    /// Native reflected rows and stable identities, never author source text.
    pub fn table(&self, id: &str, bytes: &[u8]) -> Result<og_core::table::Table, LoadError> {
        let blob = self.blob::<format::Table>(id, bytes)?;
        let meta = one::<format::TableMeta>(&blob)?;
        let schema = og_core::Schema::from_json(
            std::str::from_utf8(blob.raw("schema")?).map_err(|e| invalid(&blob, e.to_string()))?,
        )
        .map_err(|e| invalid(&blob, e.to_string()))?;
        #[derive(serde::Deserialize)]
        struct Info(
            String,
            Vec<String>,
            BTreeMap<String, String>,
            BTreeMap<usize, serde_json::Map<String, serde_json::Value>>,
        );
        let Info(locale, ids, strings, bindings) =
            serde_json::from_slice(blob.raw("info")?).map_err(|e| invalid(&blob, e.to_string()))?;
        let (bytes, stride) = blob.rows("rows", schema.layout_hash())?;
        let size = og_core::Layout::of(&schema).size();
        if stride != size.max(1)
            || ids.len() != meta.row_count as usize
            || bytes.len() / stride != ids.len()
            || locale.is_empty()
        {
            return Err(invalid(
                &blob,
                "table row count, stride or locale is invalid",
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        let rows = ids
            .into_iter()
            .zip(bytes.chunks_exact(stride))
            .map(|(id, bytes)| {
                if id.is_empty() || !seen.insert(id.clone()) {
                    return Err(invalid(&blob, "empty or duplicate table row ID"));
                }
                schema
                    .check_packed(&bytes[..size])
                    .map_err(|e| invalid(&blob, e.to_string()))?;
                Ok(og_core::table::Row {
                    id,
                    bytes: bytes[..size].to_vec(),
                })
            })
            .collect::<Result<Vec<_>, LoadError>>()?;
        for (row, fields) in &bindings {
            if *row >= rows.len() || fields.keys().any(|f| schema.field_index(f).is_none()) {
                return Err(invalid(&blob, "table relocation is out of range"));
            }
        }
        Ok(og_core::table::Table {
            schema,
            locale,
            rows,
            strings,
            bindings,
        })
    }

    /// The look of a look blob (`og.Look`): flattened and checked by the
    /// cook; the assets it names are the caller's to load.
    pub fn look(&self, id: &str, bytes: &[u8]) -> Result<crate::look::LookFile, LoadError> {
        let blob = self.blob::<format::Look>(id, bytes)?;
        let meta = one::<format::LookMeta>(&blob)?;
        let data = blob.raw("data")?;
        if data.len() != meta.data_bytes as usize {
            return Err(invalid(
                &blob,
                "native look length differs from its metadata",
            ));
        }
        crate::look::LookFile::from_bytes(data).map_err(|e| invalid(&blob, e))
    }

    /// The colours of a palette blob (`og.Palette`): sRGB, in file order.
    pub fn palette(&self, id: &str, bytes: &[u8]) -> Result<Vec<[u8; 3]>, LoadError> {
        let blob = self.blob::<format::Palette>(id, bytes)?;
        let meta = one::<format::PaletteMeta>(&blob)?;
        let rgb = blob.raw("rgb")?;
        let n = meta.count as usize;
        if n == 0 || n > 256 || rgb.len() < n * 3 {
            return Err(invalid(
                &blob,
                format!("a palette of {n} colours in {} bytes", rgb.len()),
            ));
        }
        Ok(rgb[..n * 3].as_chunks::<3>().0.to_vec())
    }

    /// The authored reaction and its head-local hand contact.
    pub fn motion_action(
        &self,
        id: &str,
        bytes: &[u8],
    ) -> Result<crate::motion_action::MotionAction, LoadError> {
        let blob = self.blob::<format::MotionAction>(id, bytes)?;
        let meta = one::<format::MotionActionMeta>(&blob)?;
        let strings = blob.raw("strings")?;
        let text = |offset: u32, len: u32| {
            (offset as usize)
                .checked_add(len as usize)
                .and_then(|end| strings.get(offset as usize..end))
                .and_then(|t| std::str::from_utf8(t).ok())
                .map(str::to_string)
                .ok_or_else(|| invalid(&blob, "motion-action string is out of range or not UTF-8"))
        };
        let action = crate::motion_action::MotionAction {
            source: text(meta.source_offset, meta.source_len)?,
            clip: text(meta.clip_offset, meta.clip_len)?,
            rig: text(meta.rig_offset, meta.rig_len)?,
            hold_start: meta.hold_start,
            hold_end: meta.hold_end,
            hand: match meta.hand {
                0 => "",
                1 => "left",
                2 => "right",
                _ => return Err(invalid(&blob, "invalid motion-action hand")),
            }
            .into(),
            hand_target: [meta.target_x, meta.target_y, meta.target_z],
        };
        action.validate().map_err(|e| invalid(&blob, e))?;
        Ok(action)
    }

    /// An og-motion-train file (`og.MotionFile`): the safetensors bytes the
    /// cook checked, whole.
    pub fn motion_file(&self, id: &str, bytes: &[u8]) -> Result<Vec<u8>, LoadError> {
        let blob = self.blob::<format::MotionFile>(id, bytes)?;
        let meta = one::<format::MotionFileMeta>(&blob)?;
        let file = blob.raw("file")?;
        file.get(..meta.bytes as usize)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| invalid(&blob, "the motion file is shorter than its meta says"))
    }

    /// Decodes a lightmap blob (`og.Lightmap`): native bindings and its
    /// pages (RGBA f16 bits per page).
    pub fn lightmap(&self, id: &str, bytes: &[u8]) -> Result<CookedLightmap, LoadError> {
        let blob = self.blob::<format::Lightmap>(id, bytes)?;
        crate::lightmap::cooked::decode(&blob)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_lightmap(&self, id: &str) -> Result<CookedLightmap, LoadError> {
        self.lightmap(id, &self.read(id)?)
    }

    /// Decodes a scene's HLOD tree (`og.Hlod`, `<scene>#hlod`).
    pub fn hlod(&self, id: &str, bytes: &[u8]) -> Result<crate::hlod::Hlod, LoadError> {
        let blob = self.blob::<format::Hlod>(id, bytes)?;
        let meta = one::<format::HlodMeta>(&blob)?;
        let nodes = table::<format::HlodNodeRow>(&blob, "nodes")?;
        let members = table::<format::HlodMemberRow>(&blob, "members")?;
        let cells = table::<format::HlodCellRow>(&blob, "cells")?;
        crate::hlod::Hlod::from_rows(&meta, &nodes, &members, &cells).map_err(|e| invalid(&blob, e))
    }

    /// The asset bytes of a fracture blob (`og.Fracture`, a model's
    /// `#fracture`), for `og_physics_data::fracture::FractureAsset::from_bytes`.
    pub fn fracture(&self, id: &str, bytes: &[u8]) -> Result<Vec<u8>, LoadError> {
        let blob = self.blob::<format::Fracture>(id, bytes)?;
        let meta = one::<format::FractureMeta>(&blob)?;
        Ok(blob
            .raw("asset")?
            .get(..meta.asset_bytes as usize)
            .ok_or_else(|| invalid(&blob, "the fracture asset is cut short"))?
            .to_vec())
    }

    /// Decodes a timeline blob (`og.TimelineAsset`): binary encoded by og-timeline.
    pub fn timeline(&self, id: &str, bytes: &[u8]) -> Result<og_timeline::Timeline, LoadError> {
        let blob = self.blob::<format::Timeline>(id, bytes)?;
        let meta = one::<format::TimelineMeta>(&blob)?;
        let data = blob
            .raw("data")?
            .get(..meta.data_bytes as usize)
            .ok_or_else(|| invalid(&blob, "the timeline data is cut short"))?;
        og_timeline::Timeline::from_bytes(data).map_err(|e| invalid(&blob, e))
    }

    /// A navmesh blob's agent profiles (the `profiles` section, the
    /// names one per line, the blob's own tables' first): empty for a
    /// navmesh of one unnamed agent.
    pub fn navmesh_profiles(&self, id: &str, bytes: &[u8]) -> Result<Vec<String>, LoadError> {
        let blob = self.blob::<format::NavMesh>(id, bytes)?;
        let Some(list) = blob.raw_opt("profiles") else {
            return Ok(Vec::new());
        };
        let text = std::str::from_utf8(list)
            .map_err(|_| invalid(&blob, "the profiles section is not UTF-8"))?;
        Ok(text.split('\n').map(str::to_string).collect())
    }

    /// The navmesh blob of agent profile `profile` inside `bytes` (the
    /// blob itself for its first profile, or `""`), which
    /// og-ai's `nav::cooked::BundleNav` loaders (`navmesh`, `navmesh_areas`,
    /// `navmesh_links`)
    /// read like any other; `None` for a profile it does not have.
    pub fn navmesh_profile<'b>(
        &self,
        id: &str,
        bytes: &'b [u8],
        profile: &str,
    ) -> Result<Option<&'b [u8]>, LoadError> {
        let names = self.navmesh_profiles(id, bytes)?;
        if profile.is_empty() || names.first().is_some_and(|n| n == profile) {
            return Ok(Some(bytes));
        }
        if !names.iter().any(|n| n == profile) {
            return Ok(None);
        }
        let blob = self.blob::<format::NavMesh>(id, bytes)?;
        Ok(Some(blob.raw(&format!("profile.{profile}"))?))
    }
}

// ── E6: string tables ────────────────────────────────────────────────────

impl Bundle {
    /// The hyphenation dictionaries a font pack blob (`og.FontPack`) ships
    /// for the game's locales (when it declares `hyphens: auto`), by
    /// language.
    pub fn font_pack_hyphenation(
        &self,
        id: &str,
        bytes: &[u8],
    ) -> Result<Vec<(String, Vec<u8>)>, LoadError> {
        let blob = self.blob::<format::FontPack>(id, bytes)?;
        Ok(blob
            .sections()
            .iter()
            .filter_map(|s| {
                let language = s.name.strip_prefix("hyphenation:")?;
                let bytes = blob.raw(s.name).ok()?;
                Some((language.to_string(), bytes.to_vec()))
            })
            .collect())
    }

    /// The bytes of a font pack's ICU word dictionary (`og.WordDictionary`,
    /// `<pack>#<dictionary>`), as og-i18n's `segmenter` installs them.
    pub fn word_dictionary<'b>(&self, id: &str, bytes: &'b [u8]) -> Result<&'b [u8], LoadError> {
        let blob = self.blob::<format::WordDictionary>(id, bytes)?;
        Ok(blob.raw("data")?)
    }
}

/// Returns true iff `path` is a non-empty relative path confined beneath a root
/// directory (no NUL, backslash, leading slash, URI scheme, Windows drive prefix,
/// or `..` traversal component).
pub(crate) fn is_confined_relative_path(path: &str) -> bool {
    if path.is_empty() || path.contains('\0') || path.contains('\\') || path.starts_with('/') {
        return false;
    }
    let has_drive =
        path.as_bytes().get(1) == Some(&b':') && path.as_bytes()[0].is_ascii_alphabetic();
    if has_drive || path.contains("://") {
        return false;
    }
    let mut has_component = false;
    for seg in path.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return false;
        }
        has_component = true;
    }
    has_component
}

#[cfg(test)]
mod security_tests {
    use super::*;

    #[test]
    fn rejects_path_traversal_and_untrusted_oom_inputs() {
        assert!(is_confined_relative_path("models/hero.ogb"));
        assert!(is_confined_relative_path("./a/b.ogb"));
        for bad in [
            "",
            "/etc/passwd",
            "../secret.ogb",
            "a/../../secret.ogb",
            r"a\b.ogb",
            "C:/Windows/win.ini",
            "file:///etc/passwd",
            "a\0b.ogb",
            ".",
        ] {
            assert!(!is_confined_relative_path(bad), "expected `{bad}` rejected");
        }

        // 36-byte HDR claiming width = 4_294_967_295 must be rejected without OOM.
        let hdr_oom = b"#?RADIANCE\n\n-Y 1 +X 4294967295\n".to_vec();
        assert!(hdr::HdrRows::new(hdr_oom).is_err());

        // Old-RLE HDR with >4 repeated [1, 1, 1, 0] shift tokens must not shift-overflow.
        let mut hdr_shift = b"#?RADIANCE\n\n-Y 1 +X 64\n".to_vec();
        hdr_shift.extend_from_slice(&[10, 20, 30, 128]); // seed pixel
        for _ in 0..10 {
            hdr_shift.extend_from_slice(&[1, 1, 1, 0]);
        }
        let mut rows = hdr::HdrRows::new(hdr_shift).expect("small header ok");
        let mut rgb = Vec::new();
        assert!(rows.next_row(&mut rgb).is_err());

        // 16-byte QOA claiming u32::MAX frames must fail cleanly without 68 GB OOM.
        let mut qoa_oom = Vec::new();
        qoa_oom.extend_from_slice(b"qoaf");
        qoa_oom.extend_from_slice(&u32::MAX.to_be_bytes());
        // Frame header: 2 ch, 48000 Hz, 256 len, 0 size (truncated)
        let fh: u64 = (2u64 << 56) | (48_000u64 << 32) | (256u64 << 16) | 8u64;
        qoa_oom.extend_from_slice(&fh.to_be_bytes());
        assert!(crate::qoa::decode(&qoa_oom).is_err());

        // Meshopt decode with huge vertex_count / index_count must fail without OOM.
        assert!(crate::meshopt_codec::decode_vertex_buffer(&[0xa0; 16], 100_000_000, 64).is_err());
        assert!(crate::meshopt_codec::decode_index_buffer(&[0xe1; 16], 100_000_000).is_err());
    }
}
