<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-CheckView"></a>

### `CheckView` (struct)

A choice's check.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `stat` | `string` | `""` | — | — | — | The variable read as the stat. |
| `target` | `number` | `0` | — | — | — | What the stat (passive) or a d20 plus the stat (active) must reach. |
| `chance` | `number` | `0` | — | — | — | The chance it passes, 0 to 1: an active check's share of the d20's faces that pass; a passive one's 1 or 0. |
| `kind` | `string` | `""` | — | — | — | passive (a threshold that enables the choice) or active (rolled when chosen). |

```rust
/// A choice's check.
pub struct CheckView {
    /// The variable read as the stat.
    pub stat: String,
    /// What the stat (passive) or a d20 plus the stat (active) must reach.
    pub target: f32,
    /// The chance it passes, 0 to 1: an active check's share of the d20's faces that pass; a passive one's 1 or 0.
    pub chance: f32,
    /// passive (a threshold that enables the choice) or active (rolled when chosen).
    pub kind: String,
}
```

<sub>Module `story` line 152</sub>
