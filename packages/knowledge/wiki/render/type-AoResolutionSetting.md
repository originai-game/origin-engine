<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-AoResolutionSetting"></a>

### `AoResolutionSetting` (enum)

The resolution RenderSettings.aoResolution draws ambient occlusion at.

A string: one of the variants below. The zero value is `"postEffects"`.

| Variant | Doc |
|---|---|
| `"postEffects"` | PostEffects.aoResolution's: the game's choice. |
| `"full"` | Full resolution whatever PostEffects.aoResolution says (the high preset). |
| `"half"` | Half resolution whatever PostEffects.aoResolution says (the low preset). |

```rust
/// The resolution RenderSettings.aoResolution draws ambient occlusion at.
pub enum AoResolutionSetting {
    /// PostEffects.aoResolution's: the game's choice.
    postEffects,
    /// Full resolution whatever PostEffects.aoResolution says (the high preset).
    full,
    /// Half resolution whatever PostEffects.aoResolution says (the low preset).
    half,
}
```

<sub>Module `render` line 874</sub>
