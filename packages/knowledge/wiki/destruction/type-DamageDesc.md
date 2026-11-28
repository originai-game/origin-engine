<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="type-DamageDesc"></a>

### `DamageDesc` (desc struct)

A radial damage for og.destruction.damage.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where it lands, in world space. |
| `radius` | `number` | `0.4` | ≥ 0 | `m` | — | How far it reaches; it falls linearly to nothing here from innerRadius. |
| `innerRadius` | `number` | `0.1` | ≥ 0 | `m` | — | Within this the bonds take the whole amount. |
| `amount` | `number` | `500` | ≥ 0 | `newtonSecond` | — | The damage, as an impulse through a bond (Destructible.toughness says how much a square metre takes). |
| `impulse` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `newtonSecond` | — | The momentum the blow carries, along its direction (a hammer, a wrecking ball, a shot): the pieces it breaks loose share it by its falloff and fly on, as a hit's do. Zero, the default, crushes without pushing, and what it breaks out of a standing prop can stay standing on what holds it. |

```rust
/// A radial damage for og.destruction.damage.
#[og::desc]
pub struct DamageDesc {
    /// Where it lands, in world space.
    #[og::unit(m)]
    pub point: Vector3,
    /// How far it reaches; it falls linearly to nothing here from innerRadius.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Within this the bonds take the whole amount.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub innerRadius: f32,
    /// The damage, as an impulse through a bond (Destructible.toughness says how much a square metre takes).
    #[og::default(500)]
    #[og::min(0)]
    #[og::unit(newtonSecond)]
    pub amount: f32,
    /// The momentum the blow carries, along its direction (a hammer, a wrecking ball, a shot): the pieces it breaks loose share it by its falloff and fly on, as a hit's do. Zero, the default, crushes without pushing, and what it breaks out of a standing prop can stay standing on what holds it.
    #[og::unit(newtonSecond)]
    pub impulse: Vector3,
}
```

<sub>Module `destruction` line 223</sub>
