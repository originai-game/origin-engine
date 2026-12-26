//! GPU mesh records, vertex buffer layouts and tangent generation.

use super::allocator::SlabId;
use super::{compact, foliage};
use compact::{oct_encode, snorm16};
use glam::Vec3;
use og_core::half::f32_to_f16;
use og_render_data::meshlet::MeshFoliage;
use og_render_data::{MeshData, Vertex};
use std::borrow::Cow;

pub(crate) const VERTEX_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4, 15 => Float32x4],
};

/// One attribute of [`Vertex`] at its offset in the shared vertex buffer.
const fn vertex_attribute(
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

/// The water's mesh surfaces (`water_surface.wgsl` `vs_mesh`): position, normal, uv.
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

/// A vertex as the scattered copies read it (`scatter_common.wgsl`
/// `ScatterVertexIn`), in half of [`Vertex`]. A plant is mostly triangles
/// smaller than a pixel, so its passes wait on this fetch: they never read
/// a tangent, and in [`Vertex`] the colour lies past the first 32 bytes,
/// which doubled what each vertex loads.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct ScatterVertex {
    position: [f32; 3],
    /// Octahedral.
    normal: [i16; 2],
    uv: [f32; 2],
    /// Half floats: a vertex colour may pass 1.
    color: [u16; 4],
}

impl From<&Vertex> for ScatterVertex {
    fn from(v: &Vertex) -> Self {
        let normal = oct_encode(Vec3::from(v.normal).normalize_or(Vec3::Y));
        ScatterVertex {
            position: v.position,
            normal: normal.to_array().map(snorm16),
            uv: v.uv,
            color: v.color.map(f32_to_f16),
        }
    }
}

pub(crate) const SCATTER_VERTEX_LAYOUT: wgpu::VertexBufferLayout<'static> =
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<ScatterVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm16x2, 2 => Float32x2, 3 => Float16x4],
    };

/// Returns `mesh`'s vertices with tangents populated, borrowing in place when
/// tangents are already present.
pub(crate) fn vertices_with_tangents(mesh: &MeshData) -> Cow<'_, [Vertex]> {
    if mesh.lacks_tangents() {
        let mut owned = mesh.clone();
        owned.generate_tangents();
        Cow::Owned(owned.vertices)
    } else {
        Cow::Borrowed(&mesh.vertices)
    }
}

pub(crate) struct GpuMesh {
    /// The f32 vertices ([`Vertex`]); a placeholder while `full` is false.
    pub(crate) vertices: wgpu::Buffer,
    /// Tightly-packed `[f32; 3]` position stream (12 B/vertex) for lean shadow
    /// and occluder depth passes; placeholder when compact, pooled, or simulated.
    pub(crate) positions: wgpu::Buffer,
    /// Offset and length in a shared position stream. Clustered meshes pool
    /// full vertices only.
    pub(crate) pooled_positions: Option<(u64, u64)>,
    /// Where in `vertices` the mesh is, `(byte_offset, bytes)`, when `vertices`
    /// is a shared pool (clustered or slabbed geometry). `None`: dedicated buffer.
    pub(crate) pooled: Option<(u64, u64)>,
    /// Where in `indices` the mesh is, `(byte_offset, bytes)`, when `indices`
    /// is a shared slab. `None`: dedicated buffer.
    pub(crate) pooled_indices: Option<(u64, u64)>,
    /// Live [`GeometrySlab`] holding vertices, positions, and indices together
    /// (enables multi-draw indirect via `first_index` + `base_vertex`).
    pub(crate) slab: Option<SlabId>,
    /// Whether `vertices` holds the mesh: false for a compact or deferred mesh
    /// no pipeline that reads [`Vertex`] has drawn yet.
    pub(crate) full: bool,
    /// Whether `positions` holds the tightly-packed 12 B/vertex stream (false
    /// for compact, deferred, or meshlet-pooled meshes until requested).
    pub(crate) has_positions: bool,
    /// The compact vertices ([`og_render_data::VertexEncoding::Compact`], `compact.rs`)
    /// and how to undo their positions' quantisation.
    pub(crate) compact: Option<(wgpu::Buffer, compact::Dequant)>,
    /// The vertices the scattered copies draw ([`ScatterVertex`]), once a
    /// scatter has the mesh. One that only scatters have holds no others
    /// ([`Self::only_scattered`]).
    pub(crate) scattered: Option<Scattered>,
    pub(crate) indices: wgpu::Buffer,
    pub(crate) index_count: u32,
    /// The scene's revision of the mesh this holds (`RenderScene::set_mesh`).
    pub(crate) revision: u64,
    /// Local-space bounds as `(center, half extent)`.
    pub(crate) bounds: Option<(Vec3, Vec3)>,
    pub(crate) foliage: Option<FoliageMesh>,
    /// Whether this mesh is backed by a GPU simulation surface (`SceneCache::surfaces`).
    pub(crate) simulated: bool,
}

