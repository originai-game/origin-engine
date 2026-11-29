<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-SnapshotInfo"></a>

### `SnapshotInfo` (struct)

A snapshot of the whole world (components, resources, Rng states, pending events) kept in the running process.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | The snapshot's id, for restore. |
| `tick` | `number` | `0` | — | — | — | The tick it was taken at. |
| `hash` | `string` | `""` | — | — | — | The world hash at that tick, hex: equal hashes mean equal worlds. |
| `bytes` | `number` | `0` | — | `bytes` | — | Its size. |
| `presentation` | `string` | `""` | — | — | — | The presentation hash at that tick, hex (docs/design.md §2.4): of the presentation checkpoint kept beside the world (each particle system's ticks; the renderer's adapted exposure stays on the GPU), outside the world hash. Equal on one host and backend for the same frames; empty without a renderer. |

```rust
/// A snapshot of the whole world (components, resources, Rng states, pending events) kept in the running process.
pub struct SnapshotInfo {
    /// The snapshot's id, for restore.
    pub id: String,
    /// The tick it was taken at.
    pub tick: u32,
    /// The world hash at that tick, hex: equal hashes mean equal worlds.
    pub hash: String,
    /// Its size.
    #[og::unit(bytes)]
    pub bytes: u32,
    /// The presentation hash at that tick, hex (docs/design.md §2.4): of the presentation checkpoint kept beside the world (each particle system's ticks; the renderer's adapted exposure stays on the GPU), outside the world hash. Equal on one host and backend for the same frames; empty without a renderer.
    pub presentation: String,
}
```

<sub>Module `probe` line 691</sub>
