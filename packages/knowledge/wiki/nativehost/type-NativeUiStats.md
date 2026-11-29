<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeUiStats"></a>

### `NativeUiStats` (struct)

Layout work reported with the UI frame.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `elements` | `number` | `0` | — | — | — | Elements present in the reading. |
| `rebuilt` | `number` | `0` | — | — | — | Elements rebuilt for the frame. |
| `laidOut` | `number` | `0` | — | — | — | Elements laid out for the frame. |
| `keptCommands` | `number` | `0` | — | — | — | Retained paint commands. |

```rust
/// Layout work reported with the UI frame.
pub struct NativeUiStats {
    /// Elements present in the reading.
    pub elements: u32,
    /// Elements rebuilt for the frame.
    pub rebuilt: u32,
    /// Elements laid out for the frame.
    pub laidOut: u32,
    /// Retained paint commands.
    pub keptCommands: u32,
}
```

<sub>Module `nativehost` line 172</sub>
