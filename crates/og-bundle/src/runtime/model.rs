//! Decoded models, materials, primitives and renderer insertion.

use super::*;

/// One level of detail of a [`CookedPrimitive`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lod {
    pub first: usize,
    pub count: usize,
    /// The level's largest distance from the full mesh, both ways, in the
    /// model's units (0 for LOD 0).
    pub error: f32,
    /// Its range of [`CookedPrimitive::clusters`] (count 0: none).
    pub cluster_first: usize,
    pub cluster_count: usize,
    /// A reparameterised level's own material, otherwise the primitive's.
    pub material: Option<usize>,
    /// How much larger a thinned level of leaf cards draws each leaf about
    /// its anchor ([`CookedPrimitive::foliage`]'s): 1 where the vertices
    /// are. [`CookedPrimitive::mesh_compact`] places them so.
    pub leaf_scale: f32,
}

impl Default for Lod {
    fn default() -> Self {
        Self {
            first: 0,
            count: 0,
            error: 0.0,
            cluster_first: 0,
            cluster_count: 0,
            material: None,
            leaf_scale: 1.0,
        }
    }
}

/// A decoded mesh primitive: every LOD shares the vertices.
#[derive(Clone, Debug, PartialEq)]
pub struct CookedPrimitive {
    pub material: usize,
    /// Each with its cooked tangent (`w` the bitangent sign), or zeros.
    pub vertices: Vec<Vertex>,
    /// All LODs' triangles, LOD 0 first.
    pub indices: Vec<u32>,
    pub lods: Vec<Lod>,
    /// Every level's clusters (og-render's `meshlet`), each a range of
    /// `cluster_indices`; empty for a primitive made without them.
    pub clusters: Vec<og_render_data::meshlet::Cluster>,
    /// Whether they are a DAG, each selected on its own
    /// (`og_render_data::meshlet::MeshClusters::dag`).
    pub cluster_dag: bool,
    /// Draw order only: the simulation mesh keeps `indices` and its vertex order.
    /// As [`og_render_data::meshlet::MeshClusters::indices`].
    pub cluster_indices: Vec<u32>,
    /// Exact local bounds of the source positions.
    pub min: Vec3,
    pub max: Vec3,
    /// The raycast BVH over LOD 0 the cook built (`None`: cooked with
    /// `raycast false`, or a blob of a cook before it): put together over
    /// [`CookedPrimitive::mesh`]`(0)` by [`CookedPrimitive::bvh`].
    pub bvh_parts: Option<(Vec<og_render_data::geometry::BvhNode>, Vec<u32>)>,
    /// The triangle-mesh collider the cook baked over [`Self::mesh`]`(0)`
    /// (`model { collider true|convex|vhacd }`): og-physics' `bake_collider` bytes, for
    /// `PhysicsSystem::set_baked_collider`. `None`: none was baked.
    pub collider: Option<Vec<u8>>,
    /// Its vertices' foliage (glTF `_OG_PIVOT`, `_OG_ANCHOR`), one per
    /// vertex in [`Self::vertices`]' order, whether its triangles are
    /// leaf cards and what its material makes of them; `None` without.
    /// [`CookedModel::mesh_foliage`] makes it og-render's.
    pub foliage: Option<(
        Vec<og_render_data::foliage::FoliageVertex>,
        bool,
        LeafSurface,
    )>,
    /// 128-bit cook-time geometry content hash (direct key for `GeometryCache`,
    /// 0 when uncooked).
    pub geom_hash: u128,
}

/// What a leaf primitive's material makes of its leaf cards
/// (`og.ModelFoliage`): the share of their area it covers and their mean
/// linear albedo over that area (vertex colour × base colour factor ×
/// texture; zero for a primitive that is not leaf cards).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafSurface {
    pub coverage: f32,
    pub albedo: Vec3,
    /// A mossy wood's ([`og_render_data::meshlet::MeshFoliage::moss`]).
    pub moss: Vec3,
}

/// A leaf card's one-sided area.
fn card_area([a, b, c]: &[Vec3; 3]) -> f32 {
    0.5 * (*b - *a).cross(*c - *a).length()
}

impl CookedPrimitive {
    /// Its full mesh's leaf cards (none for a primitive that is not leaf
    /// cards): each triangle and the share of it its material covers (a
    /// needle texture's card is mostly gaps the sky shows through).
    fn leaf_cards(&self) -> impl Iterator<Item = og_render_data::crown::CrownLeaf> + '_ {
        let cards = self.foliage.as_ref().filter(|f| f.1);
        cards.into_iter().flat_map(move |f| {
            let full = self.lods[0];
            let at = |i: u32| Vec3::from_array(self.vertices[i as usize].position);
            let covered = f.2.coverage.clamp(0.0, 1.0);
            self.indices[full.first..full.first + full.count]
                .as_chunks::<3>()
                .0
                .iter()
                .map(move |[i, j, k]| ([at(*i), at(*j), at(*k)], covered))
        })
    }

    /// The cooked raycast BVH over `mesh` (LOD 0's, as [`Self::mesh`]
    /// answers it), without building anything; `None` when none was cooked.
    pub fn bvh(&self, mesh: &MeshData) -> Option<Result<og_render_data::geometry::Bvh, String>> {
        let (nodes, tris) = self.bvh_parts.as_ref()?;
        Some(og_render_data::geometry::Bvh::from_parts(
            mesh,
            nodes.clone(),
            tris.clone(),
        ))
    }

    /// Consumes the cooked raycast BVH parts without cloning.
    pub fn take_bvh(
        &mut self,
        mesh: &MeshData,
    ) -> Option<Result<og_render_data::geometry::Bvh, String>> {
        let (nodes, tris) = self.bvh_parts.take()?;
        Some(og_render_data::geometry::Bvh::from_parts(mesh, nodes, tris))
    }

    /// Moves LOD 0's vertices and indices directly when this primitive has no
    /// coarser LODs that still need them; otherwise clones LOD 0.
    pub fn take_lod0_mesh(&mut self) -> MeshData {
        if self.lods.len() == 1
            && self.lods[0].first == 0
            && self.lods[0].count == self.indices.len()
        {
            MeshData {
                vertices: std::mem::take(&mut self.vertices),
                indices: std::mem::take(&mut self.indices),
            }
        } else {
            self.mesh(0)
        }
    }

    /// LOD 0 with its own vertices alone, numbered as they are: the cook
    /// orders a primitive's vertices by the first level that uses them.
    fn lone_lod0(&self) -> MeshData {
        let l = self.lods[0];
        let indices = self.indices[l.first..l.first + l.count].to_vec();
        let used = indices.iter().max().map_or(0, |&i| i as usize + 1);
        MeshData {
            vertices: self.vertices[..used].to_vec(),
            indices,
        }
    }

    /// Its levels as ranges of the cluster indices.
    fn cluster_levels(&self) -> Option<Vec<og_render_data::meshlet::ClusterLevel>> {
        self.lods
            .iter()
            .map(|l| {
                let range = l.cluster_first..l.cluster_first + l.cluster_count;
                let own = self.clusters.get(range.clone())?;
                Some(og_render_data::meshlet::ClusterLevel {
                    first: own.first()?.first,
                    count: own.iter().map(|c| c.triangles * 3).sum(),
                    error: l.error,
                    drawn: l.count as u32,
                    clusters: range.start as u32..range.end as u32,
                })
            })
            .collect()
    }

    /// Consumes the cooked cluster arrays without cloning.
    pub fn take_mesh_clusters(&mut self) -> Option<og_render_data::meshlet::MeshClusters> {
        let levels = self.cluster_levels()?;
        Some(og_render_data::meshlet::MeshClusters {
            levels,
            dag: self.cluster_dag,
            clusters: std::mem::take(&mut self.clusters),
            indices: std::mem::take(&mut self.cluster_indices),
        })
    }

    /// The geometry of one LOD (0 is the full mesh) for [`SceneResources::add_mesh`],
    /// over the shared vertices as stored: a thinned level's leaves at the
    /// full mesh's size ([`Lod::leaf_scale`]; [`Self::mesh_compact`] draws
    /// them as the level does).
    pub fn mesh(&self, lod: usize) -> MeshData {
        let l = self.lods[lod.min(self.lods.len() - 1)];
        MeshData {
            vertices: self.vertices.clone(),
            indices: self.indices[l.first..l.first + l.count].to_vec(),
        }
    }

    /// Every level with its clusters and indices, for
    /// [`SceneResources::set_mesh_clusters`] on [`Self::mesh`]`(0)`'s mesh;
    /// `None` when a level has none.
    pub fn mesh_clusters(&self) -> Option<og_render_data::meshlet::MeshClusters> {
        Some(og_render_data::meshlet::MeshClusters {
            levels: self.cluster_levels()?,
            dag: self.cluster_dag,
            clusters: self.clusters.clone(),
            indices: self.cluster_indices.clone(),
        })
    }

    pub fn triangle_count(&self, lod: usize) -> usize {
        self.lods[lod.min(self.lods.len() - 1)].count / 3
    }

    /// The geometry of one LOD with only the vertices it uses (a coarse
    /// level's own mesh: [`CookedModel::add_lod_levels`]).
    pub fn mesh_compact(&self, lod: usize) -> MeshData {
        let l = self.lods[lod.min(self.lods.len() - 1)];
        let own = self.indices[l.first..l.first + l.count].iter().copied();
        let foliage = self.foliage.as_ref().map(|(f, _, _)| &f[..]);
        og_render_data::meshlet::level_mesh(&self.vertices, foliage, l.leaf_scale, own).0
    }

    /// The vertex of the full mesh each vertex of [`Self::mesh_compact`]
    /// `(lod)` is, in its order: what carries a per-vertex stream the blob
    /// keeps beside the mesh (a skin's joints and weights) to that level.
    pub fn lod_sources(&self, lod: usize) -> Vec<u32> {
        let l = self.lods[lod.min(self.lods.len() - 1)];
        let own = self.indices[l.first..l.first + l.count].iter().copied();
        og_render_data::meshlet::level_vertices(self.vertices.len(), own).1
    }
}

/// A glTF mesh: a range of [`CookedModel::primitives`].
#[derive(Clone, Debug, PartialEq)]
pub struct CookedMesh {
    pub name: String,
    pub primitives: std::ops::Range<usize>,
}

