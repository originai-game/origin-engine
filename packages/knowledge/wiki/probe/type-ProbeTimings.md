<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ProbeTimings"></a>

### `ProbeTimings` (struct)

The fixed timings head of state().

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `step` | `number` | `0` | — | `ms` | — | Time the last tick took. |
| `render` | `number` | `0` | — | `ms` | — | Time the last frame's render took; 0 without a renderer. |
| `frameMs` | `number` | `0` | — | `ms` | — | step + render. |
| `systems` | `readonly ProbeTiming[]` | `[]` | — | — | — | The last tick's systems in run order, each with its milliseconds. |
| `passes` | `readonly ProbeTiming[]` | `[]` | — | — | — | The last rendered frame's render passes in the render graph's order, each with its milliseconds of CPU encoding (empty without a renderer). |
| `gpuPasses` | `readonly ProbeTiming[]` | `[]` | — | — | — | The render passes of the newest frame the GPU timed (a frame or two behind `passes`), each with its milliseconds alone on the GPU (no other pass in flight: waits and overlap excluded); a pass it could not time is left out; empty without timestamp queries (RenderCapabilities.gpuTimestamps). |
| `triangles` | `number` | `0` | — | — | — | Triangles the last frame's main pass drew (after culling and level of detail); 0 without a renderer. Read from the GPU when asked: natively the frame's own; on the web the call asks for the next frame's, which a later call reports (the GPU-culled part is missing before). |

```rust
/// The fixed timings head of state().
pub struct ProbeTimings {
    /// Time the last tick took.
    #[og::unit(ms)]
    pub step: f32,
    /// Time the last frame's render took; 0 without a renderer.
    #[og::unit(ms)]
    pub render: f32,
    /// step + render.
    #[og::unit(ms)]
    pub frameMs: f32,
    /// The last tick's systems in run order, each with its milliseconds.
    pub systems: List<ProbeTiming>,
    /// The last rendered frame's render passes in the render graph's order, each with its milliseconds of CPU encoding (empty without a renderer).
    pub passes: List<ProbeTiming>,
    /// The render passes of the newest frame the GPU timed (a frame or two behind `passes`), each with its milliseconds alone on the GPU (no other pass in flight: waits and overlap excluded); a pass it could not time is left out; empty without timestamp queries (RenderCapabilities.gpuTimestamps).
    pub gpuPasses: List<ProbeTiming>,
    /// Triangles the last frame's main pass drew (after culling and level of detail); 0 without a renderer. Read from the GPU when asked: natively the frame's own; on the web the call asks for the next frame's, which a later call reports (the GPU-culled part is missing before).
    pub triangles: u32,
}
```

<sub>Module `probe` line 106</sub>
