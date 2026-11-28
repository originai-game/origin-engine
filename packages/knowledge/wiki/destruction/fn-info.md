<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="fn-info"></a>

### `og.destruction.info`

How much of a destructible stands. From a system, declare read access to og.Model.

```ts
og.destruction.info(world: World, entity: Entity): Result<DestructibleInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | An entity with og.Destructible. |

**Returns** `Result<DestructibleInfo>`: Refused for an entity without one, or one whose model is not loaded or has no fracture.

Binding symbol `og_destruction_info` · publish builds: kept

```rust
/// How much of a destructible stands. From a system, declare read access to og.Model.
#[og::returns(
    "Refused for an entity without one, or one whose model is not loaded or has no fracture."
)]
pub fn info(
    /// The world.
    world: World,
    /// An entity with og.Destructible.
    entity: Entity,
) -> Result<DestructibleInfo> {
}
```

<sub>Module `destruction` line 369</sub>
