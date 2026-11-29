<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-UiSurface"></a>

### `UiSurface` (struct)

The surface UI bounds are laid out on.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `0` | — | `cssPx` | — | Its width. |
| `height` | `number` | `0` | — | `cssPx` | — | Its height. |
| `dpr` | `number` | `1` | — | — | — | Device pixels per CSS pixel: a frame of this surface is width × dpr pixels wide. |

```rust
/// The surface UI bounds are laid out on.
pub struct UiSurface {
    /// Its width.
    #[og::unit(cssPx)]
    pub width: f32,
    /// Its height.
    #[og::unit(cssPx)]
    pub height: f32,
    /// Device pixels per CSS pixel: a frame of this surface is width × dpr pixels wide.
    #[og::default(1)]
    pub dpr: f32,
}
```

<sub>Module `probe` line 921</sub>
