//! Baked lighting in the lit shaders: lightmaps on
//! static meshes, and the baked regions of the irradiance field for
//! everything else (field.rs).
//!
//! `og bake lightmaps` (og-bake) traces the light arriving from the scene
//! (bounced off its static models, from the sky, from emissive surfaces;
//! never a light's direct term, which the renderer draws every frame with
//! its shadows) into lightmap pages and L1 spherical-harmonic probe grids.
//! The host hands them over in [`crate::RenderScene::baked`]:
//!
//! - [`LightmapPages`]: per page two RGBA16F array layers, irradiance over
//!   π, linear, the convention of the environment's irradiance cube, so
//!   the shader swaps one for the other, and the direction that light
//!   arrives from, which weighs it along the shading normal so a normal
//!   map keeps its relief in baked light (lightmap_pages.wgsl). Every
//!   baked scene brings its own pages:
//!   [`BakedLighting::meshes`] names each lightmapped mesh with the pages
//!   of the scene it was baked in and its per-vertex lightmap uvs (a second
//!   vertex stream at location 9), and each set of pages is one texture
//!   array with its own group, bound at group 3 for the batches of its
//!   meshes, so any number of scenes loaded together draw their bakes. A
//!   lightmapped mesh is drawn in every kind of lit batch ([`Family`]):
//!   the standard module's `vs_lightmap`/`fs_lightmap` (lightmap.wgsl;
//!   `vs_lightmap_compact` for compact vertices, pbr_array.wgsl's
//!   `fs_lightmap_array` for array maps, a material shader's module the
//!   same entry points with its hooks) and the physical module's
//!   `vs_physical_lightmap`/`fs_physical_lightmap`
//!   (lightmap_physical.wgsl).
//! - [`ProbeVolume`]s: a box of baked probes each, drawn as a region of
//!   the irradiance field (field.rs) for every lit fragment without a
//!   lightmap.
//!
//! The data is renderer state that outlives frames: a render snapshot's
//! restore (`Renderer::restore_state`) keeps it, as it keeps every upload.

use glam::Vec3;
pub use og_render_data::lightmap::*;
use std::collections::HashMap;
use std::sync::Arc;

/// Lightmap pages: `width × height` texels each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LightmapPages {
    pub width: u32,
    pub height: u32,
    pub pages: Vec<LightmapPage>,
}

/// One lightmap page, row by row from the top.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LightmapPage {
    /// Linear irradiance over π (alpha unused).
    pub irradiance: Vec<[f32; 4]>,
    /// The direction that light arrives from: the mean of its directions
    /// weighted by the luminance each brings (world space, xyz; length 1
    /// when it all comes from one direction, 0 when from the whole
    /// hemisphere evenly; alpha unused).
    pub direction: Vec<[f32; 4]>,
}

/// A lightmapped mesh's lightmap coordinates: per vertex its uv on the
/// page (0..1, v down) and the page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LightmapUvs {
    pub uvs: Vec<[f32; 3]>,
}

/// A box of baked probes, axis-aligned in world space: `counts` along x,
/// y and z (x fastest, 2 to 64 each, on the box's faces), each probe the
/// irradiance over π of red, green and blue as `[c1.x, c1.y, c1.z, c0]`
/// (`c0 + c1 · n`). Drawn as a region of the irradiance field, resampled
/// onto its grid (field.rs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProbeVolume {
    pub min: Vec3,
    pub max: Vec3,
    pub counts: [u32; 3],
    pub probes: Arc<Vec<[[f32; 4]; 3]>>,
}

/// A lightmapped mesh: the pages of the scene it was baked in and its
/// lightmap uvs on them (one per vertex of the mesh).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BakedMesh {
    pub pages: Arc<LightmapPages>,
    pub uvs: Arc<LightmapUvs>,
}

/// The baked lighting a scene draws with ([`crate::RenderScene::baked`]):
/// every loaded scene's bake at once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BakedLighting {
    /// Lightmapped meshes, by mesh index ([`crate::MeshHandle::index`]),
    /// each with its scene's pages (meshes of one scene share the Arc: one
    /// texture array and group per distinct Arc).
    pub meshes: HashMap<usize, BakedMesh>,
    /// Every scene's baked regions; the first [`crate::IRRADIANCE_REGIONS`]
    /// are drawn.
    pub volumes: Vec<ProbeVolume>,
}

pub(crate) use og_core::half::f32_to_f16 as f16_bits;

