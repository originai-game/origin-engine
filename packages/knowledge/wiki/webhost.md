<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `webhost` module

Typed reports carried by the web host's OGWire extras, outside the game bindings.

- **TypeScript**: functions are none at module level (its members live on the types below); components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Index**: [every module](index.md).

```rust
//! Typed reports carried by the web host's OGWire extras, outside the game bindings.
#![og::module(webhost)]
  // declarations follow, each on its own page
```

<sub>Module `webhost` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`WebGpuReport`](webhost/type-WebGpuReport.md) | struct |  | The renderer's WebGPU device, before the browser adds adapter identity. |
| [`HostDevRefresh`](webhost/type-HostDevRefresh.md) | struct |  | A live edit's measured work; failures use Result's reason. |
| [`WebPipelineStats`](webhost/type-WebPipelineStats.md) | struct |  | Pipelines compiled by the web renderer's cache. |
| [`WebPipelineCompile`](webhost/type-WebPipelineCompile.md) | struct |  | One asynchronous pipeline request and its completion, if settled. |
| [`WebLaneCount`](webhost/type-WebLaneCount.md) | struct |  | Work split over lanes at one named site. |
| [`WebLanesReport`](webhost/type-WebLanesReport.md) | struct |  | The lanes available to this module and the work they have performed. |
| [`WebPanicReport`](webhost/type-WebPanicReport.md) | struct |  | The first Rust panic recorded before a wasm trap. |
| [`HostAudioStats`](webhost/type-HostAudioStats.md) | struct |  | Counters from a host audio sink and decode bank. |
| [`WebPreparedTextures`](webhost/type-WebPreparedTextures.md) | struct |  | The boot's texture cache fill; ask again while pending is nonzero. |
