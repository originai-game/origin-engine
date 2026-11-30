<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-prefab"></a>

### `og.load.prefab`

Load a cooked file.prefab declaration: one entity tree authored once and placed many times, docs/design.md §2.5. world.instantiate spawns it as it spawns a scene, its root under the desc's root entity, each entity unnamed (place a prefab many times without name clashes) and carrying an og.PrefabLink. A scene places one with an entity's prefab: ref('module/content-id'); the cook flattens it there.

```ts
og.load.prefab(world: World, path: string): Result<Asset>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the asset. |
| `path` | `string` | no | The prefab's canonical content id, such as `base/prefabs/crate`. |

**Returns** `Result<Asset>`: The prefab, or why not (not cooked, or not a prefab).

Binding symbol `og_load_prefab` · publish builds: kept

```rust
/// Load a cooked file.prefab declaration: one entity tree authored once and placed many times, docs/design.md §2.5. world.instantiate spawns it as it spawns a scene, its root under the desc's root entity, each entity unnamed (place a prefab many times without name clashes) and carrying an og.PrefabLink. A scene places one with an entity's prefab: ref('module/content-id'); the cook flattens it there.
#[og::returns("The prefab, or why not (not cooked, or not a prefab).")]
pub fn prefab(
    /// The world that owns the asset.
    world: World,
    /// The prefab's canonical content id, such as `base/prefabs/crate`.
    path: String,
) -> Result<Asset> {
}
```

<sub>Module `load` line 347</sub>
