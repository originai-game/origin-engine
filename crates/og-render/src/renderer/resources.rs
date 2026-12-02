//! GPU resource records, batches and shadow maps.

use super::*;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct ShadowPassUniform {
    pub(crate) view_proj: [[f32; 4]; 4],
    pub(crate) light: [f32; 4],
    /// x: the scene clock in seconds (a material shader's `h.time`), yzw:
    /// the scene's origin (`h.origin`, `origin.rs`).
    pub(crate) time: [f32; 4],
    /// x: 0 for flat projection, +1 for paraboloid hemisphere below the light,
    /// -1 above; y: the dither turn (`turn % 64` as f32); z: the map's side;
    /// w: the projection's scale (shadow_pass.wgsl).
    pub(crate) paraboloid: [f32; 4],
    /// Shadows draw only the current deformation; motion history lives in Frame.
    pub(crate) foliage_wind: crate::foliage::FoliageWind,
}

const _: () = assert!(std::mem::size_of::<ShadowPassUniform>() == 256);

/// An instance in the instance buffers: its columns' xyz, its
/// texture-array layer and its look ([`instances::GpuTransform`]).
pub(crate) const INSTANCE_STRIDE: u64 = std::mem::size_of::<instances::GpuTransform>() as u64;

pub(crate) const VERTEX_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4, 15 => Float32x4],
};

pub(crate) const INSTANCE_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: INSTANCE_STRIDE,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![4 => Float32x3, 5 => Float32x3, 6 => Float32x3, 7 => Float32x3, 8 => Float32x4],
};

/// One attribute of [`Vertex`] at its offset in the shared vertex buffer.
pub(crate) const fn vertex_attribute(
    format: wgpu::VertexFormat,
    offset: usize,
    location: u32,
) -> wgpu::VertexAttribute {
    wgpu::VertexAttribute {
        format,
        offset: offset as u64,
        shader_location: location,
    }
}

const POSITION_ATTRIBUTE: wgpu::VertexAttribute = vertex_attribute(
    wgpu::VertexFormat::Float32x3,
    std::mem::offset_of!(Vertex, position),
    0,
);
const NORMAL_ATTRIBUTE: wgpu::VertexAttribute = vertex_attribute(
    wgpu::VertexFormat::Float32x3,
    std::mem::offset_of!(Vertex, normal),
    1,
);
const COLOR_ATTRIBUTE: wgpu::VertexAttribute = vertex_attribute(
    wgpu::VertexFormat::Float32x4,
    std::mem::offset_of!(Vertex, color),
    3,
);

/// The shared vertex buffer as the lean lit stage reads it
/// (`pbr_lean.wgsl` `vs_lean`): position, normal and colour.
pub(crate) const LEAN_VERTEX_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &[POSITION_ATTRIBUTE, NORMAL_ATTRIBUTE, COLOR_ATTRIBUTE],
};

/// As the lean prepass reads it (`vs_prepass_lean`): position and normal.
pub(crate) const POSITION_NORMAL_LAYOUT: wgpu::VertexBufferLayout<'static> =
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[POSITION_ATTRIBUTE, NORMAL_ATTRIBUTE],
    };

/// The water's mesh surfaces (`water.wgsl` `vs_mesh`): position, normal, uv.
pub(crate) const POSITION_NORMAL_UV_LAYOUT: wgpu::VertexBufferLayout<'static> =
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            POSITION_ATTRIBUTE,
            NORMAL_ATTRIBUTE,
            vertex_attribute(
                wgpu::VertexFormat::Float32x2,
                std::mem::offset_of!(Vertex, uv),
                2,
            ),
        ],
    };

/// Tightly-packed 12-byte position-only vertex stream (`shadow.wgsl` `vs_lean`
/// and `cull_gpu` occluder depth): 5.3x less vertex bandwidth than 64-byte `Vertex`.
pub(crate) const POSITION_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<[f32; 3]>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3],
};

pub(crate) struct GpuMesh {
    /// The f32 vertices ([`Vertex`]); a 16-byte placeholder while `full`
    /// is false.
    pub(crate) vertices: wgpu::Buffer,
    /// Tightly-packed `[f32; 3]` position stream (12 B/vertex) for lean shadow
    /// and occluder depth passes; 16-byte placeholder when compact or simulated.
    pub(crate) positions: wgpu::Buffer,
    /// Where in `vertices` the mesh is, (byte offset, bytes), when
    /// `vertices` is the meshlet path's vertex pool (meshlet_gpu setup.rs):
    /// a clustered mesh's one copy of its f32 vertices, which its draws
    /// and the meshlet passes both read. None: `vertices` is its own.
    pub(crate) pooled: Option<(u64, u64)>,
    /// Whether `vertices` holds the mesh: false for a compact mesh no
    /// pipeline that reads [`Vertex`] has drawn yet ([`Renderer::ensure_full`]).
    pub(crate) full: bool,
    /// Whether `positions` holds the tightly-packed 12 B/vertex stream (false
    /// for compact or meshlet-pooled meshes until a non-meshlet `pos_only`
    /// pass requests it via [`Renderer::ensure_positions`]).
    pub(crate) has_positions: bool,
    /// The compact vertices ([`VertexEncoding::Compact`], `compact.rs`)
    /// and how to undo their positions' quantisation.
    pub(crate) compact: Option<(wgpu::Buffer, compact::Dequant)>,
    pub(crate) indices: wgpu::Buffer,
    pub(crate) index_count: u32,
    /// The scene's revision of the mesh this holds (`RenderScene::set_mesh`).
    pub(crate) revision: u64,
    /// Local-space bounds as (center, half extent).
    pub(crate) bounds: Option<(Vec3, Vec3)>,
    pub(crate) foliage: Option<FoliageMesh>,
    pub(crate) surface: Option<crate::surface::SurfaceMesh>,
}

/// Attachment bounds cached by the scene's immutable foliage allocation.
pub(crate) struct FoliageMesh {
    pub(crate) source: std::sync::Arc<crate::meshlet::MeshFoliage>,
    pub(crate) rest: Option<(Vec3, Vec3)>,
    pub(crate) deformation: crate::foliage::FoliageBounds,
    /// Its vertices' branch pivots and leaf anchors as a vertex stream
    /// ([`crate::foliage::FoliageVertex`], [`FOLIAGE_LAYOUT`]): what the
    /// scattered copies of the mesh read their foliage from.
    pub(crate) vertices: wgpu::Buffer,
}

/// A foliage mesh's vertex stream ([`FoliageMesh::vertices`]): per vertex
/// its branch pivot and stiffness (location 9) and its leaf anchor and
/// flutter (location 10), scatter_common.wgsl `ScatterFoliage`.
pub(crate) const FOLIAGE_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<crate::foliage::FoliageVertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![9 => Float32x4, 10 => Float32x4],
};

