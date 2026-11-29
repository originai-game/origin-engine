<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ProbeWorldMemory"></a>

### `ProbeWorldMemory` (struct)

The world's size.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entities` | `number` | `0` | — | — | — | Entities alive. |

```rust
/// The world's size.
pub struct ProbeWorldMemory {
    /// Entities alive.
    pub entities: u32,
}
```

<sub>Module `probe` line 614</sub>
