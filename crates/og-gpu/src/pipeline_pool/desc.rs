//! Self-owning render and compute pipeline descriptors (`Send + 'static`
//! natively, zero borrowed slices).
//!
//! Because every descriptor owns its shader modules, layouts, vertex buffer
//! definitions, colour targets, and override constants, `PipelinePool` can
//! compile it on a native worker thread or in the browser's asynchronous
//! constructors.

use std::borrow::Cow;
use std::hash::{Hash, Hasher};

/// Owned counterpart to [`wgpu::VertexBufferLayout`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OwnedVertexBufferLayout {
    pub array_stride: wgpu::BufferAddress,
    pub step_mode: wgpu::VertexStepMode,
    pub attributes: Vec<wgpu::VertexAttribute>,
}

impl From<wgpu::VertexBufferLayout<'_>> for OwnedVertexBufferLayout {
    fn from(layout: wgpu::VertexBufferLayout<'_>) -> Self {
        Self {
            array_stride: layout.array_stride,
            step_mode: layout.step_mode,
            attributes: layout.attributes.to_vec(),
        }
    }
}

impl OwnedVertexBufferLayout {
    pub fn as_wgpu(&self) -> wgpu::VertexBufferLayout<'_> {
        wgpu::VertexBufferLayout {
            array_stride: self.array_stride,
            step_mode: self.step_mode,
            attributes: &self.attributes,
        }
    }
}

/// Owned counterpart to [`wgpu::FragmentState`].
#[derive(Clone, Debug)]
pub struct OwnedFragmentState {
    pub module: wgpu::ShaderModule,
    pub entry_point: Cow<'static, str>,
    pub overrides: Vec<(Cow<'static, str>, f64)>,
    pub targets: Vec<Option<wgpu::ColorTargetState>>,
}

/// Owned, self-contained render pipeline descriptor.
#[derive(Clone, Debug)]
pub struct OwnedRenderPipelineDesc {
    pub label: Cow<'static, str>,
    pub layout: Option<wgpu::PipelineLayout>,
    pub vertex_module: wgpu::ShaderModule,
    pub vertex_entry: Cow<'static, str>,
    pub vertex_buffers: Vec<Option<OwnedVertexBufferLayout>>,
    pub vertex_overrides: Vec<(Cow<'static, str>, f64)>,
    pub primitive: wgpu::PrimitiveState,
    pub depth_stencil: Option<wgpu::DepthStencilState>,
    pub multisample: wgpu::MultisampleState,
    pub fragment: Option<OwnedFragmentState>,
    pub multiview_mask: Option<std::num::NonZeroU32>,
}

impl OwnedRenderPipelineDesc {
    /// Compiles this descriptor synchronously on `device` (counted via
    /// [`crate::traffic::create_render_pipeline`]).
    #[track_caller]
    pub fn compile_sync(&self, device: &wgpu::Device) -> wgpu::RenderPipeline {
        let cache = crate::pipeline_pool::cache::of(device);
        let buffers: Vec<Option<wgpu::VertexBufferLayout<'_>>> = self
            .vertex_buffers
            .iter()
            .map(|b| b.as_ref().map(OwnedVertexBufferLayout::as_wgpu))
            .collect();
        let v_overrides: Vec<(&str, f64)> = self
            .vertex_overrides
            .iter()
            .map(|(k, v)| (k.as_ref(), *v))
            .collect();
        let f_overrides: Vec<(&str, f64)> = self
            .fragment
            .as_ref()
            .map(|f| f.overrides.iter().map(|(k, v)| (k.as_ref(), *v)).collect())
            .unwrap_or_default();
        let fragment = self.fragment.as_ref().map(|f| wgpu::FragmentState {
            module: &f.module,
            entry_point: Some(f.entry_point.as_ref()),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &f_overrides,
                ..Default::default()
            },
            targets: &f.targets,
        });
        let desc = wgpu::RenderPipelineDescriptor {
            label: Some(self.label.as_ref()),
            layout: self.layout.as_ref(),
            vertex: wgpu::VertexState {
                module: &self.vertex_module,
                entry_point: Some(self.vertex_entry.as_ref()),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &v_overrides,
                    ..Default::default()
                },
                buffers: &buffers,
            },
            primitive: self.primitive,
            depth_stencil: self.depth_stencil.clone(),
            multisample: self.multisample,
            fragment,
            multiview_mask: self.multiview_mask,
            cache: cache.as_ref(),
        };
        crate::traffic::create_render_pipeline(device, &desc)
    }
}

