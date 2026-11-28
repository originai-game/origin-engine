<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-ClipInfo"></a>

### `ClipInfo` (struct)

One clip of a loaded animation.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `clip` | `ClipAsset` | `0` | — | — | — | Its handle, what AnimationPlayer.clip takes. |
| `name` | `string` | `""` | — | — | — | The glTF animation's name. |
| `duration` | `number` | `0` | — | `s` | — | Its length. |
| `markers` | `readonly string[]` | `[]` | — | — | — | Its markers' names, in time order. |

```rust
/// One clip of a loaded animation.
pub struct ClipInfo {
    /// Its handle, what AnimationPlayer.clip takes.
    pub clip: ClipAsset,
    /// The glTF animation's name.
    pub name: String,
    /// Its length.
    #[og::unit(s)]
    pub duration: f32,
    /// Its markers' names, in time order.
    pub markers: List<String>,
}
```

<sub>Module `anim` line 705</sub>