impl GpuMesh {
    /// What a draw binds: the compact vertices for a [`Batch::compact`]
    /// draw, else the f32 ones.
    pub(crate) fn vertex_slice(&self, compact: bool) -> wgpu::BufferSlice<'_> {
        match &self.compact {
            Some((buffer, _)) if compact => buffer.slice(..),
            _ => {
                debug_assert!(self.full, "a compact mesh's f32 vertices were not uploaded");
                match self.pooled {
                    Some((at, bytes)) => self.vertices.slice(at..at + bytes),
                    None => self.vertices.slice(..),
                }
            }
        }
    }

    /// Position-only stream for lean shadow and occluder passes: compact buffer
    /// when `compact`, else tightly-packed 12 B/vertex `positions`.
    pub(crate) fn position_slice(&self, compact: bool) -> wgpu::BufferSlice<'_> {
        match &self.compact {
            Some((buffer, _)) if compact => buffer.slice(..),
            _ => self.positions.slice(..),
        }
    }

    /// Its f32 vertices as a storage binding (the meshlet draws').
    pub(crate) fn vertex_binding(&self) -> wgpu::BufferBinding<'_> {
        let (offset, size) = self.pooled.unwrap_or((0, self.vertices.size()));
        wgpu::BufferBinding {
            buffer: &self.vertices,
            offset,
            size: wgpu::BufferSize::new(size),
        }
    }
}

pub(crate) struct GpuMaterial {
    pub(crate) revision: u64,
    /// Its standard uniform (the group's binding 0) and the shader
    /// parameters it holds: a parameter change is written into it in place.
    pub(crate) factors: wgpu::Buffer,
    pub(crate) params: Option<[[f32; 4]; MAX_SHADER_PARAMS]>,
    /// The standard group: every pass but a physical material's lit one.
    pub(crate) bind_group: wgpu::BindGroup,
    /// A physical material's group for its lit pass (`physical.rs`).
    pub(crate) physical: Option<wgpu::BindGroup>,
    /// An array-map material's group for its lit and prepass passes
    /// ([`material::ArrayMaps`]); its shadows bind the standard group.
    pub(crate) array: Option<wgpu::BindGroup>,
    pub(crate) side: Side,
    /// Drawn in the sorted pass, back to front: blended or transmissive.
    pub(crate) transparent: bool,
    /// Blended (no depth write).
    pub(crate) blend: bool,
    /// Refracts the copy of the opaque scene.
    pub(crate) transmissive: bool,
    /// Positive thickness marks a volume; thin walls need no exit capture.
    pub(crate) volumetric: bool,
    /// Discards pixels (shadows draw it with the material).
    pub(crate) dissolve: bool,
    /// Has its own outline (turns the outline pass on).
    pub(crate) outline: bool,
    /// Its outline's width in pixels (0: none), before the style's
    /// distance scaling.
    pub(crate) outline_width: f32,
    /// Uses toon, rim, flash or dissolve.
    pub(crate) effects: bool,
    /// The lit features it draws with (`Features::of_material`).
    pub(crate) features: crate::pipeline_features::Features,
    /// Its material shader (the scene's index).
    pub(crate) shader: Option<usize>,
    /// Writes exactly the depth of its triangles (opaque, no alpha cut,
    /// dissolve or shader): GPU culling may draw it as an occluder.
    pub(crate) occluder: bool,
    /// Plain: an occluder with no texture, no effect (toon, rim, flash,
    /// outline) and not physical. Its unskinned instances draw through the
    /// lean lit and prepass pipelines (`pbr_lean.wgsl`): the same pixels
    /// with fewer attributes read, fewer varyings and (unless fading in)
    /// no discard.
    pub(crate) lean: bool,
    /// Its triangles' edges drawn as lines (`lines.rs`): every edge, or
    /// with a feature angle above 0 its borders and creases past that
    /// angle (`lines::feature_edges`).
    pub(crate) wireframe: Option<crate::lines::Wire>,
    /// The edges alone, not the triangles (StandardMaterial.wireframe 1:
    /// three.js's wireframe). MaterialStyle.wireframe's (2) keeps the
    /// triangles under its edges, so they hide what lies behind them.
    pub(crate) wire_only: bool,
    /// Eligible for the native `Tier::Full` bindless material table (`bindless.rs`).
    pub(crate) bindless_ok: bool,
    /// Flat material + texture-slot record mirrored into `BindlessTable::materials_buf`.
    pub(crate) bindless_record: crate::bindless::BindlessMaterialGpu,
}

pub(crate) struct GpuTexture {
    pub(crate) view: wgpu::TextureView,
    pub(crate) format: TextureFormat,
    /// Dual-plane normal map storing tangent X in R and Y in A (`RRRG`,
    /// e.g. ASTC 4x4 / BC7 / ETC2 RGBA8). Shaders decode `.ra` and rebuild Z.
    pub(crate) normal_ra: bool,
    /// Bytes allocated, every level.
    pub(crate) bytes: u64,
    /// A render target's ([`TextureSource::Target`]): counted with the
    /// render targets in [`crate::GpuMemory`].
    pub(crate) target: bool,
    /// Tight non-transparent UV bounds `[u0, v0, u1, v1]` padded by 1 texel for
    /// exact bilinear filtering, used to crop dead border area on billboards.
    pub(crate) alpha_bounds: [f32; 4],
}

/// What an RGBA8 texture allocates on the GPU, every level.
pub(crate) fn rgba_texture_bytes(texture: &TextureData) -> u64 {
    match texture.mips {
        Mips::Generate => (0..mips::mip_count(texture.width, texture.height))
            .map(|l| TextureFormat::Rgba8.level_bytes(texture.width, texture.height, l) as u64)
            .sum(),
        Mips::None => texture.rgba.len() as u64,
    }
}

