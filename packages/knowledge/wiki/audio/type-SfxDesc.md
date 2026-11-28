<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="type-SfxDesc"></a>

### `SfxDesc` (desc struct)

Procedural sound effect synthesis specification: name a built-in `preset` (coin, pickup, powerup, jump, land, footstep, hit, hurt, explosion, laser, whoosh, door, death, click, select, back, error, levelup) or supply custom `layers` (or both; `layers` takes precedence when non-empty). Deterministic on every host.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `preset` | `string` | `""` | — | — | — | Built-in preset name; ignored when `layers` is non-empty. |
| `layers` | `readonly SfxLayerDesc[]` | `[]` | — | — | — | Custom oscillator layers to mix. |
| `seed` | `number` | `1` | — | — | — | Deterministic RNG seed for noise and variation. |
| `pitch` | `number` | `1` | 0.1 … 10 | — | — | Global pitch multiplier. |
| `duration` | `number` | `1` | 0.05 … 20 | — | — | Global envelope duration multiplier. |
| `volume` | `number` | `1` | 0 … 4 | — | — | Global output volume multiplier. |
| `vary` | `number` | `0` | 0 … 1 | `ratio` | — | Randomised per-seed pitch/duration jitter share. |

```rust
/// Procedural sound effect synthesis specification: name a built-in `preset` (coin, pickup, powerup, jump, land, footstep, hit, hurt, explosion, laser, whoosh, door, death, click, select, back, error, levelup) or supply custom `layers` (or both; `layers` takes precedence when non-empty). Deterministic on every host.
#[og::desc]
pub struct SfxDesc {
    /// Built-in preset name; ignored when `layers` is non-empty.
    pub preset: String,
    /// Custom oscillator layers to mix.
    pub layers: List<SfxLayerDesc>,
    /// Deterministic RNG seed for noise and variation.
    #[og::default(1)]
    pub seed: u32,
    /// Global pitch multiplier.
    #[og::default(1)]
    #[og::min(0.1)]
    #[og::max(10)]
    pub pitch: f32,
    /// Global envelope duration multiplier.
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::max(20)]
    pub duration: f32,
    /// Global output volume multiplier.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    pub volume: f32,
    /// Randomised per-seed pitch/duration jitter share.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub vary: f32,
}
```

<sub>Module `audio` line 942</sub>
