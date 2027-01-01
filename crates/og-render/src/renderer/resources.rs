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
    /// y: the dither turn (`turn % 64` as f32), z: 1 where foliage stands at
    /// rest, w: 1 under a toon style (shadow_pass.wgsl).
    pub(crate) params: [f32; 4],
    /// Shadows draw only the current deformation; motion history lives in Frame.
    pub(crate) foliage_wind: crate::foliage::FoliageWind,
}

const _: () = assert!(std::mem::size_of::<ShadowPassUniform>() <= 256);

/// An instance in the instance buffers: its columns' xyz, its
/// texture-array layer and its look ([`instances::GpuTransform`]).
pub(crate) const INSTANCE_STRIDE: u64 = std::mem::size_of::<instances::GpuTransform>() as u64;

pub(crate) const INSTANCE_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: INSTANCE_STRIDE,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![4 => Float32x3, 5 => Float32x3, 6 => Float32x3, 7 => Float32x3, 8 => Uint32x4],
};

pub(crate) struct GpuMaterial {
    pub(crate) revision: u64,
    /// How often a texture its shadow reads ([`GpuMaterial::cast_textures`])
    /// was uploaded again: its own `revision` stands
    /// ([`GpuMaterial::cast_revision`]).
    pub(crate) cut: u64,
    /// Its standard uniform (the group's binding 0) and the shader
    /// parameters it holds: a parameter change is written into it in place.
    pub(crate) factors: wgpu::Buffer,
    pub(crate) params: Option<[[f32; 4]; MAX_SHADER_PARAMS]>,
    /// The standard group: every pass but a physical material's lit one.
    pub(crate) bind_group: MaterialGroup,
    /// A physical material's group for its lit pass (`physical.rs`).
    pub(crate) physical: Option<MaterialGroup>,
    /// An array-map material's group for its lit and prepass passes
    /// ([`material::ArrayMaps`]); its shadows bind the standard group.
    pub(crate) array: Option<MaterialGroup>,
    /// The anisotropy its groups' sampler filters with: behind
    /// [`SharedResources::material_anisotropy`] until its turn to take the
    /// new one (`assets.rs`).
    pub(crate) anisotropy: u16,
    pub(crate) side: Side,
    /// Drawn in the sorted pass, back to front: blended or transmissive.
    pub(crate) transparent: bool,
    /// Blended (no depth write).
    pub(crate) blend: bool,
    /// Refracts the copy of the opaque scene.
    pub(crate) transmissive: bool,
    /// Positive thickness marks a volume; thin walls need no exit capture.
    pub(crate) volumetric: bool,
    /// Strands of hair ([`StandardMaterial::hair`]).
    pub(crate) hair: bool,
    /// And no layer besides ([`StandardMaterial::is_only_hair`]).
    pub(crate) only_hair: bool,
    /// An eye ([`StandardMaterial::irisRadius`]).
    pub(crate) eye: bool,
    /// The layers over, in and under its surface ([`StandardMaterial::layers`]).
    pub(crate) layers: u32,
    /// The widest scatter distance of an opaque material light spreads under
    /// ([`StandardMaterial::subsurface`], metres; 0: none).
    pub(crate) scatter: f32,
    /// Discards pixels (shadows draw it with the material).
    pub(crate) dissolve: bool,
    /// Turns its alpha test into sample coverage (`alphaToCoverage`): its
    /// lit pass keeps a rim of pixels that the prepass cuts.
    pub(crate) coverage: bool,
    /// Has its own outline (turns the outline pass on).
    pub(crate) outline: bool,
    /// Its outline's width in pixels (0: none), before the style's
    /// distance scaling.
    pub(crate) outline_width: f32,
    /// Its outline's colour (linear).
    pub(crate) outline_color: [f32; 3],
    /// Uses toon, rim, flash or dissolve.
    pub(crate) effects: bool,
    /// The lit features it draws with (`Features::of_material`).
    pub(crate) features: crate::pipeline_features::Features,
    /// Its material shader (the scene's index).
    pub(crate) shader: Option<usize>,
    /// Cuts none of its triangles and lets no light through (opaque, no
    /// alpha test or dissolve), a `discard` of its shader's own apart.
    pub(crate) solid: bool,
    /// Writes exactly the depth of its triangles (solid, no shader): GPU
    /// culling may draw it as an occluder.
    pub(crate) occluder: bool,
    /// Plain: an occluder with no texture, no effect (toon, rim, flash,
    /// outline) and not physical. Its unskinned instances draw through the
    /// lean lit and prepass pipelines (`pbr_lean.wgsl`): the same pixels
    /// with fewer attributes read, fewer varyings and (unless fading in)
    /// no discard.
    pub(crate) lean: bool,
    /// Its shader draws a surface of its own in the mesh's box
    /// ([`crate::MaterialShader::draws_shape`]).
    pub(crate) shape: bool,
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

/// A material's group and what it binds, so that it can be made again with
/// another sampler and nothing else of the material.
pub(crate) struct MaterialGroup {
    group: wgpu::BindGroup,
    label: &'static str,
    layout: wgpu::BindGroupLayout,
    parts: Vec<MaterialPart>,
}

#[derive(Clone)]
pub(crate) enum MaterialPart {
    Buffer(wgpu::Buffer),
    View(wgpu::TextureView),
    /// The materials' sampler ([`SharedResources::material_sampler`]).
    Sampler,
}

impl MaterialGroup {
    pub(crate) fn new(
        device: &wgpu::Device,
        label: &'static str,
        layout: &wgpu::BindGroupLayout,
        parts: Vec<MaterialPart>,
        sampler: &wgpu::Sampler,
    ) -> MaterialGroup {
        MaterialGroup {
            group: Self::bind(device, label, layout, &parts, sampler),
            label,
            layout: layout.clone(),
            parts,
        }
    }