/// GPU copies of one scene's resources, indexed like the scene's handles.
#[derive(Default)]
pub(crate) struct SceneCache {
    pub(crate) stochastic: std::cell::OnceCell<crate::shading::stochastic::Prepare>,
    /// The scene's palettes (`add_palette`) as 256 x 1 textures (`None`:
    /// removed), and the scene's revision of each when it was uploaded.
    pub(crate) palettes: Vec<Option<wgpu::TextureView>>,
    pub(crate) palette_revisions: Vec<u64>,
    /// The material style the materials were uploaded with.
    pub(crate) material_style: MaterialStyle,
    /// The scene's material serial the materials were last brought in
    /// line with (none: never): the per-frame material pass runs only when
    /// it moved (engine s96). A shader parameter change needs no pass on
    /// the frame after it: its uniform's stamp ends its motion (s100).
    pub(crate) material_serial: Option<u64>,
    /// The lit features of every material, as the material pass last left
    /// them: what a frame's lit variants need for its materials
    /// (`Features::of_material`).
    pub(crate) material_features: crate::pipeline_features::Features,
    pub(crate) scene_id: u64,
    pub(crate) meshes: Vec<GpuMesh>,
    /// The lit shader with each of the scene's material shaders.
    pub(crate) shaders: Vec<wgpu::ShaderModule>,
    /// The shadow shader with each of them.
    pub(crate) shadow_shaders: Vec<wgpu::ShaderModule>,
    /// Their lit pipelines by (shader, side, blended, skinned).
    pub(crate) hook_pipelines: HashMap<(usize, Faces, bool, bool), Deferred<wgpu::RenderPipeline>>,
    /// Their shadow and prepass pipelines by (shader, side, skinned).
    pub(crate) hook_shadow_pipelines: HashMap<(usize, Faces, bool), Deferred<wgpu::RenderPipeline>>,
    pub(crate) hook_prepass_pipelines:
        HashMap<(usize, Faces, bool), Deferred<wgpu::RenderPipeline>>,
    pub(crate) surface_prepass_pipelines:
        HashMap<(Option<usize>, Faces, bool), Deferred<wgpu::RenderPipeline>>,
    pub(crate) garments: HashMap<(u64, usize), crate::garment_gpu::Mesh>,
    /// The physical lit shader with a material shader, made when a physical
    /// material first uses it, and its pipelines by (shader, key).
    pub(crate) physical_shaders: HashMap<usize, wgpu::ShaderModule>,
    pub(crate) physical_hook_pipelines: HashMap<(usize, PbrKey), Deferred<wgpu::RenderPipeline>>,
    /// Physical materials' packed maps, shared by materials with the same maps.
    pub(crate) packs: HashMap<physical::PackKey, wgpu::TextureView>,
    pub(crate) textures: Vec<GpuTexture>,
    /// The scene's revision of each texture when it was uploaded.
    pub(crate) texture_revisions: Vec<u64>,
    /// Each stream texture's frame serial when it was last written
    /// ([`RenderScene::write_stream_planes`]), by texture index.
    pub(crate) stream_serials: std::collections::BTreeMap<usize, u64>,
    /// The conversion of decoded 4:2:0 planes into stream textures
    /// (`video_yuv.wgsl`), made with the first picture, and each stream
    /// texture's planes (Y, U, V as R8 textures, its picture's size) with
    /// their uniform and bind group, by texture index.
    pub(crate) stream_yuv: Option<(wgpu::RenderPipeline, wgpu::BindGroupLayout)>,
    pub(crate) stream_planes: std::collections::BTreeMap<usize, crate::renderer::assets::YuvPlanes>,
    /// On the web: the fold of packed-alpha video frames
    /// (`video_fold.wgsl`), made when the first one is copied, and each
    /// packed stream texture's staging copy (twice its height) with its
    /// bind group, by texture index.
    #[cfg(target_arch = "wasm32")]
    pub(crate) stream_fold: Option<(wgpu::RenderPipeline, wgpu::BindGroupLayout)>,
    #[cfg(target_arch = "wasm32")]
    pub(crate) stream_staging: std::collections::BTreeMap<usize, (wgpu::Texture, wgpu::BindGroup)>,
    pub(crate) materials: Vec<GpuMaterial>,
    /// Sprite bind groups per texture, made on first use.
    pub(crate) sprite_groups: Vec<Option<wgpu::BindGroup>>,
    /// The filter each texture's sprite group was made with.
    pub(crate) filters: Vec<TextureFilter>,
    /// The same with a repeating sampler (trails, ribbons, beams).
    pub(crate) ribbon_groups: Vec<Option<wgpu::BindGroup>>,
    /// Joints and weights of skinned (or morphed) meshes, by mesh.
    pub(crate) skins: Vec<Option<wgpu::Buffer>>,
    /// Each skinned mesh's joint boxes (`skin::joint_boxes`): its posed
    /// bounds, which pick its instances' reflection probes. By mesh.
    pub(crate) joint_boxes: Vec<Vec<skin::JointBox>>,
    /// Per mesh: (first delta, targets) in the GPU morph storage, laid out
    /// again (`assets::morph_layout`) whenever a mesh's targets come or go.
    pub(crate) morph_ranges: Vec<(u32, u32)>,
    /// Total vec4 slots across all morphed meshes (packed on demand from
    /// `scene.morphs()` on upload so Renderer holds no permanent duplicate).
    pub(crate) morph_data_len: u32,
    /// Whether the morph layout changed since it was uploaded.
    pub(crate) morphs_dirty: bool,
    /// Colour LUTs as 3D textures with the bytes each allocates (`None`:
    /// removed), and the scene's revision of each when it was uploaded.
    pub(crate) luts: Vec<Option<(wgpu::TextureView, u64)>>,
    pub(crate) lut_revisions: Vec<u64>,
    /// Environment maps as cube textures (kept for their views; `None`:
    /// removed), and the scene's revision of each when it was uploaded.
    pub(crate) environment_maps: Vec<Option<GpuEnvironmentMap>>,
    pub(crate) environment_map_revisions: Vec<u64>,
    /// Texture arrays, each one 2D-array texture (`None`: removed), and
    /// the scene's revision of each when it was uploaded.
    pub(crate) texture_arrays: Vec<Option<texture_array::GpuTextureArray>>,
    pub(crate) texture_array_revisions: Vec<u64>,
    /// Array sprite bind groups per texture array, made on first use, with
    /// the filter each was made with.
    pub(crate) sprite_array_groups: Vec<Option<(wgpu::BindGroup, TextureFilter)>>,
}

/// An environment map's cube on the GPU.
pub(crate) struct GpuEnvironmentMap {
    /// Held for the view.
    pub(crate) _texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    /// Authored LDR colours, otherwise the radiance view is the background.
    pub(crate) background: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// Bytes allocated, every level of every face.
    pub(crate) bytes: u64,
}

/// What a palette's 256 x 1 RGBA8 texture allocates.
pub(crate) const PALETTE_BYTES: u64 =
    (crate::stylise::PALETTE_LUT_WIDTH * crate::stylise::PALETTE_LUT_HEIGHT * 4) as u64;

/// What the image-based light was last generated from: the sky, or an
/// environment map of a scene (its id and index), turned and with its
/// background scaled (as bits, so a key compares exactly).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum EnvironmentKey {
    Sky(ProceduralSky),
    /// The per-pixel sky's (`Background::Procedural`): made once, then
    /// kept up to date by the live sky's capture (`sky_capture.rs`), not
    /// remade when the sky changes.
    Live,
    Map {
        scene: u64,
        map: usize,
        /// The scene's revision of the map's slot (a slot refilled after a
        /// removal is another map).
        revision: u64,
        rotation: u32,
        background: u32,
        /// The map blended towards (its index and revision) and the drawn
        /// weight's bits.
        blend: Option<(usize, u64, u32)>,
    },
}

