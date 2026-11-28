<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ai`](../ai.md) · [index](../index.md)

<a id="type-BehaviourInfo"></a>

### `BehaviourInfo` (struct)

A loaded behaviour.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `behaviour` | `Behaviour` | `0` | — | — | — | What AiAgent.behaviour takes. |
| `name` | `string` | `""` | — | — | — | Its name. |
| `kind` | `string` | `""` | — | — | — | tree or machine. |
| `states` | `readonly string[]` | `[]` | — | — | — | A machine's states, by index (AiAgent.state). |
| `nodes` | `readonly string[]` | `[]` | — | — | — | Its nodes' names, by index (AiAgent.node). |
| `keys` | `readonly string[]` | `[]` | — | — | — | Its declared blackboard keys (its subtrees' too). |
| `subtrees` | `readonly string[]` | `[]` | — | — | — | Canonical IDs of the behaviours its subtree nodes inline, every one reached, in the order first met. |

```rust
/// A loaded behaviour.
pub struct BehaviourInfo {
    /// What AiAgent.behaviour takes.
    pub behaviour: Behaviour,
    /// Its name.
    pub name: String,
    /// tree or machine.
    pub kind: String,
    /// A machine's states, by index (AiAgent.state).
    pub states: List<String>,
    /// Its nodes' names, by index (AiAgent.node).
    pub nodes: List<String>,
    /// Its declared blackboard keys (its subtrees' too).
    pub keys: List<String>,
    /// Canonical IDs of the behaviours its subtree nodes inline, every one reached, in the order first met.
    pub subtrees: List<String>,
}
```

<sub>Module `ai` line 184</sub>
