//! Canonical in-memory intermediate representation (`CookModelIr`) for zero-roundtrip
//! model authoring, normalization, geometry deduplication, and in-memory collider baking.
//!
//! Coordinate contract: **metres, `+Y-up`, `+Z-front`, right-handed**.
//! All procedural, voxel, district, fracture, HLOD, and glTF model paths produce and
//! consume `CookModelIr` directly in memory with zero intermediate GLB serialization.

use glam::{Mat4, Quat, Vec3};

/// Canonical in-memory model IR shared across `og-conform` and `og-cook`.
#[derive(Clone, Debug, Default)]
pub struct CookModelIr {
    pub primitives: Vec<IrPrimitive>,
    pub meshes: Vec<IrMesh>,
    pub materials: Vec<IrMaterial>,
    pub images: Vec<IrImage>,
    pub nodes: Vec<IrNode>,
    pub scenes: Vec<IrScene>,
    pub default_scene: Option<u32>,
    pub skins: Vec<IrSkin>,
    pub animations: Vec<IrClip>,
    pub morph_targets: Vec<IrMorphTarget>,
    pub lights: Vec<IrLight>,
    pub instances: Vec<IrInstance>,
    pub variants: Vec<IrMaterialVariant>,
    pub foliage: Vec<IrFoliageData>,
    /// Semantic anchors preserved from `og-shape` / autorig / importer for QA & sockets.
    pub semantic_anchors: Vec<IrAnchor>,
}

/// One mesh primitive in canonical metres (`+Y-up`, `+Z-front`, right-handed).
#[derive(Clone, Debug, Default)]
pub struct IrPrimitive {
    pub material: Option<u32>,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub tangents: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[u8; 4]>,
    /// Non-empty indicates a skinned primitive (up to 4 influences per vertex).
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    /// Deterministic 128-bit BLAKE3 content hash over normalized geometry streams,
    /// used directly as the cook-time deduplication key (`_geom/<hex32>`).
    pub geometry_hash: [u8; 16],
}

impl IrPrimitive {
    /// Computes the deterministic 128-bit BLAKE3 geometry content hash over
    /// positions, normals, tangents, UVs, colors, and triangle indices.
    pub fn compute_geometry_hash(&self) -> [u8; 16] {
        let mut hasher = blake3::Hasher::new();
        hasher.update(&(self.positions.len() as u64).to_le_bytes());
        for p in &self.positions {
            for f in p {
                hasher.update(&canonical_f32(*f).to_le_bytes());
            }
        }
        hasher.update(&(self.normals.len() as u64).to_le_bytes());
        for n in &self.normals {
            for f in n {
                hasher.update(&canonical_f32(*f).to_le_bytes());
            }
        }
        hasher.update(&(self.tangents.len() as u64).to_le_bytes());
        for t in &self.tangents {
            for f in t {
                hasher.update(&canonical_f32(*f).to_le_bytes());
            }
        }
        hasher.update(&(self.uvs.len() as u64).to_le_bytes());
        for uv in &self.uvs {
            for f in uv {
                hasher.update(&canonical_f32(*f).to_le_bytes());
            }
        }
        hasher.update(&(self.colors.len() as u64).to_le_bytes());
        for c in &self.colors {
            hasher.update(c);
        }
        hasher.update(&(self.indices.len() as u64).to_le_bytes());
        for &idx in &self.indices {
            hasher.update(&idx.to_le_bytes());
        }
        let digest = hasher.finalize();
        let mut out = [0u8; 16];
        out.copy_from_slice(&digest.as_bytes()[..16]);
        out
    }

    /// Recomputes and stores [`Self::geometry_hash`].
    pub fn refresh_geometry_hash(&mut self) -> [u8; 16] {
        let h = self.compute_geometry_hash();
        self.geometry_hash = h;
        h
    }

