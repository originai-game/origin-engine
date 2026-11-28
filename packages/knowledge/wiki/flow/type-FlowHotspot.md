<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="type-FlowHotspot"></a>

### `FlowHotspot` (struct)

A place on the picture: either a choice (`#hotspot:<id>` on the choice, a `track hotspot` key in its segment) while the window is open, or a non-cutting `inspect` hotspot (triggered with og.flow.inspect).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `choice` | `number \| null` | `null` | — | — | — | The ChoiceView.index it takes; null for an `inspect` hotspot, which does not cut. |
| `id` | `string` | `""` | — | — | — | The hotspot's id. |
| `kind` | `string` | `""` | — | — | — | `choice` (takes a choice) or `inspect` (non-cutting investigation point, fires og.FlowInspected). |
| `shape` | `string` | `""` | — | — | — | `rect` or `circle`. |
| `x` | `number` | `0` | — | `ratio` | — | Its left edge, a fraction of the video frame from its left. |
| `y` | `number` | `0` | — | `ratio` | — | Its top edge, from the frame's top. |
| `width` | `number` | `0` | — | `ratio` | — | Its width, a fraction of the frame's. |
| `height` | `number` | `0` | — | `ratio` | — | Its height. |
| `label` | `string` | `""` | — | — | — | Its localized label (from the hotspot key's `label` i18n key, or the choice's text). |
| `inspected` | `boolean` | `false` | — | — | — | Whether this `inspect` hotspot has already been triggered in this segment. |

```rust
/// A place on the picture: either a choice (`#hotspot:<id>` on the choice, a `track hotspot` key in its segment) while the window is open, or a non-cutting `inspect` hotspot (triggered with og.flow.inspect).
pub struct FlowHotspot {
    /// The ChoiceView.index it takes; null for an `inspect` hotspot, which does not cut.
    pub choice: Option<u32>,
    /// The hotspot's id.
    pub id: String,
    /// `choice` (takes a choice) or `inspect` (non-cutting investigation point, fires og.FlowInspected).
    pub kind: String,
    /// `rect` or `circle`.
    pub shape: String,
    /// Its left edge, a fraction of the video frame from its left.
    #[og::unit(ratio)]
    pub x: f32,
    /// Its top edge, from the frame's top.
    #[og::unit(ratio)]
    pub y: f32,
    /// Its width, a fraction of the frame's.
    #[og::unit(ratio)]
    pub width: f32,
    /// Its height.
    #[og::unit(ratio)]
    pub height: f32,
    /// Its localized label (from the hotspot key's `label` i18n key, or the choice's text).
    pub label: String,
    /// Whether this `inspect` hotspot has already been triggered in this segment.
    pub inspected: bool,
}
```

<sub>Module `flow` line 118</sub>
