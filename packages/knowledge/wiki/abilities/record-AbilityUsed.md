<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`abilities`](../abilities.md) · [index](../index.md)

<a id="record-AbilityUsed"></a>

### `og.AbilityUsed` (event)

An og.Ability was used: sent the tick it was.

Also known as: on cast, ability cast, skill used, spell cast

Token `og.AbilityUsed`, registered under the schema name `og.AbilityUsed`; its value type is `AbilityUsed`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ability` | `Entity` | `0` | — | — | — | The og.Ability. |
| `owner` | `Entity` | `0` | — | — | — | Its owner. |

```rust
/// An og.Ability was used: sent the tick it was.
#[og::aliases("on cast, ability cast, skill used, spell cast")]
#[og::event]
pub struct AbilityUsed {
    /// The og.Ability.
    pub ability: Entity,
    /// Its owner.
    pub owner: Entity,
}
```

<sub>Module `abilities` line 74</sub>