    fn resample(&mut self, device: &wgpu::Device, sampler: &wgpu::Sampler) {
        self.group = Self::bind(device, self.label, &self.layout, &self.parts, sampler);
    }

    fn bind(
        device: &wgpu::Device,
        label: &str,
        layout: &wgpu::BindGroupLayout,
        parts: &[MaterialPart],
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        let resources: Vec<_> = (parts.iter())
            .map(|p| match p {
                MaterialPart::Buffer(b) => b.as_entire_binding(),
                MaterialPart::View(v) => wgpu::BindingResource::TextureView(v),
                MaterialPart::Sampler => wgpu::BindingResource::Sampler(sampler),
            })
            .collect();
        crate::bind_group(device, label, layout, &resources)
    }
}

impl std::ops::Deref for MaterialGroup {
    type Target = wgpu::BindGroup;
    fn deref(&self) -> &wgpu::BindGroup {
        &self.group
    }
}

impl<'a> From<&'a MaterialGroup> for Option<&'a wgpu::BindGroup> {
    fn from(group: &'a MaterialGroup) -> Self {
        Some(&group.group)
    }
}

impl GpuMaterial {
    /// Its groups made again with `sampler`, which filters with `anisotropy`:
    /// its uniform, its textures and what was made from them stay.
    pub(crate) fn resample(
        &mut self,
        device: &wgpu::Device,
        sampler: &wgpu::Sampler,
        anisotropy: u16,
    ) {
        self.bind_group.resample(device, sampler);
        for group in [&mut self.physical, &mut self.array].into_iter().flatten() {
            group.resample(device, sampler);
        }
        self.anisotropy = anisotropy;
    }

    /// What a shadow drawn with it is known by: another after an edit, and
    /// after a texture it reads came (over its stand-in, a clear one) or
    /// changed.
    pub(crate) fn cast_revision(&self) -> u64 {
        self.revision ^ self.cut.rotate_left(32)
    }

