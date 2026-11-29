<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ViewFrames"></a>

### `ViewFrames` (struct)

The frames of one tick from several viewpoints.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick every frame shows. |
| `frames` | `readonly ViewFrame[]` | `[]` | — | — | — | One per viewpoint, in order. |

```rust
/// The frames of one tick from several viewpoints.
pub struct ViewFrames {
    /// The tick every frame shows.
    pub tick: u32,
    /// One per viewpoint, in order.
    pub frames: List<ViewFrame>,
}
```

<sub>Module `probe` line 469</sub>
