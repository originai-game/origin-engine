<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-SweepResult"></a>

### `SweepResult` (struct)

A sweep's frames, one per value.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `frames` | `readonly SweepFrame[]` | `[]` | — | — | — | The frames. |

```rust
/// A sweep's frames, one per value.
pub struct SweepResult {
    /// The frames.
    pub frames: List<SweepFrame>,
}
```

<sub>Module `probe` line 670</sub>
