<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-GamepadInput"></a>

### `GamepadInput` (struct)

A gamepad's raw state, whole: the host sends one whenever a pad changes, and a playtest can send its own. og-input maps it to og.Gamepad's standard layout through SDL_GameControllerDB mappings.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `pad` | `number` | `0` | ≤ 7 | — | optional | Which pad, 0 to 7; omitted is 0. A host keeps a pad's slot while it is connected. |
| `connected` | `boolean` | `false` | — | — | optional | Whether the pad is connected (omitted is true); a disconnected pad holds nothing. |
| `layout` | `GamepadLayout` | `"standard"` | — | — | optional | The order its buttons and axes follow (omitted is standard). |
| `guid` | `string` | `""` | — | — | optional | Its SDL GUID, 32 hex digits (bus, CRC, vendor, product and version, little-endian): which mapping reads it and its family. Omitted is none. |
| `buttons` | `readonly number[]` | `[]` | — | — | optional | Each raw button's value, 0 to 1, up to 24 (omitted is none). In the standard layout these are GamepadButton's, the triggers' analog values at 6 and 7. |
| `axes` | `readonly number[]` | `[]` | — | — | optional | Each raw axis, -1 to 1, up to 8; missing values are 0. In the standard layout: left stick x, y, right stick x, y, y down. |
| `hat` | `number` | `0` | ≤ 15 | — | optional | Hat 0's held directions: 1 up, 2 right, 4 down, 8 left (omitted is none). |

```rust
/// A gamepad's raw state, whole: the host sends one whenever a pad changes, and a playtest can send its own. og-input maps it to og.Gamepad's standard layout through SDL_GameControllerDB mappings.
pub struct GamepadInput {
    /// Which pad, 0 to 7; omitted is 0. A host keeps a pad's slot while it is connected.
    #[og::max(7)]
    #[og::optional]
    pub pad: u32,
    /// Whether the pad is connected (omitted is true); a disconnected pad holds nothing.
    #[og::optional]
    pub connected: bool,
    /// The order its buttons and axes follow (omitted is standard).
    #[og::optional]
    pub layout: GamepadLayout,
    /// Its SDL GUID, 32 hex digits (bus, CRC, vendor, product and version, little-endian): which mapping reads it and its family. Omitted is none.
    #[og::optional]
    pub guid: String,
    /// Each raw button's value, 0 to 1, up to 24 (omitted is none). In the standard layout these are GamepadButton's, the triggers' analog values at 6 and 7.
    #[og::optional]
    pub buttons: List<f32>,
    /// Each raw axis, -1 to 1, up to 8; missing values are 0. In the standard layout: left stick x, y, right stick x, y, y down.
    #[og::optional]
    pub axes: List<f32>,
    /// Hat 0's held directions: 1 up, 2 right, 4 down, 8 left (omitted is none).
    #[og::max(15)]
    #[og::optional]
    pub hat: u32,
}
```

<sub>Module `input` line 915</sub>
