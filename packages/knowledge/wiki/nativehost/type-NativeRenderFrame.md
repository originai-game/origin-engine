<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeRenderFrame"></a>

### `NativeRenderFrame` (struct)

The last frame drawn by the native renderer, including its actual size.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `0` | — | — | — | Frame width in pixels. |
| `height` | `number` | `0` | — | — | — | Frame height in pixels. |
| `rgba` | `Uint8Array` | — | — | — | — | RGBA8 rows, top first; width × height × 4 bytes. |

```rust
/// The last frame drawn by the native renderer, including its actual size.
pub struct NativeRenderFrame {
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// RGBA8 rows, top first; width × height × 4 bytes.
    pub rgba: Uint8Array,
}
```

<sub>Module `nativehost` line 294</sub>
