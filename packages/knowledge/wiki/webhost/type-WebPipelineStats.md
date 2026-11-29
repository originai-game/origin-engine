<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`webhost`](../webhost.md) · [index](../index.md)

<a id="type-WebPipelineStats"></a>

### `WebPipelineStats` (struct)

Pipelines compiled by the web renderer's cache.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `requested` | `number` | `0` | — | — | — | Requests submitted asynchronously. |
| `settled` | `number` | `0` | — | — | — | Asynchronous requests completed or refused. |
| `sync` | `number` | `0` | — | — | — | Pipelines made synchronously at entry creation. |
| `waited` | `number` | `0` | — | — | — | Asynchronous requests completed synchronously at a waiting use. |
| `asks` | `number` | `0` | — | — | — | Cache entries requesting asynchronous compilation. |

```rust
/// Pipelines compiled by the web renderer's cache.
pub struct WebPipelineStats {
    /// Requests submitted asynchronously.
    pub requested: u32,
    /// Asynchronous requests completed or refused.
    pub settled: u32,
    /// Pipelines made synchronously at entry creation.
    pub sync: u32,
    /// Asynchronous requests completed synchronously at a waiting use.
    pub waited: u32,
    /// Cache entries requesting asynchronous compilation.
    pub asks: u32,
}
```

<sub>Module `webhost` line 24</sub>