/// Whether a triangle list is an open surface: an edge, its ends matched by
/// position, that one triangle alone uses (a card, a sheet, a shell with a
/// hole), so the back of the surface can be seen. A triangle without area
/// has no edges. Vertices split for a seam or a crease share their
/// position, so a closed shell stays closed.
pub fn open_surface(positions: &[[f32; 3]], indices: &[u32]) -> bool {
    use std::collections::HashMap;
    let mut ids: HashMap<[u32; 3], u32> = HashMap::new();
    let mut id = |i: u32| -> Option<u32> {
        // -0 and 0 are one place.
        let key = positions.get(i as usize)?.map(|v| (v + 0.0).to_bits());
        let next = ids.len() as u32;
        Some(*ids.entry(key).or_insert(next))
    };
    let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
    for t in indices.as_chunks::<3>().0 {
        let (Some(a), Some(b), Some(c)) = (id(t[0]), id(t[1]), id(t[2])) else {
            continue;
        };
        if a == b || b == c || c == a {
            continue;
        }
        for (u, v) in [(a, b), (b, c), (c, a)] {
            *edges.entry((u.min(v), u.max(v))).or_default() += 1;
        }
    }
    edges.values().any(|&n| n == 1)
}

/// Whether a glTF material marked `doubleSided` draws both faces: where a
/// back can be seen, through the surface (`opaque` false: alpha mask or
/// blend) or round its edge (`open`: one of its primitives is an
/// [`open_surface`]). A closed opaque shell shows no back from outside, so
/// it draws its front alone, the same picture for half the triangles
/// rasterised: most exporters mark every material double-sided.
pub fn both_faces(double_sided: bool, opaque: bool, open: bool) -> bool {
    double_sided && (!opaque || open)
}

/// A material with its textures as indices into [`CookedModel::textures`].
#[derive(Clone, Debug, PartialEq)]
pub struct CookedMaterial {
    pub name: String,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub normal_scale: f32,
    pub occlusion_strength: f32,
    pub emissive: [f32; 3],
    pub alpha_mode: u32,
    pub alpha_cutoff: f32,
    /// Draws both faces, the back shaded with the normal flipped: glTF's
    /// `doubleSided` where a back can be seen ([`both_faces`]).
    pub double_sided: bool,
    pub base_color_texture: Option<usize>,
    pub metallic_roughness_texture: Option<usize>,
    pub normal_texture: Option<usize>,
    /// The fine grain over it (`extras.ogMaterial.detailNormalTexture`).
    pub detail_normal: Option<DetailNormal>,
    pub emissive_texture: Option<usize>,
    pub occlusion_texture: Option<usize>,
    /// The `KHR_materials_*` physical extensions (`present` 0 without any).
    pub physical: PhysicalExtensions<usize>,
    /// `KHR_materials_unlit`: drawn unlit (three.js MeshBasicMaterial).
    pub unlit: bool,
    /// How much light passes through to the far side (0..1): a leaf
    /// ([`og_render_data::StandardMaterial::foliage`]).
    pub translucency: f32,
    /// How its leaves follow the year (`og.ModelMaterial`).
    pub season: og_render_data::foliage::LeafSeason,
    /// Each texture slot's `KHR_texture_transform` (og-render's slot
    /// order, [`og_render_data::StandardMaterial::uv_transforms`]): identity
    /// where none, or where the cook baked it into the primitives' uvs.
    pub uv_transforms: [og_render_data::UvTransform; 5],
    pub snow: f32,
    pub grime: f32,
    pub grime_color: [f32; 3],
    pub grime_height: f32,
    pub stains: f32,
    pub scuffs: f32,
    pub stochastic: f32,
    /// Skin, hair and eyes (`extras.ogMaterial`).
    pub surface: SurfaceExtras,
}

impl CookedMaterial {
    /// Whether it is a leaf's: translucent.
    pub fn leaf(&self) -> bool {
        self.translucency > 0.0
    }

    /// Whether it draws as a standard material rather than in its glTF
    /// shape: physical extensions, unlit, a leaf, both faces, skin, hair,
    /// an eye, hairs, or a texture transform to carry.
    pub fn needs_standard(&self) -> bool {
        self.physical.present != 0
            || self.surface.subsurface > 0.0
            || self.surface.hair > 0.0
            || self.surface.iris_radius > 0.0
            || self.surface.min_width > 0.0
            || self.surface.paint_detail > 0.0
            || self.unlit
            || self.leaf()
            || self.double_sided
            || self.snow > 0.0
            || self.detail_normal.is_some()
            || self.grime > 0.0
            || self.stains > 0.0
            || self.scuffs > 0.0
            || self.stochastic > 0.0
            || self.uv_transforms.iter().any(|t| !t.is_identity())
    }
}

/// A `KHR_lights_punctual` light on a node of the model.
#[derive(Clone, Debug, PartialEq)]
pub struct CookedLight {
    pub name: String,
    /// Its node in [`CookedModel::nodes`]; it shines along the node's -Z.
    pub node: usize,
    /// [`crate::format::light`].
    pub kind: u32,
    pub color: [f32; 3],
    /// glTF's: candela (point, spot) or lux (directional).
    pub intensity: f32,
    /// Where it reaches zero; 0: glTF's infinite range.
    pub range: f32,
    /// Spot cone half-angles (radians): inner, outer.
    pub cone: [f32; 2],
}

/// A coat of hair on a node of the model ([`crate::format::CoatRow`]), at
/// rest in the node's space.
#[derive(Clone, Debug, PartialEq)]
pub struct CookedCoat {
    /// Its node in [`CookedModel::nodes`].
    pub node: usize,
    pub material: usize,
    /// The scalp, and how densely each vertex of it is grown.
    pub positions: Vec<Vec3>,
    pub indices: Vec<u32>,
    pub density: Vec<f32>,
    /// Per curve its triangle, and the shares of that one's second and third
    /// corners.
    pub roots: Vec<Vec3>,
    /// `segments` edges a curve, in its triangle's frame.
    pub edges: Vec<Vec3>,
    /// The body under it, which light does not come through.
    pub capsules: Vec<Capsule>,
    pub segments: u32,
    pub strands: u32,
    pub seed: u32,
    pub length: f32,
    pub width: f32,
    pub clump: f32,
}

/// A texture a model uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextureRef {
    pub id: String,
    pub kind: u32,
}

/// A node of the model's scene graph.
#[derive(Clone, Debug, PartialEq)]
pub struct CookedNode {
    pub name: String,
    pub parent: Option<usize>,
    pub mesh: Option<usize>,
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
    /// Shown at rest: false when the glTF hides it (`KHR_node_visibility`),
    /// which hides its descendants too.
    pub visible: bool,
}

impl CookedNode {
    pub fn local(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
}

/// A glTF scene: its root nodes.
#[derive(Clone, Debug, PartialEq)]
pub struct CookedScene {
    pub name: String,
    pub roots: Vec<usize>,
}

/// A decoded model (one glTF file).
#[derive(Clone, Debug, PartialEq)]
pub struct CookedModel {
    pub id: String,
    /// In glTF mesh-primitive order (`GltfInfo.geometries`).
    pub primitives: Vec<CookedPrimitive>,
    pub meshes: Vec<CookedMesh>,
    /// In glTF order, then the default material.
    pub materials: Vec<CookedMaterial>,
    pub textures: Vec<TextureRef>,
    /// Parents precede children.
    pub nodes: Vec<CookedNode>,
    pub scenes: Vec<CookedScene>,
    pub default_scene: Option<usize>,
    /// Bounds of the default scene with node transforms applied.
    pub min: Vec3,
    pub max: Vec3,
    pub skipped_animations: u32,
    pub skipped_skins: u32,
    /// `KHR_lights_punctual`: spawned with the model (og-runtime).
    pub lights: Vec<CookedLight>,
    /// The hair that grows on it, drawn with its parts (og-runtime).
    pub coats: Vec<CookedCoat>,
    /// `EXT_mesh_gpu_instancing`: per node with instances, their
    /// transforms in the node's space (the node draws only these).
    pub instances: BTreeMap<usize, Vec<Mat4>>,
    /// `KHR_materials_variants`: the variants' names.
    pub variants: Vec<String>,
    /// Per variant, the primitives whose material it changes: (primitive,
    /// material).
    pub variant_materials: Vec<Vec<(usize, usize)>>,
    /// Its octahedral impostor (`model { impostor true }`).
    pub impostor: Option<CookedImpostor>,
    /// Per skinned mesh node, its bind pose in model space
    /// ([`crate::format::NodeBindRow`]): where its mesh is drawn at rest,
    /// in place of the node's own transform, which glTF ignores for a
    /// skinned mesh.
    pub skin_binds: BTreeMap<usize, Mat4>,
    /// Its shape facts in model space ([`crate::format::ShapeRow`]): none
    /// for a model without triangles, or a blob of a cook before them.
    pub shape: Option<ShapeRow>,
    pub(crate) crown: std::sync::OnceLock<Canopy>,
}

/// Shared by all levels. Owned upload can move a single-level primitive's
/// buffers before a sibling's coarser levels are requested.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Canopy {
    crown: og_render_data::crown::Crown,
    center: Vec3,
    top: f32,
    albedo: Vec3,
}

/// A model's octahedral impostor ([`crate::format::ImpostorRow`]): drawn
/// as its last level far away (og-render's `impostor`).
#[derive(Clone, Debug, PartialEq)]
pub struct CookedImpostor {
    /// The atlases' `og.Texture` ids: albedo and coverage, normal and depth.
    pub albedo: String,
    pub normal: String,
    /// The material atlas's id (roughness, translucency, metallic), when
    /// the cook baked one (G5).
    pub material: Option<String>,
    /// The material atlas stores front depth in place of zero metallic.
    pub front_depth: bool,
    pub grid: u32,
    pub frame: u32,
    pub center: Vec3,
    pub radius: f32,
    /// In the model's units, as a level's error.
    pub error: f32,
    /// Whether the atlases hold the lower hemisphere's frames
    /// (`impostorBelow`).
    pub below: bool,
    /// The card's outline.
    pub trim: og_render_data::CardTrim,
}