    /// The textures of `m`, its material, that a shadow drawn with it reads,
    /// as `shadow_pipeline_desc` picks the caster's fragment stage: with a
    /// material shader (`fs_hooked`) any, for the shader to say; cutting
    /// texels ([`Batch::shadow_cut`], `fs_dissolve`) the colour's and the
    /// dissolve's; else none.
    pub(crate) fn cast_textures(&self, m: &StandardMaterial) -> [Option<TextureHandle>; 8] {
        let cuts = self.dissolve || self.transparent;
        let all = m.textures();
        std::array::from_fn(|i| {
            all[i].filter(|_| self.shader.is_some() || (cuts && matches!(i, 0 | 7)))
        })
    }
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
        Mips::Generate | Mips::Cutout { .. } => (0..mips::mip_count(texture.width, texture.height))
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
    /// Whether materials are left that filter with the sampler before
    /// [`SharedResources::material_sampler`] (`GpuMaterial::anisotropy`).
    pub(crate) resampling: bool,
    /// The lit features of every material, as the material pass last left
    /// them: what a frame's lit variants need for its materials
    /// (`Features::of_material`).
    pub(crate) material_features: crate::pipeline_features::Features,
    /// Pre-folded `materials.iter().any(|m| m.effects)`.
    pub(crate) any_effects: bool,
    /// Pre-folded `materials.iter().any(|m| m.wireframe.is_some())`.
    pub(crate) any_wire: bool,
    pub(crate) scene_id: u64,
    /// Monotonic revision bumped whenever any mesh, texture, or material
    /// changes on the GPU.
    pub(crate) asset_rev: u64,
    /// Monotonic revision bumped whenever any mesh's `bounds`, `index_count`,
    /// or `compact` changes (including foliage sway bounds).
    pub(crate) mesh_bounds_rev: u64,
    /// Last validated `(kept.list, removal_serial, instances.len())` for
    /// incremental `stale_handle` checks.
    pub(crate) stale_checked: Option<(u64, u64, usize)>,
    pub(crate) meshes: Vec<GpuMesh>,
    /// Incremented whenever a new or deferred mesh finishes uploading.
    pub(crate) meshes_ready: u64,
    /// GPU simulation surfaces (`systems/softbody/surface.rs`), parallel to `meshes`.
    pub(crate) surfaces: Vec<Option<crate::surface::SurfaceMesh>>,
    /// Coats drawn as strands (`systems/groom/strands.rs`), parallel to `meshes`.
    pub(crate) strands: Vec<Option<crate::strands::StrandMesh>>,
    /// Slab-based GPU mesh vertex/position/index allocator (`mesh/allocator.rs`).
    pub(crate) mesh_allocator: Option<crate::MeshAllocator>,
    /// The lit shader with each of the scene's material shaders.
    pub(crate) shaders: Vec<wgpu::ShaderModule>,
    /// What each of them declares: a full one's prepass is its own and marks
    /// no seams.
    pub(crate) shader_features: Vec<crate::pipeline_features::Features>,
    /// The shadow shader with each of them.
    pub(crate) shadow_shaders: Vec<wgpu::ShaderModule>,
    /// Their lit pipelines.
    pub(crate) hook_pipelines: FxHashMap<HookKey, Deferred<wgpu::RenderPipeline>>,
    /// Their shadow pipelines by (shader, side, skinned, coat), and their
    /// prepass ones by (shader, side, skinned, discard, `Batch::own_weather`).
    pub(crate) hook_shadow_pipelines:
        FxHashMap<(usize, Faces, bool, bool), Deferred<wgpu::RenderPipeline>>,
    pub(crate) hook_prepass_pipelines:
        FxHashMap<(usize, Faces, bool, bool, bool), crate::pipeline_features::RenderVariants>,
    pub(crate) surface_prepass_pipelines:
        FxHashMap<(Option<usize>, Faces, bool, bool), crate::pipeline_features::RenderVariants>,
    pub(crate) garments: FxHashMap<(u64, usize), crate::garment_gpu::Mesh>,
    /// The physical lit shader with a material shader, made when a physical
    /// material first uses it, and its pipelines.
    pub(crate) physical_shaders: FxHashMap<usize, wgpu::ShaderModule>,
    pub(crate) physical_hook_pipelines: FxHashMap<PhysicalHookKey, Deferred<wgpu::RenderPipeline>>,
    /// Physical materials' packed maps, shared by materials with the same maps.
    pub(crate) packs: FxHashMap<physical::PackKey, wgpu::TextureView>,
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
    /// Each morphed mesh's reach per target (`skin::morph_reaches`), by mesh.
    pub(crate) morph_reaches: Vec<Vec<f32>>,
    /// Per mesh: (first header, targets) in the GPU morph storage.
    pub(crate) morph_ranges: Vec<(u32, u32)>,
    /// First unused texel, excluding spare capacity.
    pub(crate) morph_end: usize,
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

impl SceneCache {
    /// Mesh `i`'s vertices of the frame before, where compute writes them.
    pub(crate) fn previous_vertices(&self, i: usize) -> Option<&wgpu::Buffer> {
        let surface = self.surfaces[i].as_ref().map(|s| &s.history);
        let strands = self.strands[i].as_ref().map(|s| &s.history);
        surface.or(strands).map(|h| &h.previous)
    }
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

pub(crate) use crate::environment::EnvironmentKey;

/// One (mesh, material) run of the sorted instances.
/// Whether a batch is a coat's strands with a physical material: its lit
/// pipeline reads the hair around each point (coat.wgsl `OG_COAT`), and its
/// shadow pipeline turns them to the light (shadow.wgsl `OG_COAT`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Coat {
    /// No strands: with the material's layers alone (physical.wgsl
    /// `OG_LAYERS`), none where its reflectance makes it physical.
    No(u32),
    /// Hair with other layers of the material over or under it.
    Layered,
    /// Hair alone (coat.wgsl `OG_ONLY_HAIR`).
    Hair,
    /// No strands, but an eye, whose iris a pipeline of its own lights through
    /// the cornea (eye.wgsl `OG_EYE`), with its layers.
    Eye(u32),
}

impl Coat {
    pub(crate) fn is_some(self) -> bool {
        matches!(self, Self::Layered | Self::Hair)
    }

    /// Of a batch that draws no strands with `m`.
    pub(crate) fn bare(m: &GpuMaterial) -> Self {
        match m.eye {
            true => Self::Eye(m.layers),
            false => Self::No(m.layers),
        }
    }
}

#[derive(Clone)]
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
    pub(crate) coat: Coat,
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
    /// One of its instances is not where it was the frame before, or may
    /// not be ([`Renderer::note_moves`]).
    pub(crate) moves: bool,
    /// Its instances carry their own weather ([`instances::Run::worn`]).
    pub(crate) worn: bool,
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
    /// The box of its instances' world spheres ([`instances::Run::reach`]);
    /// none where it is not known: a skinned batch, whose instances are
    /// culled by boxes of their own, and one holding debris, which the GPU
    /// moves.
    pub(crate) reach: Option<(Vec3, Vec3)>,
    /// A crowd's draw (`crowd.rs`, its index in the frame's crowd draws)
    /// drawn from the crowd cull's records and indirect draws, not the
    /// skinned instances' (`crowd_gpu.rs`).
    pub(crate) crowd: Option<u32>,
    /// A skinned batch the frame draws in no pass: a part of its models is
    /// not made (`visibility/models.rs`).
    pub(crate) left_out: bool,
}

