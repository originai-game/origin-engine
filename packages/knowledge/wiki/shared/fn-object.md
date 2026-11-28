<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="fn-object"></a>

### `og.shared.object`

Which shared object an og.SharedObject entity is: its key and version. Null for an entity that is not one.

```ts
og.shared.object(world: World, entity: Entity): SharedObjectInfo | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The og.SharedObject entity. |

**Returns** `SharedObjectInfo | null`.

Binding symbol `og_shared_object` · publish builds: kept

```rust
/// Which shared object an og.SharedObject entity is: its key and version. Null for an entity that is not one.
pub fn object(
    /// The world.
    world: World,
    /// The og.SharedObject entity.
    entity: Entity,
) -> Option<SharedObjectInfo> {
}
```

<sub>Module `shared` line 361</sub>