/// What [`CookedModel::add_to`] added: per part the mesh, the material and
/// the node's transform within the model, and the node drawing it.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelParts {
    pub parts: Vec<(MeshHandle, MaterialHandle, Mat4)>,
    /// Per part, its node's index in [`CookedModel::nodes`] (the
    /// `#anim` skeleton's node order: a posed model skips the parts of a
    /// node its pose hides).
    pub nodes: Vec<usize>,
    /// Per part, its EXT_mesh_gpu_instancing placement relative to its node,
    /// or identity. Kept separate so a posed rigid node replaces its rest
    /// frame without discarding instances or inverting a zero-scale frame.
    pub node_offsets: Vec<Mat4>,
    /// Per part, whether it is drawn at rest: false when its node or an
    /// ancestor is hidden ([`CookedNode::visible`]). A model drawn without
    /// a pose skips the others.
    pub shown: Vec<bool>,
    /// Per `KHR_materials_variants` variant, every part's material under
    /// it (the part's own where the variant does not map its primitive).
    pub variants: Vec<Vec<MaterialHandle>>,
    /// The model's textures in the scene, by [`CookedModel::textures`]
    /// index.
    pub textures: Vec<TextureHandle>,
    /// Its materials in the scene by glTF material index, those no part
    /// draws with included (a fracture's mortar).
    pub materials: Vec<MaterialHandle>,
}

impl ModelParts {
    /// Submits one instance of the whole model at `transform`.
    pub fn instance(&self, scene: &mut impl SceneResources, transform: Mat4) {
        for &(mesh, material, local) in &self.parts {
            scene.add_instance(mesh, material, transform * local);
        }
    }
}

