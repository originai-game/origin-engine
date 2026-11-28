<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-inspect"></a>

### `og.flow.inspect`

Trigger an active `inspect` hotspot by id without cutting: marks it inspected and sends og.FlowInspected. Systems may call it.

```ts
og.flow.inspect(world: World, flow: Entity, hotspot: string): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `flow` | `Entity` | no | The flow. |
| `hotspot` | `string` | no | The hotspot's id. |

**Returns** `Result<void>`: Refused for an entity that is no flow, or an unknown/inactive inspect hotspot.

Binding symbol `og_flow_inspect` · publish builds: kept

```rust
/// Trigger an active `inspect` hotspot by id without cutting: marks it inspected and sends og.FlowInspected. Systems may call it.
#[og::returns("Refused for an entity that is no flow, or an unknown/inactive inspect hotspot.")]
pub fn inspect(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// The hotspot's id.
    hotspot: String,
) -> Result<Void> {
}
```

<sub>Module `flow` line 539</sub>
