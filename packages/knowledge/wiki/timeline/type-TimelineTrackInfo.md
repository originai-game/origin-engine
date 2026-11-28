<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`timeline`](../timeline.md) · [index](../index.md)

<a id="type-TimelineTrackInfo"></a>

### `TimelineTrackInfo` (struct)

One track of a loaded timeline.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `string` | `""` | — | — | — | camera, transform, animation, audio, music, caption, event, transition, marker, property, light, visibility, post, blendshape, material, timeline, shot, vfx, video, hotspot or scene. |
| `target` | `string` | `""` | — | — | — | The entity a transform, animation, property, light, visibility, blendshape or material track drives, the path a rail rides, the entity a camera follows; empty otherwise. |
| `keys` | `number` | `0` | — | — | — | Its keys. |

```rust
/// One track of a loaded timeline.
pub struct TimelineTrackInfo {
    /// camera, transform, animation, audio, music, caption, event, transition, marker, property, light, visibility, post, blendshape, material, timeline, shot, vfx, video, hotspot or scene.
    pub kind: String,
    /// The entity a transform, animation, property, light, visibility, blendshape or material track drives, the path a rail rides, the entity a camera follows; empty otherwise.
    pub target: String,
    /// Its keys.
    pub keys: u32,
}
```

<sub>Module `timeline` line 79</sub>