impl CookedModel {
    pub(super) fn decode(id: &str, blob: &Blob) -> Result<CookedModel, LoadError> {
        let meta = one::<ModelMeta>(blob)?;
        let prims = table::<PrimitiveRow>(blob, "primitives")?;
        let lods = table::<LodRow>(blob, "lods")?;
        let cluster_rows = table::<ClusterRow>(blob, "clusters")?;
        let meshes = table::<MeshRow>(blob, "meshes")?;
        let materials = table::<MaterialRow>(blob, "materials")?;
        let textures = table::<TextureRefRow>(blob, "textures")?;
        let nodes = table::<NodeRow>(blob, "nodes")?;
        let scenes = table::<SceneRow>(blob, "scenes")?;
        let roots = blob.table::<u32>("roots", 0)?;
        let light_rows = table::<LightRow>(blob, "lights")?;
        let instance_rows = table::<InstanceRow>(blob, "instances")?;
        let variant_rows = table::<VariantRow>(blob, "variants")?;
        let mapping_rows = table::<VariantMappingRow>(blob, "variant_mappings")?;
        // Optional: a model cooked before impostors has no table.
        let impostor_rows = table::<ImpostorRow>(blob, "impostors").unwrap_or_default();
        let impostor_materials =
            table::<ImpostorMaterialRow>(blob, "impostor_materials").unwrap_or_default();
        // Optional: only a model with a skinned mesh has them.
        let bind_rows = table::<NodeBindRow>(blob, "skin_binds").unwrap_or_default();
        // Optional: only a model with triangles has it.
        let shape = table::<ShapeRow>(blob, "shape")
            .unwrap_or_default()
            .first()
            .copied();
        // Optional: only a model with hair has them.
        let coat_rows = table::<CoatRow>(blob, "coats").unwrap_or_default();
        let coat_data = if coat_rows.is_empty() {
            Default::default()
        } else {
            blob.table::<f32>("coat_data", 0)?
        };
        // Optional: only a model with foliage has them.
        let foliage_rows = table::<FoliageRow>(blob, "foliage_rows").unwrap_or_default();
        let foliage_bytes: &[u8] = if foliage_rows.is_empty() {
            &[]
        } else {
            blob.raw("foliage")?
        };
        let strings = blob.raw("strings")?;
        let vertices = blob.raw("vertices")?;
        let indices = blob.raw("indices")?;
        let cluster_indices = blob.raw("cluster_indices")?;
        let bad = |r: String| invalid(blob, r);
        // The raycast BVHs: LZ4-compressed rows, as many as the
        // primitives' ranges reach.
        let inflate = |name: &str, len: usize| -> Result<Vec<u8>, LoadError> {
            let z = blob.raw(name)?;
            og_blob::lz4::decompress(z, len).map_err(|e| bad(format!("{name}: {e}")))
        };
        const MAX_BVH_BYTES: usize = 256 * 1024 * 1024;
        const MAX_MESH_BYTES: usize = 256 * 1024 * 1024;
        let mut node_rows = 0usize;
        let mut tri_rows = 0usize;
        for p in &prims {
            let n_end =
                p.bvh_node_first
                    .checked_add(p.bvh_node_count)
                    .ok_or_else(|| bad("BVH node range overflow".into()))? as usize;
            let t_end =
                p.bvh_tri_first
                    .checked_add(p.bvh_tri_count)
                    .ok_or_else(|| bad("BVH tri range overflow".into()))? as usize;
            node_rows = node_rows.max(n_end);
            tri_rows = tri_rows.max(t_end);
        }
        let node_len = node_rows
            .checked_mul(std::mem::size_of::<BvhNodeRow>())
            .filter(|&n| n <= MAX_BVH_BYTES)
            .ok_or_else(|| bad("BVH nodes size overflow".into()))?;
        let tri_len = tri_rows
            .checked_mul(4)
            .filter(|&n| n <= MAX_BVH_BYTES)
            .ok_or_else(|| bad("BVH tris size overflow".into()))?;
        let node_bytes = inflate("bvh_nodes", node_len)?;
        let tri_bytes = inflate("bvh_tris", tri_len)?;
        let bvh_nodes: Vec<BvhNodeRow> = bytemuck::pod_collect_to_vec(&node_bytes);
        let bvh_tris: Vec<u32> = bytemuck::pod_collect_to_vec(&tri_bytes);
        // Baked colliders (optional): the count, each one's offset and
        // length after the header, then the bytes.
        let colliders: Vec<Option<Vec<u8>>> = match blob.raw("colliders") {
            Err(_) => Vec::new(),
            Ok(c) => {
                let word = |i: usize| -> Result<usize, LoadError> {
                    let start = i
                        .checked_mul(4)
                        .ok_or_else(|| bad("colliders: header offset overflow".into()))?;
                    let end = start
                        .checked_add(4)
                        .ok_or_else(|| bad("colliders: header offset overflow".into()))?;
                    c.get(start..end)
                        .map(|b| u32::from_le_bytes(b.try_into().expect("4 bytes")) as usize)
                        .ok_or_else(|| bad("colliders: header out of range".into()))
                };
                let n = word(0)?;
                let data = n
                    .checked_mul(8)
                    .and_then(|b| b.checked_add(4))
                    .filter(|&d| d <= c.len())
                    .ok_or_else(|| bad("colliders: header out of range".into()))?;
                let mut out = Vec::with_capacity(n);
                for i in 0..n {
                    let (at, len) = (word(1 + 2 * i)?, word(2 + 2 * i)?);
                    out.push(match len {
                        0 => None,
                        _ => {
                            let start = data
                                .checked_add(at)
                                .ok_or_else(|| bad("colliders: offset overflow".into()))?;
                            let end = start
                                .checked_add(len)
                                .ok_or_else(|| bad("colliders: length overflow".into()))?;
                            Some(
                                c.get(start..end)
                                    .ok_or_else(|| bad("colliders: bytes out of range".into()))?
                                    .to_vec(),
                            )
                        }
                    });
                }
                out
            }
        };
        let s = |o: u32, l: u32| {
            pool_str(strings, o, l)
                .map(str::to_string)
                .ok_or_else(|| bad("string out of range".into()))
        };
        let range = |data: &'_ [u8],
                     o: u32,
                     l: u32,
                     what: &str|
         -> Result<std::ops::Range<usize>, LoadError> {
            let (o, l) = (o as usize, l as usize);
            let end = o
                .checked_add(l)
                .filter(|&e| e <= data.len())
                .ok_or_else(|| bad(format!("{what} out of range")))?;
            Ok(o..end)
        };
        let mut primitives = Vec::with_capacity(prims.len());
        let mut meshopt_scratch = meshopt_codec::MeshoptScratch::new();
        let mut raw_buf = Vec::new();
        let mut refs_buf = Vec::new();
        for (i, p) in prims.iter().enumerate() {
            let vb = &vertices[range(vertices, p.vertex_offset, p.vertex_size, "vertex stream")?];
            let ib = &indices[range(indices, p.index_offset, p.index_size, "index stream")?];
            let (exact, vb) = if p.attributes & attr::EXACT_POSITIONS != 0 {
                let invalid = || bad(format!("primitive {i}: invalid exact position table"));
                let (count, data) = vb.split_first_chunk::<4>().ok_or_else(invalid)?;
                let len = (u32::from_le_bytes(*count) as usize)
                    .checked_mul(16)
                    .ok_or_else(invalid)?;
                data.split_at_checked(len).ok_or_else(invalid)?
            } else {
                (&[][..], vb)
            };
            let (vb, base_count, uv_refs) = if p.attributes & attr::LOD_UV_REFS != 0 {
                let header = vb
                    .get(..8)
                    .ok_or_else(|| bad(format!("primitive {i}: UV reference header")))?;
                let count = u32::from_le_bytes(header[..4].try_into().expect("4 bytes")) as usize;
                let size = u32::from_le_bytes(header[4..].try_into().expect("4 bytes")) as usize;
                if count == 0 || count >= p.vertex_count as usize || size > vb.len() - 8 {
                    return Err(bad(format!("primitive {i}: UV reference range")));
                }
                (&vb[8..8 + size], count, Some(&vb[8 + size..]))
            } else {
                (vb, p.vertex_count as usize, None)
            };
            let raw_len = base_count
                .checked_mul(p.vertex_stride as usize)
                .filter(|&n| n <= MAX_MESH_BYTES)
                .ok_or_else(|| bad(format!("primitive {i}: vertex buffer size overflow")))?;
            raw_buf.resize(raw_len, 0);
            meshopt_codec::decode_vertex_buffer_into(
                vb,
                base_count,
                p.vertex_stride as usize,
                &mut raw_buf,
                &mut meshopt_scratch,
            )
            .map_err(|e| bad(format!("primitive {i}: {e}")))?;
            let raw = raw_buf.as_slice();
            let mut idx = meshopt_codec::decode_index_buffer(ib, p.index_count as usize)
                .map_err(|e| bad(format!("primitive {i}: {e}")))?;
            // None for a model cooked without clusters (`cook { clusters
            // false }`). The stream holds LOD 0's draw order; the coarser
            // levels are in `indices` in draw order already.
            let cluster_idx = if p.cluster_index_size == 0 {
                Vec::new()
            } else {
                let cb = &cluster_indices[range(
                    cluster_indices,
                    p.cluster_index_offset,
                    p.cluster_index_size,
                    "cluster index stream",
                )?];
                let lod0 = lods
                    .get(p.lod_first as usize)
                    .filter(|l| l.index_first == 0 && l.index_count as usize <= idx.len())
                    .ok_or_else(|| bad(format!("primitive {i}: LOD 0 out of range")))?
                    .index_count as usize;
                let mut draw = meshopt_codec::decode_index_buffer(cb, lod0)
                    .map_err(|e| bad(format!("primitive {i}: {e}")))?;
                draw.extend_from_slice(&idx[lod0..]);
                draw
            };
            if idx.iter().chain(&cluster_idx).any(|&v| v >= p.vertex_count) {
                return Err(bad(format!("primitive {i}: index out of range")));
            }
            let mut verts = dequantize(p, raw);
            // Atlas corners below inherit the corrected base position.
            for row in exact.as_chunks::<16>().0 {
                let [index, x, y, z] = row.as_chunks::<4>().0.try_into().expect("four words");
                let vertex = verts
                    .get_mut(u32::from_le_bytes(index) as usize)
                    .ok_or_else(|| {
                        bad(format!("primitive {i}: exact position index out of range"))
                    })?;
                vertex.position = [x, y, z].map(f32::from_le_bytes);
            }
            if let Some(refs) = uv_refs {
                let ref_count = p.vertex_count as usize - base_count;
                let refs_len = ref_count
                    .checked_mul(8)
                    .filter(|&n| n <= MAX_MESH_BYTES)
                    .ok_or_else(|| bad(format!("primitive {i}: UV reference size overflow")))?;
                refs_buf.resize(refs_len, 0);
                meshopt_codec::decode_vertex_buffer_into(
                    refs,
                    ref_count,
                    8,
                    &mut refs_buf,
                    &mut meshopt_scratch,
                )
                .map_err(|e| bad(format!("primitive {i}: UV references: {e}")))?;
                for row in refs_buf.as_chunks::<8>().0 {
                    let source = u32::from_le_bytes(row[..4].try_into().expect("4 bytes")) as usize;
                    if source >= base_count {
                        return Err(bad(format!("primitive {i}: UV source vertex out of range")));
                    }
                    let mut vertex = verts[source];
                    vertex.uv = [
                        u16::from_le_bytes([row[4], row[5]]) as f32 / 65535.0,
                        u16::from_le_bytes([row[6], row[7]]) as f32 / 65535.0,
                    ];
                    vertex.color = [1.0; 4];
                    verts.push(vertex);
                }
            }
            let lod_end = p
                .lod_first
                .checked_add(p.lod_count)
                .ok_or_else(|| bad(format!("primitive {i}: LOD range overflow")))?
                as usize;
            let lod_rows = lods
                .get(p.lod_first as usize..lod_end)
                .ok_or_else(|| bad(format!("primitive {i}: LOD range out of range")))?;
            let mut prim_lods = Vec::new();
            let mut prim_clusters = Vec::new();
            for l in lod_rows {
                let idx_end = l
                    .index_first
                    .checked_add(l.index_count)
                    .ok_or_else(|| bad(format!("primitive {i}: LOD index range overflow")))?
                    as usize;
                if idx_end > idx.len() || l.index_count % 3 != 0 {
                    return Err(bad(format!("primitive {i}: LOD indices out of range")));
                }
                let cluster_end = l
                    .cluster_first
                    .checked_add(l.cluster_count)
                    .ok_or_else(|| bad(format!("primitive {i}: cluster range overflow")))?
                    as usize;
                let cluster_slice = cluster_rows
                    .get(l.cluster_first as usize..cluster_end)
                    .ok_or_else(|| bad(format!("primitive {i}: clusters out of range")))?;
                if l.material != NONE && l.material as usize >= materials.len() {
                    return Err(bad(format!("primitive {i}: LOD material out of range")));
                }
                if !(l.leaf_scale.is_finite() && l.leaf_scale >= 1.0) {
                    return Err(bad(format!(
                        "primitive {i}: LOD leaf scale {}",
                        l.leaf_scale
                    )));
                }
                prim_lods.push(Lod {
                    first: l.index_first as usize,
                    count: l.index_count as usize,
                    error: l.error,
                    cluster_first: prim_clusters.len(),
                    cluster_count: l.cluster_count as usize,
                    material: opt(l.material),
                    leaf_scale: l.leaf_scale,
                });
                prim_clusters.extend(cluster_slice.iter().map(|c| {
                    og_render_data::meshlet::Cluster {
                        first: c.index_first,
                        triangles: c.triangle_count,
                        center: Vec3::new(c.center_x, c.center_y, c.center_z),
                        radius: c.radius,
                        cone_axis: Vec3::new(c.cone_x, c.cone_y, c.cone_z),
                        cone_cutoff: c.cone_cutoff,
                        error: c.error,
                        parent_error: c.parent_error,
                        error_center: Vec3::new(
                            c.error_center_x,
                            c.error_center_y,
                            c.error_center_z,
                        ),
                        error_radius: c.error_radius,
                        parent_center: Vec3::new(
                            c.parent_center_x,
                            c.parent_center_y,
                            c.parent_center_z,
                        ),
                        parent_radius: c.parent_radius,
                        slot: c.slot,
                    }
                }));
            }
            if prim_lods.is_empty() {
                return Err(bad(format!("primitive {i} has no LOD")));
            }
            // A DAG stores each cluster once: its whole levels, for what
            // draws without the meshlet path, are put together here.
            let cluster_dag = p.attributes & attr::CLUSTER_DAG != 0;
            if cluster_dag {
                idx.truncate(prim_lods[0].count);
                for l in &mut prim_lods[1..] {
                    l.first = idx.len();
                    for c in og_render_data::meshlet::cut(&prim_clusters, l.error) {
                        let own = c.first as usize..c.first as usize + c.triangles as usize * 3;
                        idx.extend_from_slice(cluster_idx.get(own).ok_or_else(|| {
                            bad(format!("primitive {i}: cluster indices out of range"))
                        })?);
                    }
                    l.count = idx.len() - l.first;
                }
            }
            if p.material as usize >= materials.len() {
                return Err(bad(format!("primitive {i}: material out of range")));
            }
            let min = Vec3::new(p.pos_offset_x, p.pos_offset_y, p.pos_offset_z);
            let bvh_parts = if p.bvh_node_count == 0 {
                None
            } else {
                let nodes = bvh_nodes
                    .get(p.bvh_node_first as usize..(p.bvh_node_first + p.bvh_node_count) as usize)
                    .ok_or_else(|| bad(format!("primitive {i}: BVH nodes out of range")))?;
                let tris = bvh_tris
                    .get(p.bvh_tri_first as usize..(p.bvh_tri_first + p.bvh_tri_count) as usize)
                    .ok_or_else(|| bad(format!("primitive {i}: BVH triangles out of range")))?;
                let off = [p.pos_offset_x, p.pos_offset_y, p.pos_offset_z];
                let scale = [p.pos_scale_x, p.pos_scale_y, p.pos_scale_z];
                // As `dequantize`: the same grid, the same arithmetic.
                let deq =
                    |a: usize, q: u32| off[a] + (q & 0xffff) as u16 as f32 / 65535.0 * scale[a];
                let nodes = nodes
                    .iter()
                    .map(|n| og_render_data::geometry::BvhNode {
                        min: Vec3::new(
                            deq(0, n.min_xy),
                            deq(1, n.min_xy >> 16),
                            deq(2, n.min_z_max_x),
                        ),
                        max: Vec3::new(
                            deq(0, n.min_z_max_x >> 16),
                            deq(1, n.max_yz),
                            deq(2, n.max_yz >> 16),
                        ),
                        first: n.first,
                        count: n.count,
                    })
                    .collect();
                Some((nodes, tris.to_vec()))
            };
            let foliage = match foliage_rows.iter().find(|f| f.primitive as usize == i) {
                None => None,
                Some(f) => {
                    let fb = &foliage_bytes[range(
                        foliage_bytes,
                        f.stream_offset,
                        f.stream_size,
                        "foliage stream",
                    )?];
                    let raw = meshopt_codec::decode_vertex_buffer(fb, p.vertex_count as usize, 32)
                        .map_err(|e| bad(format!("primitive {i}: foliage: {e}")))?;
                    let vertices = bytemuck::cast_slice::<u8, [f32; 8]>(&raw)
                        .iter()
                        .map(|v| og_render_data::foliage::FoliageVertex {
                            branch: [v[0], v[1], v[2], v[3]],
                            leaf: [v[4], v[5], v[6], v[7]],
                        })
                        .collect();
                    let surface = LeafSurface {
                        coverage: f.coverage,
                        albedo: Vec3::new(f.albedo_r, f.albedo_g, f.albedo_b),
                        moss: Vec3::new(f.moss_r, f.moss_g, f.moss_b),
                    };
                    Some((vertices, f.flags & 1 != 0, surface))
                }
            };
            let geom_hash = format::geom_hash_u128([
                p.geom_hash_0,
                p.geom_hash_1,
                p.geom_hash_2,
                p.geom_hash_3,
            ]);
            primitives.push(CookedPrimitive {
                foliage,
                bvh_parts,
                collider: colliders.get(i).cloned().flatten(),
                material: p.material as usize,
                vertices: verts,
                indices: idx,
                lods: prim_lods,
                clusters: prim_clusters,
                cluster_dag,
                cluster_indices: cluster_idx,
                min,
                max: min + Vec3::new(p.pos_scale_x, p.pos_scale_y, p.pos_scale_z),
                geom_hash,
            });
        }
        og_render_data::meshlet::share_corners(
            (primitives.iter_mut())
                .filter(|p| p.vertices.len() <= og_render_data::meshlet::CLUSTERED_VERTICES)
                .map(|p| (&p.clusters[..], &mut p.cluster_indices[..])),
        );
        let tex = |i: u32| -> Result<Option<usize>, LoadError> {
            match opt(i) {
                Some(t) if t >= textures.len() => Err(bad("texture index out of range".into())),
                t => Ok(t),
            }
        };
        let mut mats = Vec::with_capacity(materials.len());
        for m in &materials {
            mats.push(CookedMaterial {
                name: s(m.name_offset, m.name_len)?,
                base_color: [m.base_r, m.base_g, m.base_b, m.base_a],
                metallic: m.metallic,
                roughness: m.roughness,
                normal_scale: m.normal_scale,
                occlusion_strength: m.occlusion_strength,
                emissive: [m.emissive_r, m.emissive_g, m.emissive_b],
                alpha_mode: m.alpha_mode,
                alpha_cutoff: m.alpha_cutoff,
                double_sided: m.double_sided != 0,
                base_color_texture: tex(m.base_color_texture)?,
                metallic_roughness_texture: tex(m.metallic_roughness_texture)?,
                normal_texture: tex(m.normal_texture)?,
                detail_normal: tex(m.detail_normal_texture)?.map(|texture| DetailNormal {
                    texture,
                    scale: m.detail_normal_scale,
                    repeat: m.detail_repeat,
                }),
                emissive_texture: tex(m.emissive_texture)?,
                occlusion_texture: tex(m.occlusion_texture)?,
                physical: PhysicalExtensions {
                    present: m.physical,
                    clearcoat: m.clearcoat,
                    clearcoat_texture: tex(m.clearcoat_texture)?,
                    clearcoat_roughness: m.clearcoat_roughness,
                    clearcoat_roughness_texture: tex(m.clearcoat_roughness_texture)?,
                    clearcoat_normal_texture: tex(m.clearcoat_normal_texture)?,
                    clearcoat_normal_scale: m.clearcoat_normal_scale,
                    sheen_color: [m.sheen_r, m.sheen_g, m.sheen_b],
                    sheen_color_texture: tex(m.sheen_color_texture)?,
                    sheen_roughness: m.sheen_roughness,
                    sheen_roughness_texture: tex(m.sheen_roughness_texture)?,
                    transmission: m.transmission,
                    transmission_texture: tex(m.transmission_texture)?,
                    thickness: m.thickness,
                    thickness_texture: tex(m.thickness_texture)?,
                    attenuation_distance: m.attenuation_distance,
                    attenuation_color: [m.attenuation_r, m.attenuation_g, m.attenuation_b],
                    ior: m.ior,
                    specular: m.specular,
                    specular_color: [m.specular_r, m.specular_g, m.specular_b],
                    iridescence: m.iridescence,
                    iridescence_texture: tex(m.iridescence_texture)?,
                    iridescence_ior: m.iridescence_ior,
                    iridescence_thickness: [m.iridescence_min, m.iridescence_max],
                    iridescence_thickness_texture: tex(m.iridescence_thickness_texture)?,
                    anisotropy: m.anisotropy,
                    anisotropy_rotation: m.anisotropy_rotation,
                    anisotropy_texture: tex(m.anisotropy_texture)?,
                },
                unlit: m.unlit != 0,
                translucency: m.translucency,
                snow: m.snow,
                grime: m.grime,
                grime_color: [m.grime_r, m.grime_g, m.grime_b],
                grime_height: m.grime_height,
                stains: m.stains,
                scuffs: m.scuffs,
                stochastic: m.stochastic,
                surface: SurfaceExtras {
                    subsurface: m.subsurface,
                    subsurface_radius: [m.subsurface_r, m.subsurface_g, m.subsurface_b],
                    hair: m.hair,
                    iris_radius: m.iris_radius,
                    iris_depth: m.iris_depth,
                    min_width: m.min_width,
                    paint_detail: m.paint_detail,
                    car_paint: m.car_paint,
                    leaf_depth: m.leaf_depth != 0,
                    window_rooms: m.window_rooms,
                    thickness: None,
                },
                season: og_render_data::foliage::LeafSeason {
                    season: m.season,
                    autumn_color: [m.autumn_r, m.autumn_g, m.autumn_b],
                    autumn_color2: [m.autumn2_r, m.autumn2_g, m.autumn2_b],
                    shift: m.season_shift,
                    bloom: m.bloom,
                    after_flowers: m.after_flowers != 0,
                    litter: og_render_data::foliage::LeafLitter {
                        amount: m.litter,
                        size: [m.litter_length, m.litter_width],
                        outline: [
                            m.litter_lobes,
                            m.litter_lobe_depth,
                            m.litter_lobe_round,
                            m.litter_vein_angle,
                            m.litter_teeth,
                            m.litter_tooth_depth,
                            m.litter_widest,
                            m.litter_tip,
                            m.litter_stem,
                        ],
                        color: [m.litter_r, m.litter_g, m.litter_b],
                    },
                },
                uv_transforms: {
                    let t = |o: [f32; 2], sc: [f32; 2], r: f32| og_render_data::UvTransform {
                        offset: glam::Vec2::from(o),
                        scale: glam::Vec2::from(sc),
                        rotation: r,
                    };
                    [
                        t(
                            [m.map_offset_x, m.map_offset_y],
                            [m.map_scale_x, m.map_scale_y],
                            m.map_rotation,
                        ),
                        t(
                            [m.mr_offset_x, m.mr_offset_y],
                            [m.mr_scale_x, m.mr_scale_y],
                            m.mr_rotation,
                        ),
                        t(
                            [m.normal_offset_x, m.normal_offset_y],
                            [m.normal_scale_x, m.normal_scale_y],
                            m.normal_rotation,
                        ),
                        t(
                            [m.emissive_offset_x, m.emissive_offset_y],
                            [m.emissive_scale_x, m.emissive_scale_y],
                            m.emissive_rotation,
                        ),
                        t(
                            [m.occlusion_offset_x, m.occlusion_offset_y],
                            [m.occlusion_scale_x, m.occlusion_scale_y],
                            m.occlusion_rotation,
                        ),
                    ]
                },
            });
        }
        let mut model_nodes = Vec::with_capacity(nodes.len());
        for (i, n) in nodes.iter().enumerate() {
            let parent = opt(n.parent);
            if parent.is_some_and(|p| p >= i) {
                return Err(bad(format!("node {i}: parent does not precede it")));
            }
            let mesh = opt(n.mesh);
            if mesh.is_some_and(|m| m >= meshes.len()) {
                return Err(bad(format!("node {i}: mesh out of range")));
            }
            model_nodes.push(CookedNode {
                name: s(n.name_offset, n.name_len)?,
                parent,
                mesh,
                translation: Vec3::new(n.tx, n.ty, n.tz),
                rotation: Quat::from_xyzw(n.rx, n.ry, n.rz, n.rw),
                scale: Vec3::new(n.sx, n.sy, n.sz),
                visible: n.visible != 0,
            });
        }
        let mut model_meshes = Vec::with_capacity(meshes.len());
        for m in &meshes {
            let r = m.primitive_first as usize..(m.primitive_first + m.primitive_count) as usize;
            if r.end > primitives.len() {
                return Err(bad("mesh primitive range out of range".into()));
            }
            model_meshes.push(CookedMesh {
                name: s(m.name_offset, m.name_len)?,
                primitives: r,
            });
        }
        let mut model_scenes = Vec::with_capacity(scenes.len());
        for sc in &scenes {
            let r = sc.root_first as usize..(sc.root_first + sc.root_count) as usize;
            let rs = roots
                .get(r)
                .ok_or_else(|| bad("scene roots out of range".into()))?;
            if rs.iter().any(|&n| n as usize >= model_nodes.len()) {
                return Err(bad("scene root out of range".into()));
            }
            model_scenes.push(CookedScene {
                name: s(sc.name_offset, sc.name_len)?,
                roots: rs.iter().map(|&n| n as usize).collect(),
            });
        }
        let mut texture_refs = Vec::with_capacity(textures.len());
        for t in &textures {
            texture_refs.push(TextureRef {
                id: s(t.id_offset, t.id_len)?,
                kind: t.kind,
            });
        }
        let mut lights = Vec::with_capacity(light_rows.len());
        for l in &light_rows {
            if l.node as usize >= model_nodes.len() {
                return Err(bad("light node out of range".into()));
            }
            lights.push(CookedLight {
                name: s(l.name_offset, l.name_len)?,
                node: l.node as usize,
                kind: l.kind,
                color: [l.r, l.g, l.b],
                intensity: l.intensity,
                range: l.range,
                cone: [l.inner_cone, l.outer_cone],
            });
        }
        let mut coats = Vec::with_capacity(coat_rows.len());
        for c in &coat_rows {
            if c.node as usize >= model_nodes.len() || c.material as usize >= mats.len() {
                return Err(bad("coat node or material out of range".into()));
            }
            let mut rest = coat_data.get(c.first as usize..).unwrap_or_default();
            let mut take = |n: u64| {
                let (own, after) = usize::try_from(n)
                    .ok()
                    .and_then(|n| rest.split_at_checked(n))
                    .ok_or_else(|| bad("coat data out of range".into()))?;
                rest = after;
                Ok::<_, LoadError>(own)
            };
            let points = |v: &[f32]| v.as_chunks::<3>().0.iter().map(|&p| p.into()).collect();
            let (vertices, curves) = (u64::from(c.vertices), u64::from(c.curves));
            coats.push(CookedCoat {
                node: c.node as usize,
                material: c.material as usize,
                positions: points(take(3 * vertices)?),
                density: take(vertices)?.to_vec(),
                indices: (take(3 * u64::from(c.triangles))?.iter())
                    .map(|&i| i as u32)
                    .collect(),
                roots: points(take(3 * curves)?),
                edges: points(take((3 * curves).saturating_mul(u64::from(c.segments)))?),
                capsules: (take(7 * u64::from(c.capsules))?.as_chunks::<7>().0.iter())
                    .map(|&[ax, ay, az, bx, by, bz, radius]| Capsule {
                        a: Vec3::new(ax, ay, az),
                        b: Vec3::new(bx, by, bz),
                        radius_a: radius,
                        radius_b: radius,
                    })
                    .collect(),
                segments: c.segments,
                strands: c.strands,
                seed: c.seed,
                length: c.length,
                width: c.width,
                clump: c.clump,
            });
        }
        let mut instances: BTreeMap<usize, Vec<Mat4>> = BTreeMap::new();
        for i in &instance_rows {
            if i.node as usize >= model_nodes.len() {
                return Err(bad("instance node out of range".into()));
            }
            instances.entry(i.node as usize).or_default().push(
                Mat4::from_scale_rotation_translation(
                    Vec3::new(i.sx, i.sy, i.sz),
                    Quat::from_xyzw(i.rx, i.ry, i.rz, i.rw),
                    Vec3::new(i.tx, i.ty, i.tz),
                ),
            );
        }
        let mut variants = Vec::with_capacity(variant_rows.len());
        for v in &variant_rows {
            variants.push(s(v.name_offset, v.name_len)?);
        }
        let mut variant_materials = vec![Vec::new(); variants.len()];
        for m in &mapping_rows {
            let (p, v, mat) = (
                m.primitive as usize,
                m.variant as usize,
                m.material as usize,
            );
            if p >= primitives.len() || v >= variants.len() || mat >= mats.len() {
                return Err(bad("variant mapping out of range".into()));
            }
            variant_materials[v].push((p, mat));
        }
        let mut skin_binds = BTreeMap::new();
        for b in &bind_rows {
            if b.node as usize >= model_nodes.len() {
                return Err(bad("skin bind out of range".into()));
            }
            skin_binds.insert(
                b.node as usize,
                Mat4::from_scale_rotation_translation(
                    Vec3::new(b.sx, b.sy, b.sz),
                    Quat::from_xyzw(b.rx, b.ry, b.rz, b.rw),
                    Vec3::new(b.tx, b.ty, b.tz),
                ),
            );
        }
        let impostor = match impostor_rows.first() {
            None => None,
            Some(i) => Some(CookedImpostor {
                albedo: s(i.albedo_offset, i.albedo_len)?,
                normal: s(i.normal_offset, i.normal_len)?,
                front_depth: blob.raw("impostor_front").is_ok(),
                material: match impostor_materials.first() {
                    Some(m) => Some(s(m.material_offset, m.material_len)?),
                    None => None,
                },
                grid: i.grid,
                frame: i.frame,
                center: Vec3::new(i.center_x, i.center_y, i.center_z),
                radius: i.radius,
                error: i.error,
                below: i.below != 0,
                trim: og_render_data::CardTrim {
                    widths: [i.trim_w0, i.trim_w1, i.trim_w2, i.trim_w3, i.trim_w4],
                    y: [i.trim_y0, i.trim_y1],
                },
            }),
        };
        Ok(CookedModel {
            impostor,
            lights,
            coats,
            instances,
            variants,
            variant_materials,
            id: id.to_string(),
            primitives,
            meshes: model_meshes,
            materials: mats,
            textures: texture_refs,
            nodes: model_nodes,
            scenes: model_scenes,
            default_scene: opt(meta.default_scene),
            min: Vec3::new(meta.min_x, meta.min_y, meta.min_z),
            max: Vec3::new(meta.max_x, meta.max_y, meta.max_z),
            skipped_animations: meta.skipped_animations,
            skipped_skins: meta.skipped_skins,
            skin_binds,
            shape,
            crown: Default::default(),
        })
    }

