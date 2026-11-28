<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="record-SharedCorrected"></a>

### `og.SharedCorrected` (event)

The server refused a move of this avatar (faster than its kind allows, or outside the world's bounds) and the engine put it back: at the state the server holds, plus what it moved here since. A game may snap its camera or tell the player.

Token `og.SharedCorrected`, registered under the schema name `og.SharedCorrected`; its value type is `SharedCorrected`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `sequence` | `number` | `0` | — | — | — | The proposal the correction answers. |

```rust
/// The server refused a move of this avatar (faster than its kind allows, or outside the world's bounds) and the engine put it back: at the state the server holds, plus what it moved here since. A game may snap its camera or tell the player.
#[og::event]
pub struct SharedCorrected {
    /// The proposal the correction answers.
    pub sequence: u32,
}
```

<sub>Module `shared` line 135</sub>
