<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-Rig2DClipInfo"></a>

### `Rig2DClipInfo` (struct)

One clip of a loaded 2D rig.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `clip` | `number` | `0` | — | — | — | Its index, what Skeleton2D.clip takes. |
| `name` | `string` | `""` | — | — | — | Its name in the rig. |
| `duration` | `number` | `0` | — | `s` | — | Its length. |
| `loop` | `boolean` | `false` | — | — | — | Whether the rig's author meant it to loop (its `loop` line): copy it into Skeleton2D.loop. |
| `events` | `readonly string[]` | `[]` | — | — | — | Its events' names, in time order. |

```rust
/// One clip of a loaded 2D rig.
pub struct Rig2DClipInfo {
    /// Its index, what Skeleton2D.clip takes.
    pub clip: u32,
    /// Its name in the rig.
    pub name: String,
    /// Its length.
    #[og::unit(s)]
    pub duration: f32,
    /// Whether the rig's author meant it to loop (its `loop` line): copy it into Skeleton2D.loop.
    pub r#loop: bool,
    /// Its events' names, in time order.
    pub events: List<String>,
}
```

<sub>Module `anim` line 1266</sub>
