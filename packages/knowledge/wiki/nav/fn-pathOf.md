<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="fn-pathOf"></a>

### `og.nav.pathOf`

The path an agent follows now (its corners from where it planned), for debugging and playtests; `dump_nav:<entity>` writes the same.

```ts
og.nav.pathOf(world: World, entity: Entity): NavPath | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | An entity with an og.NavAgent. |

**Returns** `NavPath | null`: Null for an entity that has not planned.

Binding symbol `og_nav_path_of` · publish builds: kept

```rust
/// The path an agent follows now (its corners from where it planned), for debugging and playtests; `dump_nav:<entity>` writes the same.
#[og::returns("Null for an entity that has not planned.")]
pub fn pathOf(
    /// The world.
    world: World,
    /// An entity with an og.NavAgent.
    entity: Entity,
) -> Option<NavPath> {
}
```

<sub>Module `nav` line 798</sub>