/// One (mesh, material) run of the sorted instances.
pub(crate) struct Batch {
    pub(crate) mesh: usize,
    pub(crate) material: usize,
    pub(crate) first: u32,
    pub(crate) count: u32,
    /// Its material's side, and whether its instances mirror the mesh.
    pub(crate) faces: Faces,
    /// In the sorted pass (blended or transmissive).
    pub(crate) transparent: bool,
    /// Blended: the pipeline blends and writes no depth.
    pub(crate) blend: bool,
    /// Drawn with the physical lit pipelines.
    pub(crate) physical: bool,
    /// Refracts the scene copy.
    pub(crate) transmissive: bool,
    pub(crate) dissolve: bool,
    /// Needs the effect shader (its material's or the frame's effects).
    pub(crate) effects: bool,
    /// Its material's shader.
    pub(crate) shader: Option<usize>,
    /// Drawn with the lean pipelines ([`GpuMaterial::lean`]; never skinned).
    pub(crate) lean: bool,
    /// Its instances are fading in ([`crate::InstanceFx::reveal`]): cut by
    /// the dither in the lit, prepass and shadow passes, and drawn off the
    /// cluster path, whose rasteriser keeps one surface a pixel.
    pub(crate) reveal: bool,
    /// Drawn from its mesh's compact vertices (lean, the mesh
    /// [`VertexEncoding::Compact`]): the instance transforms include the
    /// dequantisation (`compact.rs`).
    pub(crate) compact: bool,
    /// Drawn with the array-map pipelines ([`GpuMaterial::array`]): its
    /// instances carry their layer in the transform.
    pub(crate) array: bool,
    /// Carries cooked foliage attachments; its auxiliary instance stream
    /// supplies sway even when motion effects are disabled.
    pub(crate) foliage: bool,
    /// A draw-only simulation surface: never a cached static shadow caster.
    pub(crate) simulated: bool,
    /// Drawn into the shadow maps ([`Instance::cast_shadows`],
    /// [`SkinnedInstance::cast_shadows`]).
    pub(crate) cast: bool,
    /// Its instances' three.js layer mask (`views.rs`).
    pub(crate) layers: u32,
    /// The reflection probe its instances sample (`probe_select.rs`).
    pub(crate) probe: u8,
    /// The box of its instances' world spheres ([`instances::Run::reach`]);
    /// none where it is not known: a skinned batch, whose instances are
    /// culled by boxes of their own, and one holding debris, which the GPU
    /// moves.
    pub(crate) reach: Option<(Vec3, Vec3)>,
    /// A crowd's draw (`crowd.rs`, its index in the frame's crowd draws)
    /// drawn from the crowd cull's records and indirect draws, not the
    /// skinned instances' (`crowd_gpu.rs`).
    pub(crate) crowd: Option<u32>,
}

/// The effect bind groups and what they were made from.
pub(crate) struct FxGroups {
    pub(crate) key: (u64, u64, Option<u32>, u32, bool, bool, bool),
    pub(crate) fx: wgpu::BindGroup,
    /// `fx` for the prepass: binds placeholder white AO/reflection views so
    /// the RenderGraph can alias `ao` and `reflection` without false hazards.
    pub(crate) prepass_fx: wgpu::BindGroup,
    /// `fx` for the lightmapped pipelines (`Renderer::fx_lean_group`).
    pub(crate) fx_lean: Option<wgpu::BindGroup>,
    pub(crate) sprite: wgpu::BindGroup,
    pub(crate) glow: wgpu::BindGroup,
}

/// The skinned instances of a frame: batches over `data` (every instance,
/// for shadows), each entry's world bounds, and the joint matrices.
pub(crate) struct SkinnedFrame {
    pub(crate) batches: Vec<Batch>,
    /// Deferred garment index and its first deformation palette slot.
    pub(crate) garments: Vec<(u32, u32)>,
    /// Single-pass compute pre-skinning jobs (`mesh/pre_skin.rs`) writing into
    /// reserved slots of the joint palette before shadow/prepass/main draws.
    pub(crate) pre_skin: Vec<crate::mesh::pre_skin::PreSkinJob>,
    pub(crate) data: Vec<skin::SkinnedInstanceGpu>,
    /// Per entry of `data` its world box (min, max) in its pose
    /// ([`skin::skinned_box`]), which both culling paths test.
    pub(crate) boxes: Vec<(Vec3, Vec3)>,
    /// Per entry of `data` (before the culls append their copies), its
    /// index in [`crate::RenderScene::skinned_instances`]; `u32::MAX` for
    /// a crowd member drawn on the CPU.
    pub(crate) origins: Vec<u32>,
    /// Compact CPU-uploaded joint, weight and CPU-deformed vertex slots
    /// (excludes GPU-written garment and pre-skin output slots).
    pub(crate) matrices: Vec<[[f32; 4]; 4]>,
    /// Logical slot count of the current palette section (`matrices.len()` +
    /// GPU-written garment/pre-skin output slots).
    pub(crate) total_slots: usize,
    /// The previous frame's CPU-uploaded weight and deformed vertex slots, in
    /// the current section's order.
    pub(crate) previous_slots: Vec<[[f32; 4]; 4]>,
    /// Whether a baked instance moved or played on since the frame before
    /// (TAA's motion vectors then need the prepass).
    pub(crate) baked_moved: bool,
}

/// The lit pipelines: (side, blended, skinned, discard). Without discard
/// the shader's `DISCARD` override is false and alpha-to-coverage is off so
/// opaque geometry retains hardware Early-Z / Hi-Z. The effect shader
/// (`EFFECTS`) is a feature of the built-in ones' variants
/// (pipeline_features.rs); the material shaders', array maps' and physical
/// ones', made with every feature, always carry it. The physical pipelines
/// are keyed the same (`physical.rs`).
pub(crate) type PbrKey = (Faces, bool, bool, bool);
/// The shadow pipelines: (side, skinned, dissolving).
pub(crate) type ShadowKey = (Faces, bool, bool);
/// What a lit pass's draws switch pipelines on: (side, blended, effects,
/// material shader, physical, lean, dissolve, compact, array).
pub(crate) type LitDrawKey = (
    Faces,
    bool,
    bool,
    Option<usize>,
    bool,
    bool,
    bool,
    bool,
    bool,
);
/// The lean lit pipelines: (side, dissolve, compact); `dissolve`: fading
/// in, `compact`: the vertices are [`VertexEncoding::Compact`]'s. The
/// effect shader is a feature of their variants, as in [`PbrKey`].
pub(crate) type LeanKey = (Faces, bool, bool);

