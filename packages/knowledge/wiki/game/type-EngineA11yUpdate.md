<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EngineA11yUpdate"></a>

### `EngineA11yUpdate` (struct)

Changes for the host's accessibility mirror.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `full` | `boolean` | `false` | — | — | — | Replace the mirror's entire tree. |
| `focus` | `string` | `""` | — | — | — | Focused node path; empty for none. |
| `nodes` | `readonly EngineA11yNode[]` | `[]` | — | — | — | Changed nodes, including the canvas root when its children change. |

```rust
/// Changes for the host's accessibility mirror.
pub struct EngineA11yUpdate {
    /// Replace the mirror's entire tree.
    pub full: bool,
    /// Focused node path; empty for none.
    pub focus: String,
    /// Changed nodes, including the canvas root when its children change.
    pub nodes: List<EngineA11yNode>,
}
```

<sub>Module `game` line 169</sub>
