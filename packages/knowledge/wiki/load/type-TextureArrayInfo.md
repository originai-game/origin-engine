<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-TextureArrayInfo"></a>

### `TextureArrayInfo` (struct)

What og.load.textureArray uploaded.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `array` | `TextureArray` | `0` | — | — | — | The array. |
| `width` | `number` | `0` | — | — | — | Each layer's width in texels. |
| `height` | `number` | `0` | — | — | — | Each layer's height in texels. |
| `layers` | `number` | `0` | — | — | — | Its layers, in the order the file lists them. |
| `levels` | `number` | `0` | — | — | — | Mip levels of each layer. |
| `format` | `string` | `""` | — | — | — | The encoding on the GPU: `rgba8`, or the block format the device takes for its kind (`bc7`, `bc5`, `astc4x4`, `etc2`, `eacrg11`). |
| `bytes` | `number` | `0` | — | — | — | Bytes it takes on the GPU, every level of every layer (counted in the frame's texture bytes). |

```rust
/// What og.load.textureArray uploaded.
pub struct TextureArrayInfo {
    /// The array.
    pub array: TextureArray,
    /// Each layer's width in texels.
    pub width: u32,
    /// Each layer's height in texels.
    pub height: u32,
    /// Its layers, in the order the file lists them.
    pub layers: u32,
    /// Mip levels of each layer.
    pub levels: u32,
    /// The encoding on the GPU: `rgba8`, or the block format the device takes for its kind (`bc7`, `bc5`, `astc4x4`, `etc2`, `eacrg11`).
    pub format: String,
    /// Bytes it takes on the GPU, every level of every layer (counted in the frame's texture bytes).
    pub bytes: f64,
}
```

<sub>Module `load` line 185</sub>