/// What a frame's CPU culls share ([`Renderer::cull`]), kept between
/// frames so no pass allocates it: the in-view test of each sorted
/// instance, and per batch whether a list draws it whole from the sorted
/// instances. Those are the only sorted records a draw reads (every other
/// draw reads copies appended after them), so the only ones uploaded.
#[derive(Default)]
pub(crate) struct CullScratch {
    pub(crate) inside: Vec<bool>,
    pub(crate) whole: Vec<bool>,
}

/// What one pass draws: (batch, first instance, count) ranges in the instance buffer.
#[derive(Default)]
pub(crate) struct DrawList {
    pub(crate) ranges: Vec<(u32, u32, u32)>,
    pub(crate) instances: u32,
    pub(crate) triangles: u64,
    /// Triangles of the instances inside the planes ([`Renderer::cull`];
    /// `triangles` counts whole batches drawn past 90 % in view).
    pub(crate) in_view_triangles: u64,
    /// GPU culling's pass: the ranges are in its `instances` and each draw's
    /// count is in its `args` (`instances` and `triangles` are 0 here).
    pub(crate) indirect: Option<u32>,
    /// A transparent list's billboards drawn before each range: how many of
    /// the pass's ([`sprites::SpriteFrame::billboards`]) are farther than
    /// its first instance ([`Renderer::sort_transparent`]); empty in the
    /// other lists.
    pub(crate) before: Vec<u32>,
}

impl Batch {
    /// Whether one of its instances may touch the volume inside `planes`
    /// ([`instances::reaches`]): false where a GPU cull of that volume
    /// keeps none of them, so its draw there would draw nothing.
    pub(crate) fn reaches(&self, planes: &[glam::Vec4]) -> bool {
        instances::reaches(self.reach, planes)
    }
}

/// GPU culling's list for pass `g`, which sees `frustum`: every `include`d
/// batch that reaches it ([`Batch::reaches`]), drawn indirect from the
/// pass's region. A draw costs its state changes even when the GPU kept
/// none of its instances, so a batch the pass cannot see is not in the
/// list: a scene of many batches (a town's HLOD proxies, each a mesh of
/// its own) draws those in view, as the CPU path's lists do.
pub(crate) fn indirect_list(
    batches: &[Batch],
    n: u32,
    g: u32,
    frustum: &Frustum,
    include: impl Fn(&Batch) -> bool,
) -> DrawList {
    DrawList {
        ranges: batches
            .iter()
            .enumerate()
            .filter(|(_, b)| include(b) && b.reaches(cull_gpu::tested(frustum.planes())))
            .map(|(i, b)| (i as u32, (g + 1) * n + b.first, b.count))
            .collect(),
        indirect: Some(g),
        ..DrawList::default()
    }
}

/// A shadow map: one array the lit shaders read (R32Float for the cascades,
/// [`LOCAL_SHADOW_FORMAT`] for the local lights), a view per layer, and the
/// depth buffer its passes test against.
pub(crate) struct ShadowMap {
    /// The array itself (area.rs names it to know when it was made anew).
    pub(crate) texture: wgpu::Texture,
    pub(crate) array_view: wgpu::TextureView,
    pub(crate) layers: Vec<wgpu::TextureView>,
    pub(crate) depth: wgpu::TextureView,
    /// The depth buffer itself (the static shadow cache copies a local
    /// layer's).
    pub(crate) depth_texture: wgpu::Texture,
}