/// Attachment bounds cached by the scene's immutable foliage allocation.
pub(crate) struct FoliageMesh {
    pub(crate) source: std::sync::Arc<MeshFoliage>,
    /// Only seasonal impostor cards need the original mesh's mean colour.
    pub(crate) card_mean: std::sync::OnceLock<Vec3>,
    pub(crate) rest: Option<(Vec3, Vec3)>,
    pub(crate) deformation: foliage::FoliageBounds,
    /// The same of its leaves' anchors, which the year draws a leaf in to.
    pub(crate) anchors: (Option<(Vec3, Vec3)>, foliage::FoliageBounds),
}

/// What the scattered copies of a mesh draw it from: the vertices its
/// indices use, without those only its coarser clusters do.
pub(crate) struct Scattered {
    /// As [`ScatterVertex`].
    pub(crate) vertices: wgpu::Buffer,
    /// Their branch pivots and leaf anchors ([`FOLIAGE_LAYOUT`]), then from
    /// this byte their attachments' seeds, and the foliage they are of.
    pub(crate) foliage: Option<(wgpu::Buffer, u64, std::sync::Arc<MeshFoliage>)>,
}

impl Scattered {
    pub(crate) fn bytes(&self) -> u64 {
        self.vertices.size() + self.foliage.as_ref().map_or(0, |(b, ..)| b.size())
    }
}

/// A foliage mesh's vertex stream ([`Scattered::foliage`]): per vertex
/// its branch pivot and stiffness (location 9) and its leaf anchor and
/// flutter (location 10), `scatter_common.wgsl` `ScatterFoliage`.
pub(crate) const FOLIAGE_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<foliage::FoliageVertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![9 => Float32x4, 10 => Float32x4],
};

impl GpuMesh {
    /// Whether nothing but scatters has drawn the mesh, which read neither
    /// its f32 vertices nor its clusters.
    pub(crate) fn only_scattered(&self) -> bool {
        self.scattered.is_some() && !self.full
    }

    /// What a draw binds: the compact vertices for a compact draw, else f32.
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
            _ => {
                debug_assert!(self.has_positions, "mesh positions stream was not uploaded");
                match self.pooled_positions {
                    Some((at, bytes)) => self.positions.slice(at..at + bytes),
                    None => self.positions.slice(..),
                }
            }
        }
    }

    /// Index buffer slice for standard (non-MDI) draws.
    pub(crate) fn index_slice(&self) -> wgpu::BufferSlice<'_> {
        match self.pooled_indices {
            Some((at, bytes)) => self.indices.slice(at..at + bytes),
            None => self.indices.slice(..),
        }
    }

    /// `(slab, first_index, base_vertex)` when this mesh is fully resident in
    /// one [`GeometrySlab`] and eligible for coalesced `multi_draw_indexed_indirect`.
    pub(crate) fn mdi_slot(&self) -> Option<(SlabId, u32, i32)> {
        let slab = self.slab?;
        let (v_at, _) = self.pooled?;
        let (i_at, _) = self.pooled_indices?;
        if !self.full || !self.has_positions || self.index_count == 0 || self.simulated {
            return None;
        }
        Some((slab, (i_at / 4) as u32, (v_at / 64) as i32))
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
