<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="fn-fracture"></a>

### `og.destruction.fracture`

Break every bond of a destructible at once (this tick, as damage): its anchored chunks stay, the rest fall.

```ts
og.destruction.fracture(world: World, entity: Entity): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | An entity with og.Destructible. |

**Returns** `Result<void>`: Refused for an entity without one.

Binding symbol `og_destruction_fracture` · publish builds: kept

```rust
/// Break every bond of a destructible at once (this tick, as damage): its anchored chunks stay, the rest fall.
#[og::returns("Refused for an entity without one.")]
pub fn fracture(
    /// The world.
    world: World,
    /// An entity with og.Destructible.
    entity: Entity,
) -> Result<Void> {
}
```

<sub>Module `destruction` line 359</sub>
