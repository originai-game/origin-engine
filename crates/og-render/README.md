# og-render

The wgpu/WGSL renderer for Vulkan, Metal, DX12 and WebGPU, on the wgpu-flash
fork. It draws a `RenderScene` that `og-runtime` extracts; it never reads or
writes ECS state. [`src/renderer/`](src/renderer/) schedules frames,
[`shaders/`](shaders/) holds WGSL. See
[design](../../docs/design.md#26-renderer) and GPU review in
[CI](../../docs/ci.md#the-gpu-host).
