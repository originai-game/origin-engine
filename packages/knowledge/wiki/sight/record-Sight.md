<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`sight`](../sight.md) · [index](../index.md)

<a id="record-Sight"></a>

### `og.Sight` (component)

A team's eyes on the og.SightMap: from its entity's world position it sees every cell within `radius` that no og.SightBlocker hides (symmetric: between two open cells, one sees the other exactly when the other sees it). A blocker's near face is seen. Height is not looked at.

Also known as: vision radius, sight range, unit vision, reveals fog, scout, line of sight source, field of view source

Token `og.Sight`, registered under the schema name `og.Sight`; its value type is `Sight`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `team` | `number` | `0` | ≤ 31 | — | — | The team that sees through it (as og.AiAgent.team, og.Perceivable.team). |
| `radius` | `number` | `8` | ≥ 0 | `m` | tunable | How far it sees; 0 sees nothing. |

```rust
/// A team's eyes on the og.SightMap: from its entity's world position it sees every cell within `radius` that no og.SightBlocker hides (symmetric: between two open cells, one sees the other exactly when the other sees it). A blocker's near face is seen. Height is not looked at.
#[og::aliases(
    "vision radius, sight range, unit vision, reveals fog, scout, line of sight source, field of view source"
)]
#[og::component]
pub struct Sight {
    /// The team that sees through it (as og.AiAgent.team, og.Perceivable.team).
    #[og::max(31)]
    pub team: u32,
    /// How far it sees; 0 sees nothing.
    #[og::default(8)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
}
```

<sub>Module `sight` line 46</sub>
