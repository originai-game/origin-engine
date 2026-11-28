<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-RewardView"></a>

### `RewardView` (struct)

A quest's reward.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Its name, resolved in the active locale. |
| `amount` | `number` | `0` | — | — | — | How many. |
| `image` | `string` | `""` | — | — | — | Its image's asset path (empty: none). |
| `rarity` | `string` | `""` | — | — | — | The game's rarity word (empty: none). |

```rust
/// A quest's reward.
pub struct RewardView {
    /// Its name, resolved in the active locale.
    pub name: String,
    /// How many.
    pub amount: f64,
    /// Its image's asset path (empty: none).
    pub image: String,
    /// The game's rarity word (empty: none).
    pub rarity: String,
}
```

<sub>Module `story` line 394</sub>
