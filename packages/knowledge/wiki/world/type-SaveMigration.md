<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-SaveMigration"></a>

### `SaveMigration` (struct)

A game's explicit save edit (GameDesc.migrations): run on a current-engine save of version `from` on its way to GameDesc.saveVersion. Engine records and state are never upgraded.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `from` | `number` | `0` | — | — | — | The save version it migrates from, to from + 1; from 1 to GameDesc.saveVersion - 1, each at most once. |
| `migrate` | `MigrateFn` | — | — | — | — | The step. |

```rust
/// A game's explicit save edit (GameDesc.migrations): run on a current-engine save of version `from` on its way to GameDesc.saveVersion. Engine records and state are never upgraded.
pub struct SaveMigration {
    /// The save version it migrates from, to from + 1; from 1 to GameDesc.saveVersion - 1, each at most once.
    pub from: u32,
    /// The step.
    pub migrate: MigrateFn,
}
```

<sub>Module `world` line 120</sub>
