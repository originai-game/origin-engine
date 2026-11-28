<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`timeline`](../timeline.md) · [index](../index.md)

<a id="type-TimelineInfo"></a>

### `TimelineInfo` (struct)

A loaded timeline.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `asset` | `TimelineAsset` | `0` | — | — | — | Its handle. |
| `name` | `string` | `""` | — | — | — | Its `name`. |
| `duration` | `number` | `0` | — | `s` | — | Its length. |
| `tracks` | `readonly TimelineTrackInfo[]` | `[]` | — | — | — | Its tracks, in file order. |
| `paths` | `readonly string[]` | `[]` | — | — | — | The paths it declares. |
| `markers` | `readonly string[]` | `[]` | — | — | — | Its markers' names, in time order. |

```rust
/// A loaded timeline.
pub struct TimelineInfo {
    /// Its handle.
    pub asset: TimelineAsset,
    /// Its `name`.
    pub name: String,
    /// Its length.
    #[og::unit(s)]
    pub duration: f32,
    /// Its tracks, in file order.
    pub tracks: List<TimelineTrackInfo>,
    /// The paths it declares.
    pub paths: List<String>,
    /// Its markers' names, in time order.
    pub markers: List<String>,
}
```

<sub>Module `timeline` line 89</sub>
