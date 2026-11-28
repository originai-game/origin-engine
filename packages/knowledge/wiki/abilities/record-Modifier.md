<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`abilities`](../abilities.md) · [index](../index.md)

<a id="record-Modifier"></a>

### `og.Modifier` (component)

A change to an og.Stat, on an entity of its own: a child of an og.Status counts its amount once per stack and goes with it; one without counts once until it is despawned.

Also known as: stat modifier, buff value, debuff value, bonus, multiplier, flat bonus, percent bonus

Token `og.Modifier`, registered under the schema name `og.Modifier`; its value type is `Modifier`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `stat` | `Entity` | `0` | — | — | — | The og.Stat it changes. |
| `op` | `ModifierOp` | `"add"` | — | — | — | How it changes it. |
| `amount` | `number` | `0` | — | — | — | What it adds (add), joins to the percent sum (percent) or multiplies by 1 + (multiply); 0 changes nothing. |

```rust
/// A change to an og.Stat, on an entity of its own: a child of an og.Status counts its amount once per stack and goes with it; one without counts once until it is despawned.
#[og::aliases(
    "stat modifier, buff value, debuff value, bonus, multiplier, flat bonus, percent bonus"
)]
#[og::component]
pub struct Modifier {
    /// The og.Stat it changes.
    pub stat: Entity,
    /// How it changes it.
    pub op: ModifierOp,
    /// What it adds (add), joins to the percent sum (percent) or multiplies by 1 + (multiply); 0 changes nothing.
    pub amount: f32,
}
```

<sub>Module `abilities` line 97</sub>
