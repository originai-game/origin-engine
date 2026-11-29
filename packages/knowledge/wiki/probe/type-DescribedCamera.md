<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-DescribedCamera"></a>

### `DescribedCamera` (struct)

The camera as drawn, with its shake.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `[number, number, number]` | `[0, 0, 0]` | — | — | — | Where it is. |
| `target` | `[number, number, number]` | `[0, 0, 0]` | — | — | — | What it looks at. |
| `up` | `[number, number, number]` | `[0, 0, 0]` | — | — | — | Its up. |
| `projection` | `string` | `""` | — | — | — | `perspective` or `orthographic`. |
| `fov` | `number \| null` | `null` | — | `deg` | — | The vertical field of view (perspective). |
| `height` | `number \| null` | `null` | — | `m` | — | The height in view (orthographic). |
| `near` | `number` | `0` | — | `m` | — | The near plane. |
| `far` | `number` | `0` | — | `m` | — | The far plane. |

```rust
/// The camera as drawn, with its shake.
pub struct DescribedCamera {
    /// Where it is.
    pub position: Array<f32, 3>,
    /// What it looks at.
    pub target: Array<f32, 3>,
    /// Its up.
    pub up: Array<f32, 3>,
    /// `perspective` or `orthographic`.
    pub projection: String,
    /// The vertical field of view (perspective).
    #[og::unit(deg)]
    pub fov: Option<f32>,
    /// The height in view (orthographic).
    #[og::unit(m)]
    pub height: Option<f32>,
    /// The near plane.
    #[og::unit(m)]
    pub near: f32,
    /// The far plane.
    #[og::unit(m)]
    pub far: f32,
}
```

<sub>Module `probe` line 1134</sub>
