<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiControlOp"></a>

### `UiControlOp` (struct)

Drive one retained touch control through its normal action-map zone.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `number` | `0` | — | — | — | Renderer node ID of a touchStick, touchPad, touchLook or touchButton. |
| `value` | `Vector2 \| null` | `null` | — | — | — | Held input, or null to release. Stick/pad coordinates are normalized deflection before the zone's dead zone, x right and y up. Look values are CSS pixels per tick; a button holds while a value is present. |

```rust
/// Drive one retained touch control through its normal action-map zone.
pub struct UiControlOp {
    /// Renderer node ID of a touchStick, touchPad, touchLook or touchButton.
    pub id: u32,
    /// Held input, or null to release. Stick/pad coordinates are normalized
    /// deflection before the zone's dead zone, x right and y up. Look values
    /// are CSS pixels per tick; a button holds while a value is present.
    pub value: Option<Vector2>,
}
```

<sub>Module `ui` line 1043</sub>
