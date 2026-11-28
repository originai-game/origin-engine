<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-ObjectiveView"></a>

### `ObjectiveView` (struct)

An objective of a quest's current stage.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | Its id. |
| `text` | `string` | `""` | — | — | — | Its text, resolved in the active locale with `count` and `target` among its arguments. |
| `count` | `number` | `0` | — | — | — | Counted so far. |
| `target` | `number` | `0` | — | — | — | Counts needed. |
| `done` | `boolean` | `false` | — | — | — | count reached target. |
| `failed` | `boolean` | `false` | — | — | — | Left undone when the quest failed. |
| `optional` | `boolean` | `false` | — | — | — | Not needed to finish the stage. |
| `hidden` | `boolean` | `false` | — | — | — | Not revealed yet: declared hidden and not yet counted (the log leaves it out or shows ???). |

```rust
/// An objective of a quest's current stage.
pub struct ObjectiveView {
    /// Its id.
    pub id: String,
    /// Its text, resolved in the active locale with `count` and `target` among its arguments.
    pub text: String,
    /// Counted so far.
    pub count: u32,
    /// Counts needed.
    pub target: u32,
    /// count reached target.
    pub done: bool,
    /// Left undone when the quest failed.
    pub failed: bool,
    /// Not needed to finish the stage.
    pub optional: bool,
    /// Not revealed yet: declared hidden and not yet counted (the log leaves it out or shows ???).
    pub hidden: bool,
}
```

<sub>Module `story` line 406</sub>