    /// Where node `n` draws its mesh, in model space (`world` from
    /// [`CookedModel::node_world`]): a skinned mesh at its bind pose
    /// ([`Self::skin_binds`]), otherwise at each of its
    /// `EXT_mesh_gpu_instancing` instances, or once at its own transform.
    pub fn node_draws(&self, world: &[Mat4], n: usize) -> Vec<Mat4> {
        if let Some(b) = self.skin_binds.get(&n) {
            return vec![*b];
        }
        match self.instances.get(&n) {
            Some(i) => i.iter().map(|m| world[n] * *m).collect(),
            None => vec![world[n]],
        }
    }

    /// The index of the variant named `name`.
    pub fn variant(&self, name: &str) -> Option<usize> {
        self.variants.iter().position(|v| v == name)
    }

    /// Primitive `p`'s material under `variant` (`None`: its own).
    pub fn primitive_material(&self, p: usize, variant: Option<usize>) -> usize {
        variant
            .and_then(|v| self.variant_materials.get(v))
            .and_then(|m| m.iter().find(|(q, _)| *q == p))
            .map_or(self.primitives[p].material, |&(_, m)| m)
    }

    /// Every node's model-space transform.
    pub fn node_world(&self) -> Vec<Mat4> {
        let mut world: Vec<Mat4> = Vec::with_capacity(self.nodes.len());
        for n in &self.nodes {
            let parent = n.parent.map_or(Mat4::IDENTITY, |p| world[p]);
            world.push(parent * n.local());
        }
        world
    }

