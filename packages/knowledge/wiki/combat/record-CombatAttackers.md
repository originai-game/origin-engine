<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`combat`](../combat.md) · [index](../index.md)

<a id="record-CombatAttackers"></a>

### `og.CombatAttackers` (resource)

Every og.Attack entity in entity order, written by og.systems.combat's first system each tick for its second, which reads the others' records entity by entity (at most 1,024 attackers).

Token `og.CombatAttackers`, registered under the schema name `og.CombatAttackers`; its value type is `CombatAttackers`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `attackers` | `readonly Entity[]` | `[]` | — | — | a list of at most 1024 `Entity` (`List.Entity.1024`): reads a frozen copy, writes a whole array | The attackers (og.systems.combat writes them; a game reads them). |

```rust
/// Every og.Attack entity in entity order, written by og.systems.combat's first system each tick for its second, which reads the others' records entity by entity (at most 1,024 attackers).
#[og::resource]
pub struct CombatAttackers {
    /// The attackers (og.systems.combat writes them; a game reads them).
    pub attackers: List<Entity, 1024>,
}
```

<sub>Module `combat` line 219</sub>
