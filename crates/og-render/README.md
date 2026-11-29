# og-render

wgpu/WGSL renderer for native Metal, Vulkan and DX12 and browser WebGPU.
It consumes `RenderScene`, not ECS state; extraction belongs to `og-runtime`.
wgpu and naga come from the workspace's pinned wgpu-flash fork.

- [`src/renderer/`](src/renderer/): frame scheduling and renderer orchestration.
- [`src/gpu/`](src/gpu/): device/capabilities, buffers, targets and shared frames.
- [`src/shader/`](src/shader/), [`shaders/`](shaders/): shader assembly and WGSL.
- [`src/shading/`](src/shading/): materials, lights, shadows and reflections.
- [`src/media/`](src/media/): sky, fog, clouds and weather.
- [`src/visibility/`](src/visibility/), [`src/mesh/`](src/mesh/): culling and geometry.
- [`src/sprites/`](src/sprites/): 2D drawing; retained UI comes from `og-ui-next`.
- [`src/lib.rs`](src/lib.rs): public types and resource API.

Backend tiers expose capabilities, not different game APIs. Quality settings
belong to the game. Rendering never feeds back into deterministic simulation.
Native shared-image, accessibility and cursor transport contracts are in
[design](../../docs/design.md#26-renderer); GPU review and references are in
[CI](../../docs/ci.md#the-gpu-host). Missing GPU frames are unchecked, never passes.