/// The effect bind groups and what they were made from.
pub(crate) struct FxGroups {
    /// What the groups read: the graph, the scene, the decals' atlas and
    /// buffers, AO, the 2D light map, the planar reflection and the cover
    /// field's revision.
    pub(crate) key: (u64, u64, Option<u32>, u32, bool, bool, bool, u64),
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

/// How a lit pipeline's fragments are cut ([`Batch::lit_cut`]).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Cut {
    /// Never: the shader's `DISCARD` override is false and alpha-to-coverage
    /// is off, so opaque geometry retains hardware Early-Z / Hi-Z.
    No,
    /// By the alpha test, a dissolve or a reveal fade, writing the depth of
    /// the pixels kept.
    Writes,
    /// The same cut over the depth the prepass wrote for the surface
    /// ([`crate::post::shares_prepass_depth`]): it tests that depth and
    /// leaves it, so the GPU rejects the hidden fragments before shading
    /// them (a shader that may discard and writes depth shades every
    /// fragment first: in a crown, each layer of needles behind the nearest).
    Over,
}

impl Cut {
    pub(crate) fn of(discard: bool) -> Self {
        if discard { Self::Writes } else { Self::No }
    }
}

/// The lit pipelines: (side, blended, skinned, cut). The effect shader
/// (`EFFECTS`) is a feature of the built-in ones' variants
/// (pipeline_features.rs); the material shaders', array maps' and physical
/// ones', made with every feature, always carry it. The physical pipelines
/// are keyed the same (`physical.rs`).
pub(crate) type PbrKey = (Faces, bool, bool, Cut);
/// The material shaders' lit pipelines: (shader, key,
/// `Features::filter_index`, [`Batch::own_weather`]).
pub(crate) type HookKey = (usize, PbrKey, usize, bool);
/// The material shaders' physical lit pipelines: (shader, key,
/// `Features::filter_index`, coat, [`Batch::own_weather`], whether the light
/// under it is spread over the screen: diffusion.rs).
pub(crate) type PhysicalHookKey = (usize, PbrKey, usize, Coat, bool, bool);
/// The shadow pipelines: (side, skinned, cutting texels:
/// [`Batch::shadow_cut`], or a simulated surface's).
pub(crate) type ShadowKey = (Faces, bool, bool, bool);
/// What a lit pass's draws switch pipelines on: (side, coat, blended, effects,
/// material shader, physical, lean, dissolve, compact, array, cut over the
/// prepass's depth: [`Cut::Over`], [`Batch::own`]).
pub(crate) type LitDrawKey = (
    Faces,
    Coat,
    bool,
    bool,
    Option<usize>,
    bool,
    bool,
    bool,
    bool,
    bool,
    bool,
    crate::pipeline_features::Features,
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
    /// A reveal fade changes the discard test, not the single-sample target.
    /// Share the cutout shader across both ends of the fade on WebGPU. Keep
    /// the MSAA states separate (alpha-to-coverage), and the compact path
    /// depth-friendly: fading instances never use compact vertices.
    pub(crate) fn shared_discard(samples: u32) -> bool {
        cfg!(target_arch = "wasm32") && samples == 1
    }

    /// Whether the prepass cuts it, and the main pass what no material shader
    /// draws: its alpha test or a fade, or the surface its shader describes,
    /// which leaves open what of its box no ray meets.
    pub(crate) fn lit_discard(&self, samples: u32) -> bool {
        self.dissolve
            || self.faces.shape
            || (Self::shared_discard(samples) && !self.compact && !self.blend)
    }

    /// Whether its lit pipeline may cut. A material shader's always may: a
    /// solid material is drawn whole and, while it fades in, cut, and each
    /// pipeline of a shader is long to make.
    pub(crate) fn may_cut(&self, samples: u32) -> bool {
        self.shader.is_some() || self.lit_discard(samples)
    }

    /// How its lit pipeline cuts ([`Cut`]). `over`: the pass draws it over
    /// the depth the prepass wrote for it ([`Renderer::over_prepass`]).
    pub(crate) fn lit_cut(&self, samples: u32, over: bool) -> Cut {
        match self.may_cut(samples) {
            false => Cut::No,
            true if over => Cut::Over,
            true => Cut::Writes,
        }
    }

    /// The features its instances bring: the dissolve where they may be cut
    /// by their own surface ([`crate::InstanceFx::grain`]) rather than by the
    /// dither alone, and the weather where they may carry their own. They are
    /// the batch's and not the frame's, so one body that burns away, or the
    /// last muddy one that leaves, changes the pipelines of nothing else.
    pub(crate) fn own(&self, skinned: bool) -> crate::pipeline_features::Features {
        use crate::pipeline_features::Features;
        Features::NONE
            .with(Features::DISSOLVE, self.reveal && self.own_weather(skinned))
            .with(Features::CARRIED, self.worn)
    }

    /// What its lit pipelines draw with in any pass but the camera's opaque
    /// one, in a frame with `frame`'s features: those, its [`Self::own`] and
    /// a gather of its own.
    pub(crate) fn features(
        &self,
        skinned: bool,
        frame: crate::pipeline_features::Features,
    ) -> crate::pipeline_features::Features {
        frame | self.own(skinned) | crate::pipeline_features::Features::GI_OWN
    }

    /// [`Self::features`] of the camera's opaque pass, whose features are
    /// `camera` ([`Renderer::camera_features`]).
    pub(crate) fn camera_features(
        &self,
        skinned: bool,
        camera: crate::pipeline_features::Features,
    ) -> crate::pipeline_features::Features {
        (camera | self.own(skinned))
            .with(crate::pipeline_features::Features::GI_OWN, self.gathers())
    }

    /// Whether it gathers the probes' light for itself wherever it is drawn:
    /// no prepass draws what is see-through, and a material shader's own
    /// shape may be though it draws as opaque.
    pub(crate) fn gathers(&self) -> bool {
        self.transparent || self.shader.is_some()
    }

    /// The features of its clusters in lit view `view` (0 the camera).
    pub(crate) fn view_features(
        &self,
        view: u32,
        camera: crate::pipeline_features::Features,
    ) -> crate::pipeline_features::Features {
        match view {
            0 => self.camera_features(false, camera),
            _ => self.features(false, camera),
        }
    }

    /// [`Self::features`] of its prepass: where it is rigid, without the
    /// previous frame's place where it stood still. A material shader moves
    /// its vertices by the clock and a simulated surface by its solver, so
    /// theirs keep it.
    pub(crate) fn prepass_features(
        &self,
        skinned: bool,
        frame: crate::pipeline_features::Features,
    ) -> crate::pipeline_features::Features {
        let features = self.features(skinned, frame);
        match self.moves || skinned {
            true => features,
            false => features.without(crate::pipeline_features::Features::MOVES),
        }
    }

    /// Whether its pipeline is made for instances that may carry their own
    /// weather or dissolve: a plain batch says so of its instances
    /// ([`Self::worn`]), and every skinned one may.
    pub(crate) fn own_weather(&self, skinned: bool) -> bool {
        self.worn || skinned
    }

    /// Whether the bindless lit pipelines can draw it, whose material is `m`:
    /// the one answer for the camera's list, which merges the draws of such
    /// batches, for the pass that draws them and for making the pipelines.
    /// (`physical` is the pass's to say: one without the physical group draws
    /// a physical batch as a standard one.)
    pub(crate) fn takes_bindless(&self, m: &GpuMaterial) -> bool {
        !self.blend
            && !self.transmissive
            && !self.array
            && !self.compact
            && self.shader.is_none()
            && !self.dissolve
            && !self.reveal
            && !self.worn
            && m.bindless_ok
    }

    /// Whether its casters cut texels in the shadow passes (the material
    /// group bound, a fragment stage): dissolving or alpha-tested, or
    /// blended or transmissive, whose shadow is alpha-hashed
    /// (`material::casts_hashed`).
    pub(crate) fn shadow_cut(&self) -> bool {
        self.dissolve || self.transparent
    }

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

/// The frame's lighting every lit pass binds: the frame uniform, the light
/// tables and clusters, the irradiance field, the IBL and environment, the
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
    /// The scene's lamps that reach hair, in the order their records number
    /// them, and how many there is room for (systems/groom/density.rs).
    pub(crate) on_hair: Vec<usize>,
    pub(crate) on_hair_most: usize,
    pub(crate) clusters: clusters::ClusterBuilder,
    /// Baked lighting: lightmap pages and uvs.
    pub(crate) lightmaps: lightmap::Lightmaps,
    /// The irradiance field: its buffer (frame binding 8, with the sky's
    /// harmonics and the reflection probes' table) and its moments atlas
    /// (frame binding 4; field.rs).
    pub(crate) field: field::Field,
    /// The rect lights' LTC table (frame binding 11).
    pub(crate) ltc: wgpu::Buffer,
    /// A sea's caustics grid (W2, `water::caustic_buffer`), in the frame group.
    pub(crate) caustic_grid: wgpu::Buffer,
    /// What lies on things of themselves (`SceneObjects::worn`), in the
    /// frame group.
    pub(crate) worn: og_gpu::data_texture::DataTexture,
    /// The image-based light, regenerated into the same textures for a new sky.
    pub(crate) ibl: ibl::IblGenerator,
    /// What surfaces reflect: the environment and the reflection probes
    /// (frame binding 3; reflection_atlas.rs).
    pub(crate) reflections: reflection_atlas::ReflectionAtlas,
    /// The frame bind group (camera, shadow maps, IBL) and the sky pass's
    /// (the sky cube) for the sky they were generated from.
    pub(crate) environment: Option<(
        EnvironmentKey,
        wgpu::BindGroup,
        wgpu::BindGroup,
        Vec<wgpu::BindGroup>,
    )>,
    /// Contents of the reflection atlas's environment layer, independent
    /// of the frame groups (which also bind shadows, SSR and the field).
    pub(crate) baked_environment: Option<EnvironmentKey>,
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
    /// The probe faces' and OIT lists' frame groups (frame_binds.rs), each
    /// kept while what it binds is the same.
    pub(crate) frame_groups: std::cell::RefCell<crate::gpu::bind_cache::BindCache<FrameGroupKey>>,
}