/// The GPU side of [`BakedLighting`].
pub(crate) struct Lightmaps {
    layout: wgpu::BindGroupLayout,
    /// The frame group's layout, every lightmapped pipeline's group 0.
    frame_layout: wgpu::BindGroupLayout,
    /// The pipeline layouts: frame, a family's material and effect groups,
    /// the pages (by the family's [`Groups`]).
    pipeline_layouts: HashMap<Groups, wgpu::PipelineLayout>,
    sampler: wgpu::Sampler,
    /// Each set of pages a lightmapped mesh names, by its Arc (held, so the
    /// address is not reused while it keys the group), and its group.
    pages: HashMap<usize, (Arc<LightmapPages>, wgpu::BindGroup)>,
    /// Per lightmapped mesh index: its uvs and pages (by Arc) and the uvs'
    /// buffer.
    uvs: HashMap<usize, MeshUvs>,
    /// The lit pipelines of lightmapped batches: their family and (side,
    /// blended, effects), compiled asynchronously via [`Variants`] / [`Deferred`].
    pipelines: HashMap<
        (Family, LitKey),
        crate::pipeline_features::Variants<crate::deferred::Deferred<wgpu::RenderPipeline>>,
    >,
    /// Monotonic revision bumped whenever `uvs` or `pages` changes.
    revision: u64,
}

/// A lightmapped mesh on the GPU.
struct MeshUvs {
    /// Held as the pages are.
    uvs: Arc<LightmapUvs>,
    pages: usize,
    buffer: wgpu::Buffer,
}

/// The identity of an Arc's contents.
fn key<T>(a: &Arc<T>) -> usize {
    Arc::as_ptr(a) as usize
}

/// A lightmapped pipeline's (side, blended, effects).
pub(crate) type LitKey = (crate::Faces, bool, bool);

/// The lit pipeline family a lightmapped batch draws with: each the lit
/// shading of its kind of batch with the lightmap's vertex stream and
/// pages (the entry points of lightmap.wgsl, pbr_array.wgsl and
/// lightmap_physical.wgsl), so a static mesh draws its bake whatever its
/// material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Family {
    /// The standard lit module (a lean batch from its full vertices too).
    Standard,
    /// A lean batch from its compact vertices (compact.rs).
    Compact,
    /// An array-map material (material.rs `ArrayMaps`).
    Array,
    /// A physical material (physical.rs).
    Physical,
    /// A material shader's standard module, by its index.
    Shader(usize),
    /// A material shader's physical module.
    PhysicalShader(usize),
}

/// The bind group layouts a family's pipelines take at groups 1 and 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Groups {
    Standard,
    Array,
    Physical,
}

impl Family {
    fn groups(self) -> Groups {
        match self {
            Family::Standard | Family::Compact | Family::Shader(_) => Groups::Standard,
            Family::Array => Groups::Array,
            Family::Physical | Family::PhysicalShader(_) => Groups::Physical,
        }
    }

    /// Its vertex and fragment entry points.
    fn entries(self) -> (&'static str, &'static str) {
        match self {
            Family::Standard | Family::Shader(_) => ("vs_lightmap", "fs_lightmap"),
            Family::Compact => ("vs_lightmap_compact", "fs_lightmap"),
            Family::Array => ("vs_lightmap", "fs_lightmap_array"),
            Family::Physical | Family::PhysicalShader(_) => {
                ("vs_physical_lightmap", "fs_physical_lightmap")
            }
        }
    }
}

/// The lightmap uvs' vertex stream.
const LIGHTMAP_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: 12,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![9 => Float32x3],
};