impl ShadowMap {
    /// The layout entry of the cascades' array where the lit shaders read
    /// it (frame.wgsl `cascade_map`), in `stages`: a read-only storage
    /// texture, as every read of it is a `textureLoad`, so it takes none of
    /// a lit pipeline's sixteen sampled texture slots.
    pub(crate) fn cascade_layout_entry(
        binding: u32,
        stages: wgpu::ShaderStages,
    ) -> wgpu::BindGroupLayoutEntry {
        wgpu::BindGroupLayoutEntry {
            binding,
            visibility: stages,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::ReadOnly,
                format: crate::shadow_keep::CASCADE_FORMAT,
                view_dimension: wgpu::TextureViewDimension::D2Array,
            },
            count: None,
        }
    }

    /// `binding` is the dimension its views are bound as: `D2Array` for
    /// the shadow maps' arrays (whatever their layer count), `D2` for a
    /// one-layer map bound as its layer (WebGPU compatibility mode binds
    /// only that dimension).
    pub(crate) fn new(
        device: &wgpu::Device,
        label: &str,
        size: u32,
        layers: u32,
        format: wgpu::TextureFormat,
        binding: wgpu::TextureViewDimension,
        storage: bool,
    ) -> ShadowMap {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            // Only the cascades array is read as a storage texture
            // ([`ShadowMap::cascade_layout_entry`]); omitting STORAGE_BINDING
            // on local shadow maps preserves GPU framebuffer compression (DCC).
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST
                | if storage {
                    wgpu::TextureUsages::STORAGE_BINDING
                } else {
                    wgpu::TextureUsages::empty()
                },
            view_formats: &[],
            texture_binding_view_dimension: Some(binding),
        });
        let depth_texture = target_texture(
            device,
            label,
            size,
            size,
            DEPTH_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
        );
        ShadowMap {
            array_view: texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some(label),
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }),
            layers: (0..layers)
                .map(|layer| {
                    texture.create_view(&wgpu::TextureViewDescriptor {
                        label: Some(label),
                        dimension: Some(wgpu::TextureViewDimension::D2),
                        base_array_layer: layer,
                        array_layer_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect(),
            depth: depth_texture.create_view(&Default::default()),
            depth_texture,
            texture,
        }
    }
}

/// The frame's lighting every lit pass binds: the frame uniform, the light
/// tables and clusters, the light volumes, the IBL and environment, the
/// decals, and the effect buffer and groups.
pub(crate) struct Lights {
    pub(crate) frame_buffer: wgpu::Buffer,
    /// The local lights, the cluster table and its light references (`clusters.rs`).
    /// The light tables (clusters.rs `LIGHT_TABLES_AT`): the records and
    /// the main camera's clusters.
    pub(crate) light_tables: wgpu::Buffer,
    /// The records last written, which the views' and reflections' own
    /// tables repeat.
    pub(crate) records: Vec<frame::LightGpu>,
    pub(crate) clusters: clusters::ClusterBuilder,
    /// The static lights' far field (`static_far.rs`).
    pub(crate) static_far: static_far::StaticFar,
    /// Baked lighting: lightmap pages and uvs, the light volumes' buffer
    /// (frame binding 10).
    pub(crate) lightmaps: lightmap::Lightmaps,
    /// The rect lights' LTC table (frame binding 11).
    pub(crate) ltc: wgpu::Buffer,
    /// A sea's caustics grid (W2, `water::caustic_buffer`), in the frame group.
    pub(crate) caustic_grid: wgpu::Buffer,
    /// The image-based light, regenerated into the same textures for a new sky.
    pub(crate) ibl: ibl::IblGenerator,
    /// The frame bind group (camera, shadow maps, IBL) and the sky pass's
    /// (the sky cube) for the sky they were generated from.
    pub(crate) environment: Option<(
        EnvironmentKey,
        wgpu::BindGroup,
        wgpu::BindGroup,
        Vec<wgpu::BindGroup>,
    )>,
    /// Whether `environment`'s groups bind cubes not baked yet: its bake's
    /// pipelines are not ready (gpu/deferred.rs), and a later frame bakes
    /// them.
    pub(crate) environment_unbaked: bool,
    /// The frame's decal records and their clusters (`fx.rs`), and the CPU
    /// vectors they are packed in, kept between frames.
    pub(crate) decal_buffers: crate::decals::DecalBuffers,
    pub(crate) decal_records: Vec<crate::decals::DecalGpu>,
    pub(crate) decal_spheres: Vec<(glam::Vec3, f32)>,
    pub(crate) decal_bins: clusters::DecalBins,
    /// The textures the frames' decals name, in one (`decal_atlas.rs`), and
    /// what copies them in: made when a decal first names a texture.
    pub(crate) decal_atlas: Option<crate::decal_atlas::DecalAtlas>,
    pub(crate) decal_copies: Option<crate::decal_atlas::DecalCopies>,
    pub(crate) fx_buffer: wgpu::Buffer,
    pub(crate) fx_groups: Option<FxGroups>,
    /// The reflection probes', capture faces' and OIT lists' frame groups
    /// (frame_binds.rs), each kept while what it binds is the same.
    pub(crate) frame_groups: std::cell::RefCell<crate::gpu::bind_cache::BindCache<FrameGroupKey>>,
}

/// What a frame group made beside the environment's binds
/// ([`Renderer::frame_entries`]), by identity: the environment's own group
/// (made again when what it shares with them changes), its layout, the
/// uniform's buffer and offset, the two cubes, the reflections' read, the
/// light tables, the light volumes, the caustics grid, the cloud shadow,
/// the shadow arrays and the OIT lists' arena.
pub(crate) type FrameGroupKey = (
    wgpu::BindGroup,
    wgpu::BindGroupLayout,
    (wgpu::Buffer, u64),
    [wgpu::TextureView; 6],
    [wgpu::Buffer; 3],
    Option<wgpu::Buffer>,
);

/// The shadow passes' state: the cascade and local shadow arrays, their
/// uniforms, pipelines and caches, the shelter map's key and the light
/// cookies.
pub(crate) struct Shadows {
    pub(crate) cascade_map: ShadowMap,
    pub(crate) local_map: ShadowMap,
    /// The cascades' side at [`RenderQuality::shadow_map_scale`] 1 (the
    /// [`RenderDesc`]'s, clamped); [`RenderInfo::shadow_map_size`] is the
    /// side drawn now.
    pub(crate) full_shadow_size: u32,
    /// The local lights' layers' side now ([`LOCAL_SHADOW_SIZE`] at scale 1).
    pub(crate) local_shadow_size: u32,
    pub(crate) shadow_buffer: wgpu::Buffer,
    pub(crate) shadow_bind_group: wgpu::BindGroup,
    /// Shadow layouts: plain, with the material (dissolve), skinned.
    pub(crate) shadow_layouts: [wgpu::PipelineLayout; 3],
    pub(crate) shadow_shader: deferred::Module,
    pub(crate) shadow_pipelines: HashMap<ShadowKey, Deferred<wgpu::RenderPipeline>>,
    /// The shadow pipelines of compact casters (lean, from the compact
    /// vertices) by side.
    pub(crate) compact_shadow_pipelines: HashMap<Faces, Deferred<wgpu::RenderPipeline>>,
    /// What the shadow layers keep from frame to frame (`shadow_cache.rs`),
    /// and per shadow slot the texture a layer's static casters are kept
    /// in while dynamic ones are drawn over it (`shadow_keep.rs`), with
    /// what puts them back (made with the first).
    pub(crate) shadow_cache: shadow_cache::ShadowCache,
    pub(crate) shadow_keep: Option<crate::shadow_keep::ShadowKeep>,
    pub(crate) shadow_cache_maps: Vec<Option<crate::shadow_keep::KeptLayer>>,
    /// What the cache keys each sorted instance on, kept across frames.
    pub(crate) shadow_hashes: shadow_cache::InstanceHashes,
    /// What the weather occlusion map in the cascade array's last layer
    /// was last drawn from (`weather::shelter_key`; `None`: not drawn
    /// since the array was made).
    pub(crate) shelter_key: Option<u64>,
    /// Light cookies in the local shadow array's last layers.
    pub(crate) cookies: area::Cookies,
}

impl Lights {
    /// The local lights: the clusters they reach seen by `view`, and their
    /// records. Answers the records, the shadowed faces and the shadowed
    /// lights the budget dropped (frame.rs `local_lights`).
    pub(crate) fn prepare(
        &mut self,
        scene: &RenderScene,
        view: &clusters::ClusterView,
        position: Vec3,
        budget: frame::LocalShadowBudget,
    ) -> (Vec<frame::LightGpu>, Vec<frame::LocalShadow>, u32) {
        self.clusters.build(&scene.lighting.lights, view);
        let (mut gpu, shadows, dropped) = frame::local_lights(
            &scene.lighting.lights,
            &self.clusters.kept,
            position,
            budget,
        );
        // A far light's record says how far its diffuse light is shaded per
        // pixel (`static_far.rs`).
        let far = static_far::far_lights(scene, self.clusters.skip_rects);
        for (record, i) in gpu.iter_mut().zip(&self.clusters.kept) {
            if far.binary_search(i).is_ok() {
                record.source[1] = scene.lighting.static_reach;
            }
        }
        (gpu, shadows, dropped)
    }

    /// The light tables every lit pass binds: the records, and the
    /// clusters' table and words.
    pub(crate) fn write(&mut self, queue: &wgpu::Queue, lights_gpu: &[frame::LightGpu]) {
        clusters::write_tables(queue, &self.light_tables, lights_gpu, &self.clusters);
        self.records.clear();
        self.records.extend_from_slice(lights_gpu);
    }

    /// The decals' records, and the clusters of `view` they reach, written
    /// for the lit passes. Answers the decals drawn, and those dropped of
    /// the scene's `total` (with the references the bins had no room for).
    pub(crate) fn prepare_decals(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        decals: &[crate::Decal],
        view: &clusters::ClusterView,
        total: u32,
    ) -> (u32, u32) {
        crate::decals::pack_decals(
            decals,
            self.decal_atlas.as_ref(),
            &mut self.decal_records,
            &mut self.decal_spheres,
        );
        let drawn = self.decal_records.len() as u32;
        if drawn > 0 {
            self.clusters
                .bin_decals(&self.decal_spheres, view, &mut self.decal_bins);
            self.decal_buffers
                .write(device, queue, &self.decal_records, &self.decal_bins.cells);
        }
        let dropped = total - drawn
            + if drawn > 0 {
                self.decal_bins.refs_dropped
            } else {
                0
            };
        (drawn, dropped)
    }
}

impl Shadows {
    /// Cookies in the local shadow array past its shadow layers (area.rs),
    /// from layer `base`, and the records of the lights (`kept`) that cast
    /// them.
    pub(crate) fn prepare_cookies<'a>(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        scene: &RenderScene,
        kept: &[usize],
        lights_gpu: &mut [frame::LightGpu],
        base: u32,
        view: impl Fn(TextureHandle) -> Option<&'a wgpu::TextureView>,
    ) {
        if scene.lighting.light_cookies.is_empty() || self.local_map.layers.len() as u32 <= base {
            return;
        }
        self.cookies.prepare(
            device,
            queue,
            scene,
            (&self.local_map.texture, &self.local_map.layers),
            base,
            view,
        );
        self.cookies.patch(scene, kept, lights_gpu, base);
    }
}

