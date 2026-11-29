<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ProbeHeap"></a>

### `ProbeHeap` (struct)

The engine's allocator, counted (both hosts install a counting global allocator).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `live` | `number` | `0` | — | `bytes` | — | Bytes allocated and not freed. |
| `peak` | `number` | `0` | — | `bytes` | — | The most bytes live at once since load. |
| `allocations` | `number` | `0` | — | — | — | Allocations made since load. |

```rust
/// The engine's allocator, counted (both hosts install a counting global allocator).
pub struct ProbeHeap {
    /// Bytes allocated and not freed.
    #[og::unit(bytes)]
    pub live: f64,
    /// The most bytes live at once since load.
    #[og::unit(bytes)]
    pub peak: f64,
    /// Allocations made since load.
    pub allocations: f64,
}
```

<sub>Module `probe` line 587</sub>
