<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-EnvironmentInfo"></a>

### `EnvironmentInfo` (struct)

What a ready uncooked environment holds.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `map` | `EnvironmentMap` | `0` | — | — | — | The map, for Environment.map or Environment.blendTo, lit and drawn like a cooked one. |
| `width` | `number` | `0` | — | — | — | The image's width in pixels. |
| `height` | `number` | `0` | — | — | — | The image's height in pixels. |
| `size` | `number` | `0` | — | — | — | The prefiltered cube's face size. |

```rust
/// What a ready uncooked environment holds.
pub struct EnvironmentInfo {
    /// The map, for Environment.map or Environment.blendTo, lit and drawn like a cooked one.
    pub map: EnvironmentMap,
    /// The image's width in pixels.
    pub width: u32,
    /// The image's height in pixels.
    pub height: u32,
    /// The prefiltered cube's face size.
    pub size: u32,
}
```

<sub>Module `load` line 865</sub>
