<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`vfx`](../vfx.md) · [index](../index.md)

<a id="record-VfxEvent"></a>

### `og.VfxEvent` (event)

A composed effect reached one of its `event` lines (an `impact` line included, named `impact`): the frame a fireball lands, a slash connects, a spell resolves. Read in the tick after, like every event; a replay sends the same.

Token `og.VfxEvent`, registered under the schema name `og.VfxEvent`; its value type is `VfxEvent`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity with the og.Vfx. |
| `asset` | `VfxAsset` | `0` | — | — | — | The effect. |
| `name` | `string` | `""` | — | — | — | The event's name (at most 63 bytes). |
| `time` | `number` | `0` | — | `s` | — | Its time in the effect. |

```rust
/// A composed effect reached one of its `event` lines (an `impact` line included, named `impact`): the frame a fireball lands, a slash connects, a spell resolves. Read in the tick after, like every event; a replay sends the same.
#[og::event]
pub struct VfxEvent {
    /// The entity with the og.Vfx.
    pub entity: Entity,
    /// The effect.
    pub asset: VfxAsset,
    /// The event's name (at most 63 bytes).
    pub name: String,
    /// Its time in the effect.
    #[og::unit(s)]
    pub time: f32,
}
```

<sub>Module `vfx` line 51</sub>