/// The sky's resources: its layout, cloud noise, parameters, aurora map, its two pipelines (the sky cube's and the procedural look's) and the live sky's capture.
pub(crate) struct SkyState {
    pub(crate) sky_layout: wgpu::BindGroupLayout,
    /// The clouds' noise volume, bound in the sky group (`clouds.rs`).
    pub(crate) cloud_noise: clouds::CloudNoise,
    /// The sky pass's own uniform (sky.wgsl `SkyParams`): the background's
    /// blurriness and the map it draws, written every frame.
    pub(crate) sky_params: wgpu::Buffer,
    /// The clouds' shadow on the world, bound in every frame group
    /// (`clouds/shadow.rs`).
    pub(crate) cloud_shadow: clouds::CloudShadow,
    /// The aurora's footprint and table, bound in the sky group (`aurora.rs`).
    pub(crate) aurora_map: aurora::AuroraMap,
    /// Hillaire 2020 Sky-View LUT (`media/sky_lut.rs`), bound in the sky group.
    pub(crate) sky_lut: crate::media::sky_lut::SkyLut,
    pub(crate) sky_pipeline: Sampled<wgpu::RenderPipeline>,
    /// The procedural sky of a chosen look drawn per pixel ([`Background::Procedural`]).
    pub(crate) sky_look_pipeline: Sampled<wgpu::RenderPipeline>,
    /// The main camera's clouds at half the frame's size, and the sky drawn under them.
    pub(crate) clouds_low: clouds::CloudsLow,
    /// The grounded ground as a shadow catcher (`ground_heights.rs`).
    pub(crate) ground: ground_heights::GroundCatcher,
    /// The live sky (`sky_capture.rs`): made while the background is the
    /// per-pixel sky.
    pub(crate) sky_capture: Option<sky_capture::SkyCapture>,
}

/// The planar reflections' per-slot buffers and clusters: their frame and effects uniforms, their light tables and the clusters the mirrored cameras build, and whether a missing planar slot was reported.
pub(crate) struct ReflectionTargets {
    /// Per planar reflection slot, as many as [`RenderInfo::planar_reflections`] (0: the one material shaders read
    /// with two, 1: a second surface's): the frame uniform of its mirrored camera.
    pub(crate) reflection_buffer: Vec<wgpu::Buffer>,
    /// Its effect uniform (decals; no screen-space AO).
    pub(crate) reflection_fx_buffer: Vec<wgpu::Buffer>,
    /// Its cluster table and references, over the main view's light records.
    pub(crate) reflection_light_tables: Vec<wgpu::Buffer>,
    pub(crate) reflection_clusters: Vec<clusters::ClusterBuilder>,
    /// A second water surface asked for a planar reflection the renderer
    /// does not draw ([`RenderDesc::planar_reflections`] 1), and the log
    /// said so once.
    pub(crate) warned_planar: bool,
}

/// The strips' resources: their two pipelines, shader, vertex buffer and sampler, hook caches, and the CPU and GPU trails.
pub(crate) struct StripState {
    pub(crate) ribbon_pipelines: [Sampled<wgpu::RenderPipeline>; 2],
    pub(crate) ribbon_pl: wgpu::PipelineLayout,
    pub(crate) strip_pl: Option<wgpu::PipelineLayout>,
    pub(crate) additive: wgpu::BlendState,
    pub(crate) hook_modules: HashMap<usize, wgpu::ShaderModule>,
    /// Hooked strip pipelines keyed by `(points, alpha_idx, samples, hook)`.
    pub(crate) hook_pipelines: HashMap<(bool, usize, u32, usize), Deferred<wgpu::RenderPipeline>>,
    /// Their marks in the reactive target (post/reactive.rs), keyed by
    /// `(points, alpha_idx, hook)`.
    pub(crate) reactive: crate::post::reactive::Pipelines<(bool, usize, Option<usize>)>,
    pub(crate) ribbon_buffer: wgpu::Buffer,
    pub(crate) ribbon_sampler: wgpu::Sampler,
    pub(crate) ribbon_shader: deferred::Module,
    pub(crate) trails: ribbons::Trails,
    /// Trails, ribbons and beams expanded on the GPU, with the trails'
    /// histories stepped in compute (`None`: the device lacks compute or
    /// storage in the vertex stage, and `trails` builds them on the CPU).
    pub(crate) gpu_trails: Option<ribbons_gpu::GpuTrails>,
}

/// Uniform block for `plate.wgsl` (`PlateUniform`).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PlateUniform {
    /// x: mix (0..1), y: fit (0 cover, 1 contain), z: has_cur, w: has_prev.
    pub(crate) params: [f32; 4],
    /// x: alpha mode (0 opaque, 1 keyed alpha), y: viewport aspect (w/h), zw: 0.
    pub(crate) flags: [f32; 4],
    /// Linear camera background / letterbox colour.
    pub(crate) bg: [f32; 4],
}

/// Cache key for a plate bind group: `(cur_index, prev_index, cur_rev, prev_rev, nearest)`.
pub(crate) type PlateCacheKey = (Option<usize>, Option<usize>, u64, u64, bool);