/// Owned, self-contained compute pipeline descriptor.
#[derive(Clone, Debug)]
pub struct OwnedComputePipelineDesc {
    pub label: Cow<'static, str>,
    pub layout: Option<wgpu::PipelineLayout>,
    pub module: wgpu::ShaderModule,
    pub entry_point: Cow<'static, str>,
    pub overrides: Vec<(Cow<'static, str>, f64)>,
}

impl OwnedComputePipelineDesc {
    /// Compiles this descriptor synchronously on `device` (counted via
    /// [`crate::traffic::create_compute_pipeline`]).
    #[track_caller]
    pub fn compile_sync(&self, device: &wgpu::Device) -> wgpu::ComputePipeline {
        let cache = crate::pipeline_pool::cache::of(device);
        let overrides: Vec<(&str, f64)> = self
            .overrides
            .iter()
            .map(|(k, v)| (k.as_ref(), *v))
            .collect();
        let desc = wgpu::ComputePipelineDescriptor {
            label: Some(self.label.as_ref()),
            layout: self.layout.as_ref(),
            module: &self.module,
            entry_point: Some(self.entry_point.as_ref()),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &overrides,
                ..Default::default()
            },
            cache: cache.as_ref(),
        };
        crate::traffic::create_compute_pipeline(device, &desc)
    }
}

fn canonical_f64_bits(v: f64) -> u64 {
    if v == 0.0 {
        0.0f64.to_bits()
    } else {
        v.to_bits()
    }
}