impl Lightmaps {
    pub fn new(device: &wgpu::Device, frame_layout: &wgpu::BindGroupLayout) -> Lightmaps {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lightmap"),
            entries: &[
                crate::texture_entry(4, true, wgpu::TextureViewDimension::D2Array),
                crate::sampler_entry(5, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("lightmap"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Lightmaps {
            layout,
            frame_layout: frame_layout.clone(),
            pipeline_layouts: HashMap::new(),
            sampler,
            pages: HashMap::new(),
            uvs: HashMap::new(),
            pipelines: HashMap::new(),
            revision: 0,
        }
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    fn page_group(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        pages: &LightmapPages,
    ) -> wgpu::BindGroup {
        // Per page its irradiance, then its direction (lightmap_pages.wgsl
        // `lightmap_texel`).
        let layers = 2 * pages.pages.len().max(1) as u32;
        let (w, h) = (pages.width.max(1), pages.height.max(1));
        let texels = (w * h) as usize;
        let mut data: Vec<u16> = Vec::with_capacity(texels * 4 * layers as usize);
        for l in 0..layers as usize {
            let page = pages.pages.get(l / 2);
            let layer = page.map(|p| {
                if l % 2 == 0 {
                    &p.irradiance
                } else {
                    &p.direction
                }
            });
            match layer {
                Some(t) if t.len() >= texels => {
                    data.extend(t[..texels].iter().flat_map(|t| t.map(f16_bits)));
                }
                _ => data.extend(std::iter::repeat_n(0u16, texels * 4)),
            }
        }
        let texture = wgpu::util::DeviceExt::create_texture_with_data(
            device,
            queue,
            &wgpu::TextureDescriptor {
                label: Some("lightmap pages"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: layers,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                // Bound as an array however many layers it has (WebGPU compatibility mode infers `2d` for one).
                texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&data),
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("lightmap pages"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        crate::volumetric::bind_at(
            device,
            "lightmap",
            layout,
            &[
                (4, wgpu::BindingResource::TextureView(&view)),
                (5, wgpu::BindingResource::Sampler(sampler)),
            ],
        )
    }

    /// Uploads what changed in `baked` since the last frame: the pages of
    /// every scene a lightmapped mesh names (each set once), the meshes'
    /// uvs; what no mesh names any more is let go.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, baked: &BakedLighting) {
        let before_uvs = self.uvs.len();
        self.uvs.retain(|mesh, m| {
            baked
                .meshes
                .get(mesh)
                .is_some_and(|b| Arc::ptr_eq(&b.uvs, &m.uvs) && key(&b.pages) == m.pages)
        });
        let mut changed = self.uvs.len() != before_uvs;
        let named: std::collections::HashSet<usize> =
            baked.meshes.values().map(|b| key(&b.pages)).collect();
        let before_pages = self.pages.len();
        self.pages.retain(|k, _| named.contains(k));
        changed |= self.pages.len() != before_pages;
        for (&mesh, b) in &baked.meshes {
            let pages = key(&b.pages);
            if !self.pages.contains_key(&pages) {
                let group = Self::page_group(device, queue, &self.layout, &self.sampler, &b.pages);
                self.pages.insert(pages, (b.pages.clone(), group));
                changed = true;
            }
            if self.uvs.contains_key(&mesh) {
                continue;
            }
            let buffer = crate::buffer_init(
                device,
                queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("lightmap uvs"),
                    contents: bytemuck::cast_slice(if b.uvs.uvs.is_empty() {
                        &[[0.0f32; 3]]
                    } else {
                        &b.uvs.uvs[..]
                    }),
                    usage: wgpu::BufferUsages::VERTEX,
                },
            );
            let uvs = b.uvs.clone();
            self.uvs.insert(mesh, MeshUvs { uvs, pages, buffer });
            changed = true;
        }
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// The lightmap uv stream of a mesh drawn with its lightmap.
    pub fn uvs(&self, mesh: usize) -> Option<&wgpu::Buffer> {
        self.uvs.get(&mesh).map(|m| &m.buffer)
    }

    /// The group of a lightmapped mesh's pages, and their identity (a pass
    /// binds it again only when the next batch's pages differ).
    pub fn group(&self, mesh: usize) -> Option<(usize, &wgpu::BindGroup)> {
        let m = self.uvs.get(&mesh)?;
        Some((m.pages, &self.pages.get(&m.pages)?.1))
    }

    /// Forgets the lit pipelines: the renderer's samples per pixel changed
    /// (each is made again by its next [`Self::ensure_pipeline`]).
    pub fn forget_pipelines(&mut self) {
        self.pipelines.clear();
    }

    pub fn settle(&mut self) {
        for v in self.pipelines.values_mut() {
            v.settle();
        }
    }

    pub fn compiling(&self, features: crate::pipeline_features::Features) -> bool {
        self.pipelines.values().any(|v| v.compiling(features))
    }

    pub fn warm_full(&self, features: crate::pipeline_features::Features) -> bool {
        use crate::deferred::Warm;
        self.pipelines.values().any(|v| v.full_for(features).warm())
    }

    /// Schedules the lightmapped pipeline of `family` for `key` from `module`
    /// (the family's lit module) asynchronously via [`Variants`] / [`Deferred`],
    /// its groups 1 and 2 laid out as `material` and `fx`.
    #[allow(clippy::too_many_arguments)]
    pub fn ensure_pipeline(
        &mut self,
        device: &wgpu::Device,
        family: Family,
        [material, fx]: [&wgpu::BindGroupLayout; 2],
        module: &wgpu::ShaderModule,
        declared: crate::pipeline_features::Features,
        key: LitKey,
        samples: u32,
        features: crate::pipeline_features::Features,
    ) {
        if self.pipelines.contains_key(&(family, key)) {
            return;
        }
        let layout = self
            .pipeline_layouts
            .entry(family.groups())
            .or_insert_with(|| {
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("lit (lightmapped)"),
                    bind_group_layouts: &[
                        Some(&self.frame_layout),
                        Some(material),
                        Some(fx),
                        Some(&self.layout),
                    ],
                    immediate_size: 0,
                })
            })
            .clone();
        let (faces, blend, effects) = key;
        let declared = declared.lit() & !crate::pipeline_features::Features::EFFECTS;
        let device = device.clone();
        let module = module.clone();
        let v = crate::pipeline_features::Variants::new(declared, move |f| {
            let device = device.clone();
            let layout = layout.clone();
            let module = module.clone();
            crate::deferred::Deferred::anywhere(move || {
                let mut constants = f.constants(declared);
                constants.push(("EFFECTS", effects as u32 as f64));
                let vertices = if family == Family::Compact {
                    crate::compact::LEAN_LAYOUT
                } else {
                    crate::VERTEX_LAYOUT
                };
                let buffers = [
                    Some(vertices),
                    Some(crate::INSTANCE_LAYOUT),
                    Some(LIGHTMAP_LAYOUT),
                ];
                let (vs, fs) = family.entries();
                crate::hdr_pipeline_facing(
                    &device,
                    &constants,
                    faces.front(),
                    crate::HdrPipeline {
                        alpha_to_coverage: false,
                        label: "lit lightmapped",
                        layout: &layout,
                        module: &module,
                        vs,
                        fs,
                        buffers: &buffers,
                        cull: faces.cull(),
                        depth_write: !blend,
                        // As the unbaked lit pipelines: an opaque surface passes at
                        // the depth the prepass wrote for it (a one-sample frame
                        // shares that depth, post/plan.rs `shares_prepass_depth`).
                        depth_compare: if blend {
                            wgpu::CompareFunction::Greater
                        } else {
                            crate::LIT_DEPTH_COMPARE
                        },
                        blend: blend.then_some(wgpu::BlendState::ALPHA_BLENDING),
                        samples,
                    },
                )
            })
        });
        v.start(features);
        self.pipelines.insert((family, key), v);
    }

    pub fn pipeline(
        &self,
        family: Family,
        key: LitKey,
        features: crate::pipeline_features::Features,
    ) -> Option<&wgpu::RenderPipeline> {
        self.pipelines
            .get(&(family, key))
            .and_then(|v| v.get(features))
    }

    /// The pages' group layout (group 3 of every lightmapped pipeline).
    pub fn pages_layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    /// Owned descriptor for the order-independent variant (oit.rs) of
    /// `family`'s blended pipeline for `faces`.
    #[allow(clippy::too_many_arguments)]
    pub fn oit_pipeline_desc(
        family: Family,
        layout: &wgpu::PipelineLayout,
        module: &wgpu::ShaderModule,
        faces: crate::Faces,
        samples: u32,
        mode: crate::oit::Oit,
        // The features left out (pipeline_features.rs).
        off: &[(&'static str, f64)],
    ) -> crate::deferred::OwnedRenderPipelineDesc {
        let constants = off;
        let vertices = if family == Family::Compact {
            crate::compact::LEAN_LAYOUT
        } else {
            crate::VERTEX_LAYOUT
        };
        let buffers = [
            Some(vertices),
            Some(crate::INSTANCE_LAYOUT),
            Some(LIGHTMAP_LAYOUT),
        ];
        let (vs, fs) = family.entries();
        crate::oit::pipeline_desc(
            constants,
            faces.front(),
            crate::HdrPipeline {
                alpha_to_coverage: false,
                label: "lit lightmapped",
                layout,
                module,
                vs,
                fs,
                buffers: &buffers,
                cull: faces.cull(),
                depth_write: false,
                depth_compare: wgpu::CompareFunction::Greater,
                blend: None,
                samples,
            },
            mode,
        )
    }
}
