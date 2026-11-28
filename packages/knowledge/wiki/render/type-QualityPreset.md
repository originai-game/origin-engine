<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-QualityPreset"></a>

### `QualityPreset` (enum)

The preset RenderSettings' quality fields were last written with (RenderSettings.quality).

A string: one of the variants below. The zero value is `"none"`.

| Variant | Doc |
|---|---|
| `"none"` | No preset applied: the fields are their defaults or the game's own. |
| `"low"` | og.render.applyQuality(world, "low"). |
| `"medium"` | og.render.applyQuality(world, "medium"). |
| `"high"` | og.render.applyQuality(world, "high"). |

```rust
/// The preset RenderSettings' quality fields were last written with (RenderSettings.quality).
pub enum QualityPreset {
    /// No preset applied: the fields are their defaults or the game's own.
    none,
    /// og.render.applyQuality(world, "low").
    low,
    /// og.render.applyQuality(world, "medium").
    medium,
    /// og.render.applyQuality(world, "high").
    high,
}
```

<sub>Module `render` line 888</sub>
