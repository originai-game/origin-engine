<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ai`](../ai.md) · [index](../index.md)

<a id="fn-get"></a>

### `og.ai.get`

A blackboard value of an agent as of its last think.

```ts
og.ai.get(world: World, entity: Entity, key: string): WireValue
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The agent. |
| `key` | `string` | no | The key. |

**Returns** `WireValue`: A number, a boolean, a point `{x, y, z}`, an entity handle, or null for an unknown key or an agent that has not thought.

Binding symbol `og_ai_get` · publish builds: kept

```rust
/// A blackboard value of an agent as of its last think.
#[og::returns(
    "A number, a boolean, a point `{x, y, z}`, an entity handle, or null for an unknown key or an agent that has not thought."
)]
pub fn get(
    /// The world.
    world: World,
    /// The agent.
    entity: Entity,
    /// The key.
    key: String,
) -> WireValue {
}
```

<sub>Module `ai` line 260</sub>