    /// Per node, whether it is drawn at rest: it and every ancestor visible.
    pub fn node_shown(&self) -> Vec<bool> {
        let mut shown: Vec<bool> = Vec::with_capacity(self.nodes.len());
        for n in &self.nodes {
            shown.push(n.visible && n.parent.is_none_or(|p| shown[p]));
        }
        shown
    }

    /// The nodes of `scene` (all descendants of its roots) in depth-first order.
    pub fn scene_nodes(&self, scene: usize) -> Vec<usize> {
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); self.nodes.len()];
        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(p) = n.parent {
                children[p].push(i);
            }
        }
        let mut out = Vec::new();
        let mut stack: Vec<usize> = self
            .scenes
            .get(scene)
            .map(|s| s.roots.iter().rev().copied().collect())
            .unwrap_or_default();
        while let Some(n) = stack.pop() {
            out.push(n);
            stack.extend(children[n].iter().rev());
        }
        out
    }

    /// Material `index` as the renderer draws it, sampling `textures` (the
    /// handles of [`CookedModel::textures`], in order; a missing one is
    /// drawn without its texture). A streamed model's full material over
    /// its proxy's.
    pub fn material(&self, index: usize, textures: &[TextureHandle]) -> Material {
        let m = &self.materials[index];
        let tex = |i: Option<usize>| i.and_then(|i| textures.get(i).copied());
        Material {
            base_color: m.base_color,
            base_color_texture: tex(m.base_color_texture),
            metallic: m.metallic,
            roughness: m.roughness,
            metallic_roughness_texture: tex(m.metallic_roughness_texture),
            normal_texture: tex(m.normal_texture),
            normal_scale: m.normal_scale,
            emissive: m.emissive,
            emissive_texture: tex(m.emissive_texture),
            alpha_mode: match m.alpha_mode {
                alpha::MASK => AlphaMode::Mask {
                    cutoff: m.alpha_cutoff,
                },
                alpha::BLEND => AlphaMode::Blend,
                _ => AlphaMode::Opaque,
            },
        }
    }

    /// Material `index` with its physical extensions, a leaf's
    /// translucency and both faces where it draws them
    /// ([`CookedMaterial::double_sided`]), as a standard material: what
    /// [`CookedModel::add_to`] adds for a material that has any (and the
    /// same as [`CookedModel::material`] for one without).
    pub fn standard_material(&self, index: usize, textures: &[TextureHandle]) -> StandardMaterial {
        let mut m = StandardMaterial::from(&self.material(index, textures));
        let c = &self.materials[index];
        c.physical.map(|i| textures.get(i).copied()).apply(&mut m);
        m.unlit = c.unlit as u32;
        if c.double_sided {
            m.side = og_render_data::Side::Double as u32;
        }
        m.foliage = c.translucency;
        m.snow = c.snow;
        m.grime = c.grime;
        m.grimeColor = glam::Vec3::from(c.grime_color);
        m.grimeHeight = c.grime_height;
        m.stains = c.stains;
        m.scuffs = c.scuffs;
        m.stochastic = c.stochastic;
        c.surface.apply(&mut m);
        if let Some(d) = c.detail_normal
            && let Some(t) = textures.get(d.texture)
        {
            m.detailNormalMap = t.slot();
            m.detailNormalScale = d.scale;
            m.detailRepeat = d.repeat;
        }
        m.set_uv_transforms(c.uv_transforms);
        m
    }

    /// Adds the model's textures, materials and LOD-0 meshes to `scene` and
    /// returns the parts of its default scene (every mesh node's primitives
    /// with the node's transform). `textures` are the decoded
    /// [`CookedModel::textures`], in order.
    pub fn add_to(&self, scene: &mut impl SceneResources, textures: &[TextureData]) -> ModelParts {
        let sources: Vec<_> = textures.iter().cloned().map(TextureSource::Rgba).collect();
        self.add_to_with(scene, &sources)
    }

    /// Whether primitive `i`'s full mesh carries the vertices of every
    /// level: its clusters draw them all from it, and a skin's and foliage's
    /// streams are numbered by them. (The textures, left out here, can only
    /// keep a material from the clusters; then the mesh carries them too.)
    fn holds_every_level(&self, i: usize) -> bool {
        let p = &self.primitives[i];
        p.foliage.is_some()
            || self.skipped_skins > 0
            || self.standard_material(p.material, &[]).draws_clusters()
    }

    /// Primitive `i`'s full mesh as [`CookedModel::add_to`] adds it: without
    /// the vertices only its coarser levels use, each a mesh of its own
    /// ([`CookedModel::add_lod_levels`]), unless clusters draw it.
    pub fn full_mesh(&self, i: usize) -> MeshData {
        let p = &self.primitives[i];
        match self.holds_every_level(i) {
            true => p.mesh(0),
            false => p.lone_lod0(),
        }
    }

    /// Adds every primitive's coarser levels (1 on) to the scene as meshes
    /// of their own, after whatever [`CookedModel::add_to`] added: per
    /// primitive, each level's mesh and its error, the largest distance from
    /// level 0 in the model's units (empty for a primitive of one level).
    pub fn add_lod_levels(&self, scene: &mut impl SceneResources) -> Vec<Vec<(MeshHandle, f32)>> {
        (0..self.primitives.len())
            .map(|i| {
                (1..self.primitives[i].lods.len())
                    .map(|l| self.add_level(scene, i, l))
                    .collect()
            })
            .collect()
    }

    /// Primitive `i`'s level `l` as a mesh of its own, with its error and
    /// its foliage (`level_foliage`).
    fn add_level(&self, scene: &mut impl SceneResources, i: usize, l: usize) -> (MeshHandle, f32) {
        let p = &self.primitives[i];
        let m = scene.add_mesh(p.mesh_compact(l));
        if let Some(f) = self.level_foliage(i, l) {
            scene.set_mesh_foliage(m, Some(f));
        }
        (m, p.lods[l].error)
    }

    /// The foliage of primitive `i`'s level `l` as [`Self::mesh_foliage`]
    /// gives the full mesh's, for its own mesh ([`CookedPrimitive::mesh_compact`]):
    /// the rows of the vertices it keeps, in its order, and no level
    /// scales (its thinned leaves are made larger in its vertices), so a
    /// level drawn on its own (a scattered copy's) bends, grows and turns
    /// as the full mesh does.
    fn level_foliage(&self, i: usize, l: usize) -> Option<og_render_data::meshlet::MeshFoliage> {
        Some(
            self.mesh_foliage(i)?
                .of_level(&self.primitives[i].lod_sources(l)),
        )
    }

    /// Whether primitive `p` is the flowers of a plant that has leaves too:
    /// its crown is as its leaves fill it, whichever hang.
    fn flowers(&self, p: &CookedPrimitive) -> bool {
        self.materials
            .get(p.material)
            .is_some_and(|m| m.season.bloom > 0.0)
            && self.materials.iter().any(|m| m.season.after_flowers)
    }

    /// The model's canopy centre: of the box of its leaf cards' anchors,
    /// of every foliage anchor without leaf cards.
    fn canopy_center(&self) -> Vec3 {
        let leaves = self.primitives.iter().filter(|p| !self.flowers(p));
        let foliage = leaves.filter_map(|p| p.foliage.as_ref());
        og_render_data::meshlet::canopy_center(foliage.flat_map(|f| {
            f.0.iter()
                .map(move |v| (f.1, Vec3::new(v.leaf[0], v.leaf[1], v.leaf[2])))
        }))
    }

    fn fit_canopy(&self) -> Canopy {
        let foliage = || {
            self.primitives
                .iter()
                .filter_map(|p| Some((p, p.foliage.as_ref()?)))
        };
        // Of the full meshes: a thinned level's larger leaves reach past it.
        let top = foliage()
            .flat_map(|(p, _)| {
                let full = p.lods[0];
                let drawn = &p.indices[full.first..full.first + full.count];
                drawn.iter().map(|&i| p.vertices[i as usize].position[1])
            })
            .fold(f32::MIN, f32::max);
        let center = self.canopy_center();
        // Their albedo: the mean of every leaf primitive's over the area
        // its material covers of its cards.
        let mut area = 0.0f32;
        let mut albedo = Vec3::ZERO;
        let mut cards = Vec::new();
        for (p, f) in foliage().filter(|(p, f)| f.1 && !self.flowers(p)) {
            let first = cards.len();
            cards.extend(p.leaf_cards());
            let own: f32 = cards[first..]
                .iter()
                .copied()
                .map(|(t, covered)| card_area(&t) * covered)
                .sum();
            area += own;
            albedo += own * f.2.albedo;
        }
        Canopy {
            crown: og_render_data::crown::Crown::of(center, &cards),
            center,
            top,
            albedo: if area > 0.0 {
                albedo / area
            } else {
                Vec3::ZERO
            },
        }
    }

    /// Primitive `i`'s pivots and anchors, its material's season and the
    /// shared canopy that makes bark and leaves bend and shade as one tree.
    pub fn mesh_foliage(&self, i: usize) -> Option<og_render_data::meshlet::MeshFoliage> {
        let (vertices, leaves, surface) = self.primitives.get(i)?.foliage.as_ref()?;
        let Canopy {
            crown,
            center,
            top,
            albedo,
        } = *self.crown.get_or_init(|| self.fit_canopy());
        Some(og_render_data::meshlet::MeshFoliage {
            vertices: vertices.clone(),
            top,
            canopy_center: center,
            leaves: *leaves,
            crown: crown.half_extents,
            extinction: crown.extinction,
            crown_reach: crown.reach,
            albedo,
            coverage: surface.coverage,
            moss: surface.moss,
            level_scales: self.primitives[i]
                .lods
                .iter()
                .map(|l| l.leaf_scale)
                .collect(),
            season: self
                .materials
                .get(self.primitives[i].material)
                .map_or_else(Default::default, |m| m.season),
        })
    }

    /// [`CookedModel::add_lod_levels`] for a model added with
    /// [`CookedModel::add_to_cached`]: a primitive whose mesh came from
    /// [`GeometryCache`] reuses that mesh's levels in O(1).
    /// The levels of a mesh `later` answers true for are added without
    /// geometry, for the caller to make when one is drawn.
    pub fn add_lod_levels_cached<S: SceneResources>(
        &self,
        scene: &mut S,
        meshes: &[MeshHandle],
        cache: &mut GeometryCache,
        later: impl Fn(&S, MeshHandle) -> bool,
    ) -> Vec<Vec<(MeshHandle, f32)>> {
        self.primitives
            .iter()
            .zip(meshes)
            .enumerate()
            .map(|(i, (p, mesh))| {
                cache
                    .lods
                    .entry(*mesh)
                    .or_insert_with(|| {
                        let later = later(scene, *mesh);
                        (1..p.lods.len())
                            .map(|l| match later {
                                true => (scene.add_mesh(MeshData::default()), p.lods[l].error),
                                false => self.add_level(scene, i, l),
                            })
                            .collect()
                    })
                    .clone()
            })
            .collect()
    }

    /// [`CookedModel::add_to`] with textures of either kind (transcoded to
    /// the device's format: [`CookedTexture::to_texture_source`]).
    pub fn add_to_with(
        &self,
        scene: &mut impl SceneResources,
        textures: &[TextureSource],
    ) -> ModelParts {
        self.add_to_cached(scene, textures, None).0
    }

    /// Moves owned `textures` and LOD-0 / cluster buffers directly into `scene`
    /// (avoiding multi-MB clones on model load), while preserving all metadata
    /// and coarser LOD buffers needed by subsequent `add_lod_levels` / `adopt_cooked_bvh`.
    pub fn add_to_cached_owned(
        &mut self,
        scene: &mut impl SceneResources,
        textures: Vec<TextureSource>,
        mut cache: Option<&mut GeometryCache>,
    ) -> (ModelParts, Vec<MeshHandle>) {
        let handles: Vec<_> = textures
            .into_iter()
            .zip(&self.textures)
            .map(
                |(t, c)| match cache.as_deref_mut().filter(|_| is_shared_texture(&c.id)) {
                    Some(s) => *s
                        .textures
                        .entry(c.id.clone())
                        .or_insert_with(|| scene.add_texture_source(t)),
                    None => scene.add_texture_source(t),
                },
            )
            .collect();
        for (h, t) in handles.iter().zip(&self.textures) {
            if t.kind == crate::format::kind::PIXEL {
                scene.set_texture_filter(*h, og_render_data::TextureFilter::Nearest);
            }
        }
        let materials: Vec<MaterialHandle> = (0..self.materials.len())
            .map(|i| {
                let h = match self.materials[i].needs_standard() {
                    false => scene.add_material(self.material(i, &handles)),
                    true => scene.add_standard_material(self.standard_material(i, &handles)),
                };
                if let Some(s) = cache.as_deref_mut()
                    && let Some(&born) = scene.standard_material(h)
                {
                    let same = s
                        .materials
                        .entry(self.materials[i].name.clone())
                        .or_default();
                    match same.iter().find(|(_, b)| *b == born) {
                        Some(&(o, _)) => {
                            scene.alias_material_when_alike(h, o);
                        }
                        None => same.push((h, born)),
                    }
                }
                h
            })
            .collect();
        let foliage: Vec<_> = (0..self.primitives.len())
            .map(|i| self.mesh_foliage(i))
            .collect();
        let whole: Vec<_> = (0..self.primitives.len())
            .map(|i| self.holds_every_level(i))
            .collect();
        let full = |i: usize, p: &mut CookedPrimitive| match whole[i] || p.lods.len() == 1 {
            true => p.take_lod0_mesh(),
            false => p.lone_lod0(),
        };
        let mut added = vec![true; self.primitives.len()];
        let mut own = Vec::new();
        let meshes: Vec<MeshHandle> = self
            .primitives
            .iter_mut()
            .enumerate()
            .map(|(i, p)| {
                if p.geom_hash != 0
                    && foliage[i].is_none()
                    && let Some(s) = cache.as_deref_mut()
                {
                    if let Some(&h) = s.meshes.get(&p.geom_hash)
                        && !own.contains(&h)
                    {
                        added[i] = false;
                        own.push(h);
                        return h;
                    }
                    let h = scene.add_mesh(full(i, p));
                    s.meshes.insert(p.geom_hash, h);
                    own.push(h);
                    return h;
                }
                let h = scene.add_mesh(full(i, p));
                own.push(h);
                h
            })
            .collect();
        for ((p, &m), _) in self
            .primitives
            .iter_mut()
            .zip(&meshes)
            .zip(&added)
            .filter(|x| *x.1)
        {
            if clusters_drawn(scene, materials.get(p.material))
                && let Some(c) = p.take_mesh_clusters()
            {
                scene.set_mesh_clusters(m, Some(c));
            }
        }
        for ((&m, f), _) in meshes.iter().zip(foliage).zip(&added).filter(|x| *x.1) {
            if f.is_some() {
                scene.set_mesh_foliage(m, f);
            }
        }
        let parts = self.collect_model_parts(handles, materials, &meshes);
        (parts, meshes)
    }

    fn collect_model_parts(
        &self,
        handles: Vec<TextureHandle>,
        materials: Vec<MaterialHandle>,
        meshes: &[MeshHandle],
    ) -> ModelParts {
        let world = self.node_world();
        let node_shown = self.node_shown();
        let mut parts = Vec::new();
        let mut nodes = Vec::new();
        let mut node_offsets = Vec::new();
        let mut shown = Vec::new();
        let mut variants = vec![Vec::new(); self.variants.len()];
        if let Some(s) = self.default_scene {
            for n in self.scene_nodes(s) {
                if let Some(m) = self.nodes[n].mesh {
                    for (i, at) in self.node_draws(&world, n).into_iter().enumerate() {
                        for p in self.meshes[m].primitives.clone() {
                            parts.push((meshes[p], materials[self.primitives[p].material], at));
                            nodes.push(n);
                            node_offsets
                                .push(self.instances.get(&n).map_or(Mat4::IDENTITY, |v| v[i]));
                            shown.push(node_shown[n]);
                            for (v, out) in variants.iter_mut().enumerate() {
                                out.push(materials[self.primitive_material(p, Some(v))]);
                            }
                        }
                    }
                }
            }
        }
        ModelParts {
            parts,
            nodes,
            node_offsets,
            shown,
            variants,
            textures: handles,
            materials,
        }
    }

    /// Inserts this model into `scene`, deduplicating textures by shared ID and
    /// primitives directly by cook-time `geom_hash: u128` in [`GeometryCache`]
    /// (zero runtime vertex clone and zero runtime hashing).
    pub fn add_to_cached(
        &self,
        scene: &mut impl SceneResources,
        textures: &[TextureSource],
        mut cache: Option<&mut GeometryCache>,
    ) -> (ModelParts, Vec<MeshHandle>) {
        let handles: Vec<_> = textures
            .iter()
            .zip(&self.textures)
            .map(
                |(t, c)| match cache.as_deref_mut().filter(|_| is_shared_texture(&c.id)) {
                    Some(s) => *s
                        .textures
                        .entry(c.id.clone())
                        .or_insert_with(|| scene.add_texture_source(t.clone())),
                    None => scene.add_texture_source(t.clone()),
                },
            )
            .collect();
        for (h, t) in handles.iter().zip(&self.textures) {
            if t.kind == crate::format::kind::PIXEL {
                scene.set_texture_filter(*h, og_render_data::TextureFilter::Nearest);
            }
        }
        let materials: Vec<MaterialHandle> = (0..self.materials.len())
            .map(|i| {
                let h = match self.materials[i].needs_standard() {
                    false => scene.add_material(self.material(i, &handles)),
                    true => scene.add_standard_material(self.standard_material(i, &handles)),
                };
                if let Some(s) = cache.as_deref_mut()
                    && let Some(&born) = scene.standard_material(h)
                {
                    let same = s
                        .materials
                        .entry(self.materials[i].name.clone())
                        .or_default();
                    match same.iter().find(|(_, b)| *b == born) {
                        Some(&(o, _)) => {
                            scene.alias_material_when_alike(h, o);
                        }
                        None => same.push((h, born)),
                    }
                }
                h
            })
            .collect();
        let foliage: Vec<_> = (0..self.primitives.len())
            .map(|i| self.mesh_foliage(i))
            .collect();
        let mut added = vec![true; self.primitives.len()];
        let mut own = Vec::new();
        let meshes: Vec<MeshHandle> = self
            .primitives
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if p.geom_hash != 0
                    && foliage[i].is_none()
                    && let Some(s) = cache.as_deref_mut()
                {
                    if let Some(&h) = s.meshes.get(&p.geom_hash)
                        && !own.contains(&h)
                    {
                        added[i] = false;
                        own.push(h);
                        return h;
                    }
                    let h = scene.add_mesh(self.full_mesh(i));
                    s.meshes.insert(p.geom_hash, h);
                    own.push(h);
                    return h;
                }
                let h = scene.add_mesh(self.full_mesh(i));
                own.push(h);
                h
            })
            .collect();
        for ((p, &m), _) in self
            .primitives
            .iter()
            .zip(&meshes)
            .zip(&added)
            .filter(|x| *x.1)
        {
            if clusters_drawn(scene, materials.get(p.material))
                && let Some(c) = p.mesh_clusters()
            {
                scene.set_mesh_clusters(m, Some(c));
            }
        }
        for ((&m, f), _) in meshes.iter().zip(foliage).zip(&added).filter(|x| *x.1) {
            if f.is_some() {
                scene.set_mesh_foliage(m, f);
            }
        }
        let world = self.node_world();
        let node_shown = self.node_shown();
        let mut parts = Vec::new();
        let mut nodes = Vec::new();
        let mut node_offsets = Vec::new();
        let mut shown = Vec::new();
        let mut variants = vec![Vec::new(); self.variants.len()];
        if let Some(s) = self.default_scene {
            for n in self.scene_nodes(s) {
                if let Some(m) = self.nodes[n].mesh {
                    for (i, at) in self.node_draws(&world, n).into_iter().enumerate() {
                        for p in self.meshes[m].primitives.clone() {
                            parts.push((meshes[p], materials[self.primitives[p].material], at));
                            nodes.push(n);
                            node_offsets
                                .push(self.instances.get(&n).map_or(Mat4::IDENTITY, |v| v[i]));
                            shown.push(node_shown[n]);
                            for (v, out) in variants.iter_mut().enumerate() {
                                out.push(materials[self.primitive_material(p, Some(v))]);
                            }
                        }
                    }
                }
            }
        }
        (
            ModelParts {
                parts,
                nodes,
                node_offsets,
                shown,
                variants,
                textures: handles,
                materials,
            },
            meshes,
        )
    }
}

