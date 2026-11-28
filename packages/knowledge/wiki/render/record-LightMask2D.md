<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-LightMask2D"></a>

### `og.LightMask2D` (component)

The light layers that light the entity's sprite, flipbook, 2D rig or tilemap: a Light2D lights it when their `layers` share a bit. Without one an entity is on layer 0 (bit 1). At most four different masks are lit in one frame; any further mask is lit as layer 0.

Token `og.LightMask2D`, registered under the schema name `og.LightMask2D`; its value type is `LightMask2D`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `layers` | `number` | `1` | — | — | — | A bit per light layer. |

```rust
/// The light layers that light the entity's sprite, flipbook, 2D rig or tilemap: a Light2D lights it when their `layers` share a bit. Without one an entity is on layer 0 (bit 1). At most four different masks are lit in one frame; any further mask is lit as layer 0.
#[og::component]
pub struct LightMask2D {
    /// A bit per light layer.
    #[og::default(1)]
    pub layers: u32,
}
```

<sub>Module `render` line 2484</sub>
