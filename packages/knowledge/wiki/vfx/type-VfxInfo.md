<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`vfx`](../vfx.md) · [index](../index.md)

<a id="type-VfxInfo"></a>

### `VfxInfo` (struct)

A loaded composed effect.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `asset` | `VfxAsset` | `0` | — | — | — | Its handle. |
| `duration` | `number` | `0` | — | `s` | — | Its length. |
| `loop` | `boolean` | `false` | — | — | — | Whether it starts over at its end. |
| `events` | `readonly string[]` | `[]` | — | — | — | Its events' names in time order, `impact` included. |
| `impact` | `number` | `0` | — | `s` | — | Its impact's time, or -1 without one. |
| `elements` | `readonly string[]` | `[]` | — | — | — | Its elements' kinds, in file order (emitter, mesh, trail, beam, light, decal, glow, flipbook, shake, sound). |
| `params` | `readonly string[]` | `[]` | — | — | — | Its `param` lines' names, in file order: og.Vfx.params' order. |

```rust
/// A loaded composed effect.
pub struct VfxInfo {
    /// Its handle.
    pub asset: VfxAsset,
    /// Its length.
    #[og::unit(s)]
    pub duration: f32,
    /// Whether it starts over at its end.
    pub r#loop: bool,
    /// Its events' names in time order, `impact` included.
    pub events: List<String>,
    /// Its impact's time, or -1 without one.
    #[og::unit(s)]
    pub impact: f32,
    /// Its elements' kinds, in file order (emitter, mesh, trail, beam, light, decal, glow, flipbook, shake, sound).
    pub elements: List<String>,
    /// Its `param` lines' names, in file order: og.Vfx.params' order.
    pub params: List<String>,
}
```

<sub>Module `vfx` line 112</sub>