    /// Returns the content-addressed `_geom/<hex32>` chunk ID for this primitive.
    pub fn geometry_chunk_id(&self) -> String {
        og_bundle::format::geometry_chunk_id(&self.geometry_hash)
    }

    /// Whether this primitive carries skeletal skinning data.
    #[inline]
    pub fn is_skinned(&self) -> bool {
        !self.joints.is_empty() && self.joints.len() == self.weights.len()
    }
}

#[inline]
fn canonical_f32(v: f32) -> f32 {
    if v == 0.0 { 0.0 } else { v }
}

#[derive(Clone, Debug, Default)]
pub struct IrMesh {
    pub name: String,
    pub primitives: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct IrMaterial {
    pub name: String,
    pub base_color: [f32; 4],
    pub emissive: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub normal_scale: f32,
    pub occlusion_strength: f32,
    pub alpha_mode: u32,
    pub alpha_cutoff: f32,
    pub double_sided: bool,
    pub unlit: bool,
    pub base_color_image: Option<u32>,
    pub metallic_roughness_image: Option<u32>,
    pub normal_image: Option<u32>,
    pub emissive_image: Option<u32>,
    pub occlusion_image: Option<u32>,
}

impl Default for IrMaterial {
    fn default() -> Self {
        Self {
            name: String::new(),
            base_color: [1.0, 1.0, 1.0, 1.0],
            emissive: [0.0, 0.0, 0.0],
            metallic: 0.0,
            roughness: 0.5,
            normal_scale: 1.0,
            occlusion_strength: 1.0,
            alpha_mode: 0,
            alpha_cutoff: 0.5,
            double_sided: false,
            unlit: false,
            base_color_image: None,
            metallic_roughness_image: None,
            normal_image: None,
            emissive_image: None,
            occlusion_image: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct IrImage {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// Raw RGBA8 pixels (length = `width * height * 4`) or encoded payload bytes.
    pub rgba: Vec<u8>,
    pub srgb: bool,
    pub encoded_bytes: usize,
}

impl IrImage {
    /// Reported byte footprint (encoded bytes when available, else RGBA8 uncompressed).
    pub fn byte_size(&self) -> u64 {
        if self.encoded_bytes > 0 {
            self.encoded_bytes as u64
        } else if !self.rgba.is_empty() {
            self.rgba.len() as u64
        } else {
            u64::from(self.width) * u64::from(self.height) * 4
        }
    }
}

#[derive(Clone, Debug)]
pub struct IrNode {
    pub name: String,
    pub parent: Option<u32>,
    pub mesh: Option<u32>,
    pub skin: Option<u32>,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub visible: bool,
}

impl Default for IrNode {
    fn default() -> Self {
        Self {
            name: String::new(),
            parent: None,
            mesh: None,
            skin: None,
            translation: [0.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0, 1.0, 1.0],
            visible: true,
        }
    }
}

impl IrNode {
    pub fn local_matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(
            Vec3::from_array(self.scale),
            Quat::from_array(self.rotation),
            Vec3::from_array(self.translation),
        )
    }
}

#[derive(Clone, Debug, Default)]
pub struct IrScene {
    pub name: String,
    pub roots: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct IrSkin {
    pub name: String,
    pub joints: Vec<u32>,
    pub joint_names: Vec<String>,
    pub inverse_bind_matrices: Vec<[[f32; 4]; 4]>,
    pub skeleton_root: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct IrClipChannel {
    pub node: u32,
    pub path: IrChannelPath,
    pub times: Vec<f32>,
    pub values: Vec<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IrChannelPath {
    #[default]
    Translation,
    Rotation,
    Scale,
    Weights,
}

#[derive(Clone, Debug, Default)]
pub struct IrClip {
    pub name: String,
    pub duration: f32,
    pub channels: Vec<IrClipChannel>,
}

#[derive(Clone, Debug, Default)]
pub struct IrMorphTarget {
    pub primitive: u32,
    pub name: String,
    pub position_deltas: Vec<[f32; 3]>,
    pub normal_deltas: Vec<[f32; 3]>,
}

#[derive(Clone, Debug, Default)]
pub struct IrLight {
    pub node: u32,
    pub kind: u32,
    pub color: [f32; 3],
    pub intensity: f32,
    pub range: f32,
    pub inner_cone: f32,
    pub outer_cone: f32,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct IrInstance {
    pub node: u32,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}

#[derive(Clone, Debug, Default)]
pub struct IrMaterialVariant {
    pub name: String,
    pub mappings: Vec<(u32, u32)>,
}

#[derive(Clone, Debug, Default)]
pub struct IrFoliageData {
    pub primitive: u32,
    pub branch: Vec<[f32; 4]>,
    pub leaf: Vec<[f32; 4]>,
    pub is_leaf_cards: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct IrAnchor {
    pub part_id: String,
    pub name: String,
    pub position: [f32; 3],
    pub normal: [f32; 3],
}

impl CookModelIr {
    /// Ensures every primitive has an up-to-date deterministic `geometry_hash`.
    pub fn ensure_geometry_hashes(&mut self) {
        for prim in &mut self.primitives {
            if prim.geometry_hash == [0u8; 16] {
                prim.refresh_geometry_hash();
            }
        }
    }

    /// Recomputes `geometry_hash` unconditionally on every primitive.
    pub fn refresh_all_geometry_hashes(&mut self) {
        for prim in &mut self.primitives {
            prim.refresh_geometry_hash();
        }
    }

    /// Axis-aligned bounds across all primitive vertices in metres.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut mn = [f32::MAX; 3];
        let mut mx = [f32::MIN; 3];
        let mut any = false;
        for prim in &self.primitives {
            for &p in &prim.positions {
                any = true;
                for a in 0..3 {
                    mn[a] = mn[a].min(p[a]);
                    mx[a] = mx[a].max(p[a]);
                }
            }
        }
        if !any { ([0.0; 3], [0.0; 3]) } else { (mn, mx) }
    }

    /// Total triangle count across all primitives.
    pub fn triangle_count(&self) -> u32 {
        self.primitives
            .iter()
            .map(|p| (p.indices.len() / 3) as u32)
            .sum()
    }

    /// Total vertex count across all primitives.
    pub fn vertex_count(&self) -> u32 {
        self.primitives
            .iter()
            .map(|p| p.positions.len() as u32)
            .sum()
    }

    /// Total texture bytes across all attached images (real non-zero accounting).
    pub fn texture_bytes(&self) -> u64 {
        self.images.iter().map(IrImage::byte_size).sum()
    }

    /// Whether any primitive or skin carries skeletal skinning data.
    pub fn is_skinned(&self) -> bool {
        !self.skins.is_empty() || self.primitives.iter().any(IrPrimitive::is_skinned)
    }

    /// Builds a single-mesh, single-node `CookModelIr` directly from raw
    /// triangle buffers in memory (0 GLB round-trips).
    pub fn from_raw_mesh(
        name: impl Into<String>,
        positions: Vec<[f32; 3]>,
        normals: Vec<[f32; 3]>,
        uvs: Vec<[f32; 2]>,
        indices: Vec<u32>,
    ) -> Self {
        let name = name.into();
        let mut prim = IrPrimitive {
            material: Some(0),
            positions,
            normals,
            uvs,
            indices,
            ..Default::default()
        };
        prim.refresh_geometry_hash();
        Self {
            primitives: vec![prim],
            meshes: vec![IrMesh {
                name: name.clone(),
                primitives: vec![0],
            }],
            materials: vec![IrMaterial {
                name: "default".into(),
                ..Default::default()
            }],
            nodes: vec![IrNode {
                name: name.clone(),
                mesh: Some(0),
                ..Default::default()
            }],
            scenes: vec![IrScene {
                name,
                roots: vec![0],
            }],
            default_scene: Some(0),
            ..Default::default()
        }
    }
}
