<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-ProjectFlowScreen"></a>

### `ProjectFlowScreen` (enum)

Who draws the project's startup dialogue.

A string: one of the variants below. The zero value is `"engine"`.

| Variant | Doc |
|---|---|
| `"engine"` | The built-in FlowScreen. |
| `"game"` | The game's own UI. |

```rust
/// Who draws the project's startup dialogue.
pub enum ProjectFlowScreen {
    /// The built-in FlowScreen.
    engine,
    /// The game's own UI.
    game,
}
```

<sub>Module `game` line 329</sub>