fn dequantize(p: &PrimitiveRow, raw: &[u8]) -> Vec<Vertex> {
    let stride = p.vertex_stride as usize;
    let off = [p.pos_offset_x, p.pos_offset_y, p.pos_offset_z];
    let scale = [p.pos_scale_x, p.pos_scale_y, p.pos_scale_z];
    let u16_at = |v: &[u8], at: usize| u16::from_le_bytes([v[at], v[at + 1]]);
    let i16_at = |v: &[u8], at: usize| i16::from_le_bytes([v[at], v[at + 1]]);
    let mut verts = Vec::with_capacity(p.vertex_count as usize);
    for v in raw.chunks_exact(stride) {
        let mut position = [0.0f32; 3];
        for a in 0..3 {
            position[a] = off[a] + u16_at(v, a * 2) as f32 / 65535.0 * scale[a];
        }
        let n = format::oct_decode([i16_at(v, 8), i16_at(v, 10)]);
        let normal = n.to_array();
        let mut at = 12;
        let mut uv = [0.0f32; 2];
        if p.attributes & attr::UV != 0 {
            uv = [
                p.uv_offset_x + u16_at(v, at) as f32 / 65535.0 * p.uv_scale_x,
                p.uv_offset_y + u16_at(v, at + 2) as f32 / 65535.0 * p.uv_scale_y,
            ];
            at += 4;
        }
        let mut color = [1.0f32; 4];
        if p.attributes & attr::COLOR != 0 {
            for (c, out) in color.iter_mut().enumerate() {
                *out = v[at + c] as f32 / 255.0;
            }
        }
        // The cook's MikkTSpace tangent, packed in the position's w, or
        // none (the renderer generates one).
        let mut tangent = [0.0f32; 4];
        if p.attributes & attr::TANGENT != 0 {
            tangent = format::tangent_unpack(n, u16_at(v, 6));
        }
        verts.push(Vertex {
            tangent,
            position,
            normal,
            uv,
            color,
        });
    }
    verts
}