/// What a frame group made beside the environment's binds
/// ([`Renderer::frame_entries`]), by identity: the environment's own group
/// (made again when what it shares with them changes), its layout, the
/// uniform's buffer and offset, the reflection atlas, the field's moments,
/// the reflections' read, the cloud shadow, the shadow atlas, the cookies,
/// the light tables, the field, the caustics grid and the OIT lists' arena.
pub(crate) type FrameGroupKey = (
    wgpu::BindGroup,
    wgpu::BindGroupLayout,
    (wgpu::Buffer, u64),
    [wgpu::TextureView; 6],
    [wgpu::Buffer; 3],
    Option<wgpu::Buffer>,
);

/// The shadow passes' state: the shadow atlas, the passes' uniforms,
/// pipelines and caches, the shelter map's key and the light cookies.
pub(crate) struct Shadows {
    pub(crate) atlas: ShadowAtlas,
    /// The atlas's comparison sampler (frame.wgsl `shadow_compare`).
    pub(crate) compare: wgpu::Sampler,
    /// The cascades' side at [`RenderQuality::shadow_map_scale`] 1 (the
    /// [`RenderDesc`]'s, clamped); [`RenderInfo::shadow_map_size`] is the
    /// side drawn now.
    pub(crate) full_shadow_size: u32,
    pub(crate) shadow_buffer: wgpu::Buffer,
    pub(crate) shadow_bind_group: wgpu::BindGroup,
    /// Shadow layouts: plain, with the material (dissolve), skinned.
    pub(crate) shadow_layouts: [wgpu::PipelineLayout; 3],
    pub(crate) shadow_shader: deferred::Module,
    pub(crate) shadow_pipelines: FxHashMap<ShadowKey, Deferred<wgpu::RenderPipeline>>,
    /// The shadow pipelines of compact casters (lean, from the compact
    /// vertices) by side.
    pub(crate) compact_shadow_pipelines: FxHashMap<Faces, Deferred<wgpu::RenderPipeline>>,
    /// What the shadow views keep from frame to frame (`shadow_cache.rs`),
    /// and per shadow slot the texture a view's static casters are kept
    /// in while dynamic ones are drawn over it (`shadow_keep.rs`), with
    /// what clears a tile, saves a view and puts it back.
    pub(crate) shadow_cache: shadow_cache::ShadowCache,
    /// Each cascade's grid, then the far square's.
    pub(crate) sun_grids: [crate::shadow_fit::SunGrid; crate::frame::CASCADES + 1],
    /// Camera clipping planes of each drawn overlay, including its guard band.
    pub(crate) cascade_guards: [Vec<glam::Vec4>; crate::frame::CASCADES],
    /// Whether the last composite could contain an animated character.
    pub(crate) cascade_posed: [bool; crate::frame::CASCADES],
    pub(crate) shadow_keep: crate::shadow_keep::ShadowKeep,
    pub(crate) shadow_cache_maps: Vec<Option<crate::shadow_keep::KeptLayer>>,
    /// What the cache keys each sorted instance on, kept across frames.
    pub(crate) shadow_hashes: shadow_cache::InstanceHashes,
    /// What the weather occlusion map in its atlas layers holds
    /// (`shadow_inputs.rs`; `None`: not drawn since the atlas was made).
    pub(crate) shelter_held: Option<crate::weather::Held>,
    /// The way that map last looked and where in the world it was centred.
    pub(crate) shelter_at: Option<(Vec3, glam::DVec3)>,
    /// The same of the map along the wind, and the way it looks.
    pub(crate) lee_key: Option<u64>,
    pub(crate) lee_at: Option<(Vec3, glam::DVec3)>,
    /// The local lights' shadow views this frame (clusters.rs
    /// `shadow_tile`), which every light table repeats.
    pub(crate) tiles: Vec<crate::TileGpu>,
    /// The light cookies, in their own array.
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
        for (k, i) in self.on_hair.iter().enumerate() {
            if let Some(at) = self.clusters.kept.iter().position(|kept| kept == i) {
                gpu[at].source[1] = (k + 1) as f32;
            }
        }
        (gpu, shadows, dropped)
    }

    /// The light tables every lit pass binds: the records, the shadow
    /// views, and the clusters' table and words.
    pub(crate) fn write(
        &mut self,
        queue: &wgpu::Queue,
        lights_gpu: &[frame::LightGpu],
        tiles: &[crate::TileGpu],
    ) {
        clusters::write_tables(queue, &self.light_tables, lights_gpu, tiles, &self.clusters);
        self.records.clear();
        self.records.extend_from_slice(lights_gpu);
    }

    /// The decals' records, and the clusters they reach of the main `view`
    /// and of each of `mirrors` (a planar reflection's, with the builder of
    /// its lights' clusters), written for the lit passes with the terrains'
    /// `marks`. Answers the decals drawn, and those dropped of the scene's
    /// `total` (with the references the bins had no room for).
    pub(crate) fn prepare_decals(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        decals: &[crate::Decal],
        view: &clusters::ClusterView,
        mirrors: &[(&clusters::ClusterBuilder, clusters::ClusterView)],
        total: u32,
        marks: crate::gpu::buffers::VersionedWords<'_>,
    ) -> (u32, u32) {
        crate::decals::pack_decals(
            decals,
            self.decal_atlas.as_ref(),
            &mut self.decal_records,
            &mut self.decal_spheres,
        );
        let drawn = self.decal_records.len() as u32;
        self.decal_bins.clear(1 + mirrors.len());
        if drawn > 0 {
            let (spheres, bins) = (&self.decal_spheres, &mut self.decal_bins);
            self.clusters.bin_decals(spheres, view, 0, bins);
            for (k, (builder, view)) in mirrors.iter().enumerate() {
                builder.bin_decals(spheres, view, 1 + k, bins);
            }
        }
        if drawn > 0 || !marks.words.is_empty() || self.decal_buffers.marked {
            self.decal_buffers.write(
                device,
                queue,
                &self.decal_records,
                &self.decal_bins.cells,
                marks,
            );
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
    /// The full effects group also holds the mirror's tile mask.
    pub(crate) reflection_fx_caches: Vec<
        std::cell::RefCell<
            crate::gpu::bind_cache::SingleBindCache<(wgpu::TextureView, u32, wgpu::TextureView)>,
        >,
    >,
    pub(crate) reflection_fx_lean_caches:
        Vec<std::cell::RefCell<crate::gpu::bind_cache::SingleBindCache<(wgpu::TextureView, u32)>>>,
    /// Its cluster table and references, over the main view's light records.
    pub(crate) reflection_light_tables: Vec<wgpu::Buffer>,
    pub(crate) reflection_clusters: Vec<clusters::ClusterBuilder>,
    /// The tiles of a mirror its water reads (made on first use).
    pub(crate) tiles: std::sync::OnceLock<crate::water::MirrorTiles>,
    /// What the effects in a mirror read of it (made on first use).
    pub(crate) depth: std::sync::OnceLock<crate::water::MirrorDepth>,
    /// A second water surface asked for a planar reflection the renderer
    /// does not draw ([`RenderDesc::planar_reflections`] 1), and the log
    /// said so once.
    pub(crate) warned_planar: bool,
}

/// The strips' resources: their pipelines (one a look), shader, vertex buffer and sampler, hook caches, and the CPU and GPU trails.
pub(crate) struct StripState {
    pub(crate) ribbon_pipelines: [Sampled<wgpu::RenderPipeline>; 6],
    pub(crate) ribbon_pl: wgpu::PipelineLayout,
    pub(crate) strip_pl: Option<wgpu::PipelineLayout>,
    pub(crate) hook_modules: FxHashMap<usize, wgpu::ShaderModule>,
    /// Hooked strip pipelines keyed by `(points, look, samples, hook, shadow_filter_index)`.
    pub(crate) hook_pipelines:
        FxHashMap<(bool, ribbons::StripLook, u32, usize, usize), Deferred<wgpu::RenderPipeline>>,
    /// Their marks in the reactive target (post/reactive.rs), keyed by
    /// `(points, look, hook)`.
    pub(crate) reactive:
        crate::post::reactive::Pipelines<(bool, ribbons::StripLook, Option<usize>)>,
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
    /// Lazy CleanEdge (`OG_SPRITE_CLEAN_EDGE = true`) sprite variants: alpha,
    /// additive, untonemapped. Never compiled unless a sprite uses `TextureFilter::CleanEdge`.
    pub(crate) sprite_clean_edge_pipelines: [Sampled<wgpu::RenderPipeline>; 3],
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
    /// Cached per-view sprite effect bind groups (`light_map`, `sprite_fx_buffer`, `light_dir`).
    pub(crate) view_fx_cache: std::cell::RefCell<
        crate::gpu::bind_cache::BindCache<(wgpu::TextureView, wgpu::Buffer, wgpu::TextureView)>,
    >,
    pub(crate) sprite_fx_buffer: wgpu::Buffer,
    /// Last `SpriteFxFrame::light` words uploaded to `sprite_fx_buffer` at offset 16.
    pub(crate) last_sprite_fx: Option<[u32; 4]>,
    pub(crate) sprite_buffer: wgpu::Buffer,
    /// What `sprite_buffer` holds: a frame writes only the instances that
    /// changed (none for a 2D scene that stood still).
    pub(crate) sprite_upload: crate::gpu::buffers::RetainedUpload,
    /// Reusable CPU scratch buffers and sort-key permutation cache for 2D sprites.
    pub(crate) scratch: sprites::SpriteScratch,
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
    /// What wheels raise off dry ground.
    pub(crate) dust: crate::systems::dust::Dust,
    /// What falls from the trees that shed.
    pub(crate) leaf_fall: crate::systems::leaf_fall::Falling,
    pub(crate) fluid3d: OnDemand<fluid3d::Fluid3dRenderer>,
    pub(crate) terrain: OnDemand<terrain::TerrainRenderer>,
    /// The terrains' effect group (every frame binds it, whether or not it
    /// draws a terrain).
    pub(crate) terrain_fx: terrain::fx::TerrainFx,
    pub(crate) scatter: OnDemand<scatter::ScatterRenderer>,
    pub(crate) grass: OnDemand<blades::GrassRenderer>,
    pub(crate) mesh_snow: mesh_snow::MeshSnow,
    /// What covers the ground around the camera (cover/field.rs), which
    /// the terrain, the blades and the far canopy read.
    pub(crate) cover_field: crate::systems::cover::field::CoverField,
    /// [`crate::FrameStats::ground_made`] of the frame.
    pub(crate) ground_made: bool,
    pub(crate) metaballs: metaballs::MetaballRenderer,
    /// The vegetation's simulated wind field (`wind_field.rs`).
    pub(crate) wind_field: wind_field::WindFieldSim,
    /// The grass trample map (`trample.rs`).
    pub(crate) trample: trample::Trample,
    /// The GPU solver of visual fluids ([`VisualFluid`]), with `visual`.
    pub(crate) visual_fluids: Option<visual_fluid::VisualFluids>,
    pub(crate) surfaces: Option<surface::SurfacePipelines>,
    pub(crate) strands: Option<strands::StrandPipelines>,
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

/// Bounded device-scoped cache of compiled `ShaderModule`s keyed by exact
/// WGSL source (hash bucket + `Arc<str>` equality), surviving `reset_scene()`.
#[derive(Default)]
pub(crate) struct ShaderModuleCache {
    entries: FxHashMap<u64, Vec<(std::sync::Arc<str>, wgpu::ShaderModule)>>,
    order: std::collections::VecDeque<(u64, std::sync::Arc<str>)>,
}

impl ShaderModuleCache {
    const MAX_ENTRIES: usize = 512;

    pub(crate) fn get_or_create(
        &mut self,
        device: &wgpu::Device,
        label: &str,
        source: String,
    ) -> wgpu::ShaderModule {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut h);
        let hash = h.finish();
        if let Some(bucket) = self.entries.get(&hash)
            && let Some((_, module)) = bucket.iter().find(|(k, _)| k.as_ref() == source.as_str())
        {
            return module.clone();
        }
        let key: std::sync::Arc<str> = std::sync::Arc::from(source.as_str());
        let module = crate::shader(device, label, source);
        if self.order.len() >= Self::MAX_ENTRIES
            && let Some((old_hash, old_key)) = self.order.pop_front()
            && let Some(bucket) = self.entries.get_mut(&old_hash)
        {
            bucket.retain(|(k, _)| !std::sync::Arc::ptr_eq(k, &old_key) && k != &old_key);
            if bucket.is_empty() {
                self.entries.remove(&old_hash);
            }
        }
        self.entries
            .entry(hash)
            .or_default()
            .push((key.clone(), module.clone()));
        self.order.push_back((hash, key));
        module
    }
}

/// Device-scoped samplers, shared bind-group layouts, fallback textures, and
/// disk pipeline cache shared across passes.
pub(crate) struct SharedResources {
    /// The font atlases', the decal atlas's and the 2D lightmap's:
    /// trilinear, clamped, never anisotropic.
    pub(crate) trilinear_sampler: wgpu::Sampler,
    pub(crate) material_sampler: wgpu::Sampler,
    /// The anisotropy `material_sampler` filters with (the frame quality's,
    /// `RenderQuality::anisotropy`): another one makes it, and the
    /// materials' groups, again.
    pub(crate) material_anisotropy: u16,
    pub(crate) frame_layout: wgpu::BindGroupLayout,
    pub(crate) material_layout: wgpu::BindGroupLayout,
    /// The shadow pass's slot (group 0 of every caster's pipeline).
    pub(crate) shadow_bind_layout: wgpu::BindGroupLayout,
    pub(crate) fx_layout: wgpu::BindGroupLayout,
    /// `fx_layout` without the planar reflection, where it has it (two
    /// planar reflections, [`crate::Renderer::planar_slot`]): the lightmapped
    /// pipelines' group 2, whose lightmap pages would otherwise be a seventeenth
    /// texture (`Renderer::fx_lean_group`). `None` with one: `fx_layout`
    /// serves them.
    pub(crate) fx_lean_layout: Option<wgpu::BindGroupLayout>,
    pub(crate) palette_layout: wgpu::BindGroupLayout,
    pub(crate) default_white: wgpu::TextureView,
    pub(crate) default_normal: wgpu::TextureView,
    /// Shared 1x1 stand-in textures for deferred uploads: `[srgb, normal, linear]`.
    pub(crate) stand_ins: [Option<wgpu::TextureView>; 3],
    /// Compiled pipelines kept across runs (`pipeline_cache.rs`), when kept.
    pub(crate) pipeline_disk: Option<crate::pipeline_cache::DiskCache>,
    /// Bounded cache of compiled custom/physical shader modules across scenes.
    pub(crate) shader_modules: ShaderModuleCache,
}

/// Per-frame CPU/GPU timing and measurement state.
pub(crate) struct FrameTiming {
    /// Measures each graph pass's encoding (`set_clock`); measurement only.
    pub(crate) clock: Option<fn() -> f64>,
    /// The frame's milliseconds blocked on the display's swapchain so far,
    /// with a clock (`FrameStats::present_wait_us`).
    pub(crate) surface_wait_ms: std::cell::Cell<f64>,
    /// The last frame's passes in execution order, each with the start and
    /// length of its encoding (`pass_timings`).
    pub(crate) pass_ms: Vec<crate::PassTiming>,
    /// The last frame's CPU stages in order (`stage_timings`).
    pub(crate) stage_ms: Vec<crate::PassTiming>,
    /// Each pass's GPU time where the device has timestamp queries and a
    /// clock is set (`timing.rs`, `gpu_timings`).
    pub(crate) gpu_timer: Option<crate::timing::GpuTimer>,
}
