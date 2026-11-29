<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ai`](../ai.md) · [index](../index.md)

<a id="fn-set"></a>

### `og.ai.set`

Set a blackboard value of an agent: a number, a boolean, a point `{x, y, z}` or an entity handle `{entity}`.

```ts
og.ai.set(world: World, entity: Entity, key: string, value: WireValue): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The agent. |
| `key` | `string` | no | The key; built-in keys are refused. |
| `value` | `WireValue` | no | The value. |

**Returns** `Result<void>`: Refused for an agent that has not thought yet, a built-in key or another kind of value.

Binding symbol `og_ai_set` · publish builds: kept

```rust
/// Set a blackboard value of an agent: a number, a boolean, a point `{x, y, z}` or an entity handle `{entity}`.
#[og::returns(
    "Refused for an agent that has not thought yet, a built-in key or another kind of value."
)]
pub fn set(
    /// The world.
    world: World,
    /// The agent.
    entity: Entity,
    /// The key; built-in keys are refused.
    key: String,
    /// The value.
    value: WireValue,
) -> Result<Void> {
}
```

<sub>Module `ai` line 274</sub>
