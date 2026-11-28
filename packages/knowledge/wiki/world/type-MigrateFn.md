<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-MigrateFn"></a>

### `MigrateFn` (callback)

One step of a game's save migration: changes the save from SaveMigration.from to the next version.

Game code supplies this function.

```ts
type MigrateFn = (save: SaveEdit) => Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `save` | `SaveEdit` | no | The save, open for editing. |

```rust
/// One step of a game's save migration: changes the save from SaveMigration.from to the next version.
#[og::callback]
pub fn MigrateFn(
    /// The save, open for editing.
    save: SaveEdit,
) -> Result<Void> {
}
```

<sub>Module `world` line 112</sub>
