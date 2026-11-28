<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-RollView"></a>

### `RollView` (struct)

An active check's roll.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `stat` | `string` | `""` | — | — | — | The variable read as the stat. |
| `target` | `number` | `0` | — | — | — | What the roll plus the stat had to reach. |
| `roll` | `number` | `0` | — | — | — | The d20, 1 to 20. |
| `passed` | `boolean` | `false` | — | — | — | Whether it passed. |

```rust
/// An active check's roll.
pub struct RollView {
    /// The variable read as the stat.
    pub stat: String,
    /// What the roll plus the stat had to reach.
    pub target: f32,
    /// The d20, 1 to 20.
    pub roll: u32,
    /// Whether it passed.
    pub passed: bool,
}
```

<sub>Module `story` line 206</sub>
