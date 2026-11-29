<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ai`](../ai.md) · [index](../index.md)

<a id="type-AiDescription"></a>

### `AiDescription` (struct)

What an agent is doing.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `behaviour` | `string` | `""` | — | — | — | Its behaviour's name. |
| `kind` | `string` | `""` | — | — | — | tree or machine. |
| `state` | `string` | `""` | — | — | — | A machine's state (empty for a tree). |
| `node` | `string` | `""` | — | — | — | The node it ran last, such as `chase`. |
| `path` | `string` | `""` | — | — | — | The path to it from the root, such as `ReactiveFallback > ReactiveSequence chase > chase`. |
| `status` | `string` | `""` | — | — | — | running, success or failure. |
| `blackboard` | `WireValue` | `null` | — | — | — | Its blackboard, keys to numbers, booleans, points and entity handles. |
| `sees` | `boolean` | `false` | — | — | — | It sees its target. |
| `target` | `Entity` | `0` | — | — | — | Its target (0: none). |

```rust
/// What an agent is doing.
pub struct AiDescription {
    /// Its behaviour's name.
    pub behaviour: String,
    /// tree or machine.
    pub kind: String,
    /// A machine's state (empty for a tree).
    pub state: String,
    /// The node it ran last, such as `chase`.
    pub node: String,
    /// The path to it from the root, such as `ReactiveFallback > ReactiveSequence chase > chase`.
    pub path: String,
    /// running, success or failure.
    pub status: String,
    /// Its blackboard, keys to numbers, booleans, points and entity handles.
    pub blackboard: WireValue,
    /// It sees its target.
    pub sees: bool,
    /// Its target (0: none).
    pub target: Entity,
}
```

<sub>Module `ai` line 217</sub>
