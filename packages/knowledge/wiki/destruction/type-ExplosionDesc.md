<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="type-ExplosionDesc"></a>

### `ExplosionDesc` (desc struct)

An explosion for og.destruction.explode.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `occlusion` | `boolean` | `false` | — | — | — | Ray-test each chunk against live physics; intervening colliders shield it from damage and push. Off by default. |
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Its centre, in world space. |
| `radius` | `number` | `3` | ≥ 0 | `m` | — | How far it reaches. |
| `innerRadius` | `number` | `0.5` | ≥ 0 | `m` | — | Within this everything takes the whole damage and push. |
| `damage` | `number` | `3000` | ≥ 0 | `newtonSecond` | — | The damage to every destructible's bonds in reach, as og.destruction.damage's amount. |
| `impulse` | `number` | `2000` | ≥ 0 | `newtonSecondPerM2` | — | The push outwards on every loose piece in reach, per square metre of the face it shows the blast (the two-thirds power of its volume), at its centre, falling off as the damage does. The pieces it drives apart pull on the bonds between them. |

```rust
/// An explosion for og.destruction.explode.
#[og::desc]
pub struct ExplosionDesc {
    /// Ray-test each chunk against live physics; intervening colliders shield it from damage and push. Off by default.
    pub occlusion: bool,
    /// Its centre, in world space.
    #[og::unit(m)]
    pub point: Vector3,
    /// How far it reaches.
    #[og::default(3)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Within this everything takes the whole damage and push.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub innerRadius: f32,
    /// The damage to every destructible's bonds in reach, as og.destruction.damage's amount.
    #[og::default(3000)]
    #[og::min(0)]
    #[og::unit(newtonSecond)]
    pub damage: f32,
    /// The push outwards on every loose piece in reach, per square metre of the face it shows the blast (the two-thirds power of its volume), at its centre, falling off as the damage does. The pieces it drives apart pull on the bonds between them.
    #[og::default(2000)]
    #[og::min(0)]
    #[og::unit(newtonSecondPerM2)]
    pub impulse: f32,
}
```

<sub>Module `destruction` line 249</sub>
