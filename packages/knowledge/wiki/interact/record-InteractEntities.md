<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`interact`](../interact.md) · [index](../index.md)

<a id="record-InteractEntities"></a>

### `og.InteractEntities` (resource)

Every og.Interactor, og.Toggle and og.Door in entity order, written by og.systems.interact's first systems each tick for its last, which reads the others' records entity by entity.

Token `og.InteractEntities`, registered under the schema name `og.InteractEntities`; its value type is `InteractEntities`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `interactors` | `readonly Entity[]` | `[]` | — | — | a list of at most 256 `Entity` (`List.Entity.256`): reads a frozen copy, writes a whole array | The interactors (at most 256). |
| `toggles` | `readonly Entity[]` | `[]` | — | — | a list of at most 1024 `Entity` (`List.Entity.1024`): reads a frozen copy, writes a whole array | The toggles (at most 1,024). |
| `doors` | `readonly Entity[]` | `[]` | — | — | a list of at most 1024 `Entity` (`List.Entity.1024`): reads a frozen copy, writes a whole array | The doors (at most 1,024). |

```rust
/// Every og.Interactor, og.Toggle and og.Door in entity order, written by og.systems.interact's first systems each tick for its last, which reads the others' records entity by entity.
#[og::resource]
pub struct InteractEntities {
    /// The interactors (at most 256).
    pub interactors: List<Entity, 256>,
    /// The toggles (at most 1,024).
    pub toggles: List<Entity, 1024>,
    /// The doors (at most 1,024).
    pub doors: List<Entity, 1024>,
}
```

<sub>Module `interact` line 134</sub>
