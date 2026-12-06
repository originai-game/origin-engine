//! Self-owning render and compute pipeline descriptors (`Send + 'static`
//! natively, zero borrowed slices).
//!
//! Because every descriptor owns its shader modules, layouts, vertex buffer
//! definitions, colour targets, and override constants, `PipelinePool` can
//! compile it directly once on a native worker thread or pass it directly once
//! to WebGPU's `createRenderPipelineAsync` / `createComputePipelineAsync`
//! without double-executing closures or creating dummy stand-in pipelines.

use std::borrow::Cow;

/// Owned counterpart to [`wgpu::VertexBufferLayout`].
#[derive(Clone, Debug)]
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

    /// Starts asynchronous browser pipeline compilation directly once (no
    /// stand-ins, no double closure invocation).
    #[cfg(target_arch = "wasm32")]
    pub fn start_async(
        &self,
        device: &wgpu::Device,
    ) -> impl std::future::Future<Output = Result<wgpu::RenderPipeline, wgpu::Error>> + 'static
    {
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
            cache: None,
        };
        #[allow(clippy::disallowed_methods)]
        device.create_render_pipeline_async(&desc)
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

    /// Starts asynchronous browser compute pipeline compilation directly once.
    #[cfg(target_arch = "wasm32")]
    pub fn start_async(
        &self,
        device: &wgpu::Device,
    ) -> impl std::future::Future<Output = Result<wgpu::ComputePipeline, wgpu::Error>> + 'static
    {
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
            cache: None,
        };
        #[allow(clippy::disallowed_methods)]
        device.create_compute_pipeline_async(&desc)
    }
}
