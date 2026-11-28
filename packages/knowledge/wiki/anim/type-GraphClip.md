<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphClip"></a>

### `GraphClip` (struct)

A named clip leaf.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `clip` | `string` | `""` | — | — | — | ClipInfo.name, or a sheet/2D rig clip name for sprite graphs. |
| `speed` | `number` | `0` | — | — | optional | Positive playback rate; omitted is one. |
| `looping` | `boolean` | `false` | — | — | optional | Loop playback; omitted is true. |
| `mirror` | `boolean` | `false` | — | — | optional | Mirror a skeletal pose; omitted is false. |

```rust
/// A named clip leaf.
pub struct GraphClip {
    /// ClipInfo.name, or a sheet/2D rig clip name for sprite graphs.
    pub clip: String,
    /// Positive playback rate; omitted is one.
    #[og::optional]
    pub speed: f32,
    /// Loop playback; omitted is true.
    #[og::optional]
    pub looping: bool,
    /// Mirror a skeletal pose; omitted is false.
    #[og::optional]
    pub mirror: bool,
}
```

<sub>Module `anim` line 795</sub>
