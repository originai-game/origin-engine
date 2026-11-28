<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`commands`](../commands.md) · [index](../index.md)

<a id="type-CommandHandler"></a>

### `CommandHandler` (callback)

A registered action. It runs at the start of the tick it was scheduled for.

Game code supplies this function.

```ts
type CommandHandler = (world: World, args: readonly string[]) => void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `args` | `readonly string[]` | no | The `:`-separated arguments after the action name. |

```rust
/// A registered action. It runs at the start of the tick it was scheduled for.
#[og::callback]
pub fn CommandHandler(
    /// The world.
    world: World,
    /// The `:`-separated arguments after the action name.
    args: List<String>,
) {
}
```

<sub>Module `commands` line 82</sub>
