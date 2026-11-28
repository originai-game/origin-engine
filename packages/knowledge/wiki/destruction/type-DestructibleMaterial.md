<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="type-DestructibleMaterial"></a>

### `DestructibleMaterial` (struct)

A material's og.Destructible fields (og.destruction.material): spread it into the component and add the material's fx, `{ ...og.destruction.material(world, MATERIAL_BRICK), breakFx }`, so a prop is tuned by what it is made of rather than by numbers in the scene. Its fields are og.Destructible's, for a prop of about a metre; override any one after the spread.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `toughness` | `number` | `0` | — | `newtonSecondPerM2` | — | og.Destructible.toughness. |
| `strength` | `number` | `0` | — | `pascal` | — | og.Destructible.strength. |
| `friction` | `number` | `0` | — | — | — | og.Destructible.friction. |
| `tension` | `number` | `0` | — | — | — | og.Destructible.tension. |
| `density` | `number` | `0` | — | `kgPerM3` | — | og.Destructible.density. |
| `impactThreshold` | `number` | `0` | — | `newtonSecond` | — | og.Destructible.impactThreshold. |
| `impactRadius` | `number` | `0` | — | `m` | — | og.Destructible.impactRadius. |

```rust
/// A material's og.Destructible fields (og.destruction.material): spread it into the component and add the material's fx, `{ ...og.destruction.material(world, MATERIAL_BRICK), breakFx }`, so a prop is tuned by what it is made of rather than by numbers in the scene. Its fields are og.Destructible's, for a prop of about a metre; override any one after the spread.
pub struct DestructibleMaterial {
    /// og.Destructible.toughness.
    #[og::unit(newtonSecondPerM2)]
    pub toughness: f32,
    /// og.Destructible.strength.
    #[og::unit(pascal)]
    pub strength: f32,
    /// og.Destructible.friction.
    pub friction: f32,
    /// og.Destructible.tension.
    pub tension: f32,
    /// og.Destructible.density.
    #[og::unit(kgPerM3)]
    pub density: f32,
    /// og.Destructible.impactThreshold.
    #[og::unit(newtonSecond)]
    pub impactThreshold: f32,
    /// og.Destructible.impactRadius.
    #[og::unit(m)]
    pub impactRadius: f32,
}
```

<sub>Module `destruction` line 303</sub>
