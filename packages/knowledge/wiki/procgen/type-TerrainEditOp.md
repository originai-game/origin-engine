<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainEditOp"></a>

### `TerrainEditOp` (union)

One hand edit of a terrain edit layer, run in the layer's order.

Tagged by `kind`.

| Case | Payload | Doc |
|---|---|---|
| `kind: "raise"` | [`EditRaiseDesc`](../procgen/type-EditRaiseDesc.md#type-EditRaiseDesc) | Raise or lower. |
| `kind: "flatten"` | [`EditFlattenDesc`](../procgen/type-EditFlattenDesc.md#type-EditFlattenDesc) | Flatten toward a height. |
| `kind: "smooth"` | [`EditSmoothDesc`](../procgen/type-EditSmoothDesc.md#type-EditSmoothDesc) | Smooth. |
| `kind: "stamp"` | [`EditStampDesc`](../procgen/type-EditStampDesc.md#type-EditStampDesc) | Lay a heightfield. |
| `kind: "paint"` | [`EditPaintDesc`](../procgen/type-EditPaintDesc.md#type-EditPaintDesc) | Paint a material layer. |
| `kind: "hole"` | [`EditCutDesc`](../procgen/type-EditCutDesc.md#type-EditCutDesc) | Cut holes. |
| `kind: "fill"` | [`EditCutDesc`](../procgen/type-EditCutDesc.md#type-EditCutDesc) | Fill holes. |

```rust
/// One hand edit of a terrain edit layer, run in the layer's order.
#[og::union(tag = "kind")]
pub enum TerrainEditOp {
    /// Raise or lower.
    raise(EditRaiseDesc),
    /// Flatten toward a height.
    flatten(EditFlattenDesc),
    /// Smooth.
    smooth(EditSmoothDesc),
    /// Lay a heightfield.
    stamp(EditStampDesc),
    /// Paint a material layer.
    paint(EditPaintDesc),
    /// Cut holes.
    hole(EditCutDesc),
    /// Fill holes.
    fill(EditCutDesc),
}
```

<sub>Module `procgen` line 1711</sub>