/// The sprites' resources: their samplers and layouts, pipelines (plain, additive, untonemapped, cover, glow, text), effects uniform and instance buffer, the white group, and the optional array, mesh, normal, hook and GPU tile renderers.
pub(crate) struct SpriteState {
    pub(crate) sprite_sampler: wgpu::Sampler,
    pub(crate) sprite_sampler_nearest: wgpu::Sampler,
    pub(crate) sprite_layout: wgpu::BindGroupLayout,
    pub(crate) sprite_pipeline: Sampled<wgpu::RenderPipeline>,
    pub(crate) sprite_additive_pipeline: Sampled<wgpu::RenderPipeline>,
    /// Alpha-blended sprites kept out of the tone curve, and the cover
    /// that sets the HDR alpha to 1 before the first of them
    /// ([`UNTONEMAPPED_BLEND`]).
    pub(crate) sprite_untonemapped_pipeline: Sampled<wgpu::RenderPipeline>,
    pub(crate) sprite_cover_pipeline: Sampled<wgpu::RenderPipeline>,
    /// Background plate (`plate.wgsl` `fs_plate`, far plane) and over-scene
    /// plate (`fs_plate_over`, after sprites before Tonemap/Stylise), with
    /// their bind group layout, uniforms, and cached groups.
    pub(crate) plate_layout: wgpu::BindGroupLayout,
    pub(crate) plate_pipeline: Sampled<wgpu::RenderPipeline>,
    pub(crate) plate_over_pipeline: Sampled<wgpu::RenderPipeline>,
    pub(crate) plate_under_uniform: wgpu::Buffer,
    pub(crate) plate_over_uniform: wgpu::Buffer,
    pub(crate) plate_under_group: Option<(PlateCacheKey, wgpu::BindGroup)>,
    pub(crate) plate_over_group: Option<(PlateCacheKey, wgpu::BindGroup)>,
    pub(crate) sprite_glow_pipeline: Deferred<wgpu::RenderPipeline>,
    pub(crate) msdf_pipeline: Sampled<wgpu::RenderPipeline>,
    pub(crate) sprite_fx_layout: wgpu::BindGroupLayout,
    pub(crate) sprite_fx_buffer: wgpu::Buffer,
    pub(crate) sprite_buffer: wgpu::Buffer,
    /// What `sprite_buffer` holds: a frame writes only the instances that
    /// changed (none for a 2D scene that stood still).
    pub(crate) sprite_upload: crate::gpu::buffers::RetainedUpload,
    pub(crate) white_sprite_group: wgpu::BindGroup,
    /// The array sprite pipelines, made on the first frame that draws one.
    pub(crate) sprite_arrays: Option<sprite_array::SpriteArrayPipelines>,
    /// The sprite mesh pipelines and buffer, made on the first frame that draws one.
    pub(crate) sprite_meshes: Option<sprite_mesh::SpriteMeshRenderer>,
    pub(crate) sprite_skin_supported: bool,
    /// The normal-mapped sprite pipelines and texture groups, made on the
    /// first frame that draws a normal-mapped texture lit.
    pub(crate) sprite_normals: Option<sprite_normals::SpriteNormals>,
    /// Sprites drawn with a material shader (`sprite_hooks.rs`), made on
    /// the first frame that draws one.
    pub(crate) sprite_hooks: Option<sprite_hooks::SpriteHooks>,
    pub(crate) tiles_gpu: Option<tiles_gpu::Tiles>,
    pub(crate) tiles_gpu_supported: bool,
    /// The sprite and strip modules, for their OIT pipelines.
    pub(crate) sprite_shader: deferred::Module,
    /// The plain sprites' marks in the reactive target (post/reactive.rs),
    /// by blend.
    pub(crate) reactive: crate::post::reactive::Pipelines<SpriteBlend>,
}

/// A 3D world renderer made by the first frame that draws what it draws.
/// Its functions and its shader text are the engine's `world3d` module
/// (packages/engine/scripts/wasm-modules.json), which a game that draws no
/// terrain, scattered copy, grass, planar water or 3D fluid never loads:
/// `make` calls into it, through a closure the frame path does not follow.
pub(crate) struct OnDemand<T> {
    value: Option<T>,
    make: Option<deferred::MakeAnywhere<T>>,
}

impl<T> OnDemand<T> {
    pub(crate) fn new(make: deferred::MakeAnywhere<T>) -> Self {
        OnDemand {
            value: None,
            make: Some(make),
        }
    }

    /// The renderer, once a frame made it.
    pub(crate) fn get(&self) -> Option<&T> {
        self.value.as_ref()
    }

    pub(crate) fn get_mut(&mut self) -> Option<&mut T> {
        self.value.as_mut()
    }

    /// The renderer, made now if no frame made it yet; and whether it was.
    pub(crate) fn make(&mut self) -> (&mut T, bool) {
        let made = self.value.is_none();
        if made {
            let make = self
                .make
                .take()
                .expect("an on-demand renderer is made once");
            self.value = Some(make());
        }
        (self.value.as_mut().expect("made above"), made)
    }
}

/// The 3D world's renderers: water, 3D fluids, terrain, scattered copies, grass, metaballs, the wind field and trample map, the visual simulations, surfaces and garments, and the crowds' GPU path and impostors.
pub(crate) struct WorldRenderers {
    pub(crate) water: OnDemand<water::WaterRenderer>,
    pub(crate) fluid3d: OnDemand<fluid3d::Fluid3dRenderer>,
    pub(crate) terrain: OnDemand<terrain::TerrainRenderer>,
    /// The terrains' effect group (every frame binds it, whether or not it
    /// draws a terrain).
    pub(crate) terrain_fx: terrain::fx::TerrainFx,
    pub(crate) scatter: OnDemand<scatter::ScatterRenderer>,
    pub(crate) grass: OnDemand<grass::GrassRenderer>,
    pub(crate) metaballs: metaballs::MetaballRenderer,
    /// The vegetation's simulated wind field (`wind_field.rs`).
    pub(crate) wind_field: wind_field::WindFieldSim,
    /// The grass trample map (`trample.rs`).
    pub(crate) trample: trample::Trample,
    /// The GPU solver of visual fluids ([`VisualFluid`]), with `visual`.
    pub(crate) visual_fluids: Option<visual_fluid::VisualFluids>,
    pub(crate) surfaces: Option<surface::SurfacePipelines>,
    pub(crate) garments: Option<garment_gpu::Pipelines>,
    pub(crate) pre_skin: Option<crate::mesh::pre_skin::PreSkinPipelines>,
    /// The GPU solver of visual bodies ([`VisualBody`]), with `surfaces`.
    pub(crate) visual: Option<visual_sim::VisualPipelines>,
    /// Whether crowds can be culled and drawn on the GPU (indirect draws
    /// with a first instance), and their culling once a frame used it.
    pub(crate) crowd_indirect: bool,
    pub(crate) crowd_gpu: Option<crowd_gpu::CrowdCulling>,
    /// The last frame's crowd tables, refilled each frame (crowd.rs
    /// `build`): fifty thousand members' tables are megabytes.
    pub(crate) crowd_tables: crate::crowd::CrowdFrame,
    /// Crowd impostors' atlases (`crowd_impostor.rs`), made when a crowd
    /// with an impostor is first drawn.
    pub(crate) crowd_impostors: Option<crowd_impostor::CrowdImpostors>,
}
