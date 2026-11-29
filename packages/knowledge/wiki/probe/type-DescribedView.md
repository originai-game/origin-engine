<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-DescribedView"></a>

### `DescribedView` (struct)

A secondary camera (og.CameraView, og.Mirror) and what its image shows: its own entity-id pass, from its eye and on its layers, at a quarter of its image's pixels, whatever its `every`. An entity only its layers admit (a layer the main camera leaves out) is listed here and not in Description.entities.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | The view entity's probe id. |
| `name` | `string \| null` | `null` | — | — | — | Its name. |
| `kind` | `string` | `""` | — | — | — | `camera` (og.CameraView) or `mirror` (og.Mirror). |
| `size` | `PassSize` | `{ width: 0, height: 0 }` | — | — | — | The pixels its image covers: its render target's, or its viewport's rect of the frame. |
| `entities` | `readonly DescribedEntity[]` | `[]` | — | — | — | What it shows, nearest its eye first, boxes and points in its image's pixels. |

```rust
/// A secondary camera (og.CameraView, og.Mirror) and what its image shows: its own entity-id pass, from its eye and on its layers, at a quarter of its image's pixels, whatever its `every`. An entity only its layers admit (a layer the main camera leaves out) is listed here and not in Description.entities.
pub struct DescribedView {
    /// The view entity's probe id.
    pub id: String,
    /// Its name.
    pub name: Option<String>,
    /// `camera` (og.CameraView) or `mirror` (og.Mirror).
    pub kind: String,
    /// The pixels its image covers: its render target's, or its viewport's rect of the frame.
    pub size: PassSize,
    /// What it shows, nearest its eye first, boxes and points in its image's pixels.
    pub entities: List<DescribedEntity>,
}
```

<sub>Module `probe` line 1083</sub>