fn overrides_sorted(overrides: &[(Cow<'static, str>, f64)]) -> bool {
    overrides.windows(2).all(|w| {
        w[0].0.as_ref() < w[1].0.as_ref()
            || (w[0].0.as_ref() == w[1].0.as_ref()
                && canonical_f64_bits(w[0].1) <= canonical_f64_bits(w[1].1))
    })
}

fn sorted_override_indices(overrides: &[(Cow<'static, str>, f64)]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..overrides.len()).collect();
    idx.sort_by(|&a, &b| {
        overrides[a]
            .0
            .as_ref()
            .cmp(overrides[b].0.as_ref())
            .then_with(|| {
                canonical_f64_bits(overrides[a].1).cmp(&canonical_f64_bits(overrides[b].1))
            })
    });
    idx
}

pub(crate) fn eq_overrides(a: &[(Cow<'static, str>, f64)], b: &[(Cow<'static, str>, f64)]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let eq_pair = |x: &(Cow<'static, str>, f64), y: &(Cow<'static, str>, f64)| {
        x.0.as_ref() == y.0.as_ref() && canonical_f64_bits(x.1) == canonical_f64_bits(y.1)
    };
    if a.len() <= 1 || (overrides_sorted(a) && overrides_sorted(b)) {
        return a.iter().zip(b.iter()).all(|(x, y)| eq_pair(x, y));
    }
    let ia = sorted_override_indices(a);
    let ib = sorted_override_indices(b);
    ia.into_iter().zip(ib).all(|(i, j)| eq_pair(&a[i], &b[j]))
}

pub(crate) fn hash_overrides<H: Hasher>(overrides: &[(Cow<'static, str>, f64)], state: &mut H) {
    overrides.len().hash(state);
    if overrides.len() <= 1 || overrides_sorted(overrides) {
        for (k, v) in overrides {
            k.as_ref().hash(state);
            canonical_f64_bits(*v).hash(state);
        }
        return;
    }
    for i in sorted_override_indices(overrides) {
        let (k, v) = &overrides[i];
        k.as_ref().hash(state);
        canonical_f64_bits(*v).hash(state);
    }
}

fn eq_fragment(a: &Option<OwnedFragmentState>, b: &Option<OwnedFragmentState>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => {
            a.module == b.module
                && a.entry_point == b.entry_point
                && a.targets == b.targets
                && eq_overrides(&a.overrides, &b.overrides)
        }
        (None, None) => true,
        _ => false,
    }
}

fn hash_fragment<H: Hasher>(frag: &Option<OwnedFragmentState>, state: &mut H) {
    match frag {
        Some(f) => {
            1u8.hash(state);
            f.module.hash(state);
            f.entry_point.hash(state);
            f.targets.hash(state);
            hash_overrides(&f.overrides, state);
        }
        None => 0u8.hash(state),
    }
}

/// Content-identity key for in-flight render pipeline deduplication (excludes `label`).
#[derive(Clone, Debug)]
pub(crate) struct RenderPipelineKey {
    pub device: wgpu::Device,
    pub desc: OwnedRenderPipelineDesc,
}

impl PartialEq for RenderPipelineKey {
    fn eq(&self, other: &Self) -> bool {
        let (a, b) = (&self.desc, &other.desc);
        self.device == other.device
            && a.layout == b.layout
            && a.vertex_module == b.vertex_module
            && a.vertex_entry == b.vertex_entry
            && a.vertex_buffers == b.vertex_buffers
            && a.primitive == b.primitive
            && a.depth_stencil == b.depth_stencil
            && a.multisample == b.multisample
            && a.multiview_mask == b.multiview_mask
            && eq_overrides(&a.vertex_overrides, &b.vertex_overrides)
            && eq_fragment(&a.fragment, &b.fragment)
    }
}

impl Eq for RenderPipelineKey {}

impl Hash for RenderPipelineKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let d = &self.desc;
        self.device.hash(state);
        d.layout.hash(state);
        d.vertex_module.hash(state);
        d.vertex_entry.hash(state);
        d.vertex_buffers.hash(state);
        d.primitive.hash(state);
        d.depth_stencil.hash(state);
        d.multisample.hash(state);
        d.multiview_mask.hash(state);
        hash_overrides(&d.vertex_overrides, state);
        hash_fragment(&d.fragment, state);
    }
}

/// Content-identity key for in-flight compute pipeline deduplication (excludes `label`).
#[derive(Clone, Debug)]
pub(crate) struct ComputePipelineKey {
    pub device: wgpu::Device,
    pub desc: OwnedComputePipelineDesc,
}

impl PartialEq for ComputePipelineKey {
    fn eq(&self, other: &Self) -> bool {
        let (a, b) = (&self.desc, &other.desc);
        self.device == other.device
            && a.layout == b.layout
            && a.module == b.module
            && a.entry_point == b.entry_point
            && eq_overrides(&a.overrides, &b.overrides)
    }
}

impl Eq for ComputePipelineKey {}

impl Hash for ComputePipelineKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let d = &self.desc;
        self.device.hash(state);
        d.layout.hash(state);
        d.module.hash(state);
        d.entry_point.hash(state);
        hash_overrides(&d.overrides, state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::hash_map::DefaultHasher;

    fn hash_of(o: &[(Cow<'static, str>, f64)]) -> u64 {
        let mut h = DefaultHasher::new();
        hash_overrides(o, &mut h);
        h.finish()
    }

    #[test]
    fn overrides_normalize_signed_zero_and_order() {
        let a = vec![(Cow::Borrowed("b"), -0.0), (Cow::Borrowed("a"), 2.0)];
        let b = vec![(Cow::Borrowed("a"), 2.0), (Cow::Borrowed("b"), 0.0)];
        let c = vec![(Cow::Borrowed("a"), 3.0), (Cow::Borrowed("b"), 0.0)];
        assert!(eq_overrides(&a, &b));
        assert_eq!(hash_of(&a), hash_of(&b));
        assert!(!eq_overrides(&a, &c));
        assert_ne!(hash_of(&a), hash_of(&c));
    }
}
