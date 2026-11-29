<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="type-CameraExposureMode"></a>

### `CameraExposureMode` (enum)

Manual exposure source; existing artistic multipliers remain compensation.

A string: one of the variants below. The zero value is `"artistic"`.

| Variant | Doc |
|---|---|
| `"artistic"` | Keep existing artistic exposure. |
| `"settings"` | Derive exposure from aperture, shutterSpeed and iso. |
| `"ev100"` | Use explicit ev100, including zero EV. |

```rust
/// Manual exposure source; existing artistic multipliers remain compensation.
pub enum CameraExposureMode {
    /// Keep existing artistic exposure.
    artistic,
    /// Derive exposure from aperture, shutterSpeed and iso.
    settings,
    /// Use explicit ev100, including zero EV.
    ev100,
}
```

<sub>Module `camera` line 261</sub>
