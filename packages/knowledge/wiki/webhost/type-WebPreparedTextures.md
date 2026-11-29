<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`webhost`](../webhost.md) · [index](../index.md)

<a id="type-WebPreparedTextures"></a>

### `WebPreparedTextures` (struct)

The boot's texture cache fill; ask again while pending is nonzero.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `total` | `number` | `0` | — | — | — | Basis textures in the bundle outside streaming groups. |
| `pending` | `number` | `0` | — | — | — | Textures still being transcoded. |
| `formats` | `string` | `""` | — | — | — | Chosen format names joined by plus signs, in first-use order. |

```rust
/// The boot's texture cache fill; ask again while pending is nonzero.
pub struct WebPreparedTextures {
    /// Basis textures in the bundle outside streaming groups.
    pub total: u32,
    /// Textures still being transcoded.
    pub pending: u32,
    /// Chosen format names joined by plus signs, in first-use order.
    pub formats: String,
}
```

<sub>Module `webhost` line 146</sub>