/// Runtime deduplication cache for textures, materials, and cook-time `geom_hash`-keyed meshes.
#[derive(Default)]
pub struct GeometryCache {
    pub(super) textures: BTreeMap<String, TextureHandle>,
    pub(super) materials: BTreeMap<String, Vec<(MaterialHandle, StandardMaterial)>>,
    pub(super) meshes: BTreeMap<u128, MeshHandle>,
    pub(super) lods: BTreeMap<MeshHandle, Vec<(MeshHandle, f32)>>,
}

impl GeometryCache {
    pub fn has_texture(&self, id: &str) -> bool {
        self.textures.contains_key(id)
    }

    pub fn textures(&self) -> impl Iterator<Item = (&str, TextureHandle)> {
        self.textures.iter().map(|(id, &h)| (id.as_str(), h))
    }

    pub fn mesh_by_hash(&self, geom_hash: u128) -> Option<MeshHandle> {
        self.meshes.get(&geom_hash).copied()
    }

    pub fn unique_mesh_count(&self) -> usize {
        self.meshes.len()
    }
}

/// Whether a primitive of `material` is given its clusters: those of one the
/// meshlet path never draws would only take room in its pools from the rest.
fn clusters_drawn(scene: &impl SceneResources, material: Option<&MaterialHandle>) -> bool {
    material
        .and_then(|&m| scene.standard_material(m))
        .is_none_or(StandardMaterial::draws_clusters)
}

#[cfg(test)]
mod face_tests {
    use super::{both_faces, open_surface};

    const TETRA: [[f32; 3]; 4] = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    const FACES: [u32; 12] = [0, 2, 1, 0, 1, 3, 1, 2, 3, 2, 0, 3];

    #[test]
    fn a_closed_shell_is_no_open_surface_even_with_its_vertices_split() {
        assert!(!open_surface(&TETRA, &FACES));
        // Every face with its own three vertices, as a flat-shaded export.
        let split: Vec<[f32; 3]> = FACES.iter().map(|&i| TETRA[i as usize]).collect();
        let indices: Vec<u32> = (0..12).collect();
        assert!(!open_surface(&split, &indices));
    }

    #[test]
    fn a_card_and_a_shell_with_a_face_missing_are_open() {
        let card = [[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]];
        assert!(open_surface(&card, &[0, 1, 2, 0, 2, 3]));
        assert!(open_surface(&TETRA, &FACES[..9]));
        // A triangle without area adds no edge.
        assert!(!open_surface(
            &TETRA,
            &[FACES.as_slice(), &[0, 0, 1]].concat()
        ));
    }

    #[test]
    fn double_sided_draws_both_faces_only_where_a_back_shows() {
        // A closed opaque shell: its front alone.
        assert!(!both_faces(true, true, false));
        // A sheet, and a shell seen through.
        assert!(both_faces(true, true, true));
        assert!(both_faces(true, false, false));
        assert!(!both_faces(false, false, true));
    }
}

#[cfg(test)]
mod alpha_tests {
    use super::super::uncooked::UncookedGltf;
    use og_render_data::scene::AlphaMode;

    #[test]
    fn a_gltf_material_draws_in_the_alpha_mode_it_names() {
        let gltf = br#"{"asset":{"version":"2.0"},"materials":[
            {"name":"paint"},
            {"name":"mesh","alphaMode":"MASK","alphaCutoff":0.3},
            {"name":"glass","alphaMode":"BLEND",
             "pbrMetallicRoughness":{"baseColorFactor":[0.1,0.2,0.3,0.24]}}]}"#;
        let model = UncookedGltf::read("m", gltf).unwrap().finish(Vec::new());
        let named = |name: &str| {
            let i = model.materials.iter().position(|m| m.name == name).unwrap();
            (model.material(i, &[]), model.standard_material(i, &[]))
        };
        let (paint, _) = named("paint");
        assert_eq!(paint.alpha_mode, AlphaMode::Opaque);
        let (mesh, _) = named("mesh");
        assert_eq!(mesh.alpha_mode, AlphaMode::Mask { cutoff: 0.3 });
        // Blended at its base colour's alpha, not a painted-over pane.
        let (glass, standard) = named("glass");
        assert_eq!(glass.alpha_mode, AlphaMode::Blend);
        assert_eq!(standard.transparent, 1);
        assert_eq!(standard.opacity, 0.24);
    }
}
