<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-SpawnDesc"></a>

### `SpawnDesc` (desc struct)

How to spawn an entity. `{}` spawns an unnamed entity at the origin with a Transform.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | A unique name; the probe and the command channel address the entity by it. Empty leaves it unnamed. |
| `parent` | `Entity \| null` | `null` | — | — | — | The parent entity; the new entity's Transform is then relative to it. It gives the new entity an og.Parent, so inside a system og.Parent must be among the system's writes (as og.Transform must, unless `bare`). |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The initial Transform.position. |
| `quaternion` | `Quaternion` | `{ x: 0, y: 0, z: 0, w: 1 }` | — | — | — | The initial Transform.quaternion. |
| `scale` | `Vector3` | `{ x: 1, y: 1, z: 1 }` | — | — | — | The initial Transform.scale. |
| `bare` | `boolean` | `false` | — | — | — | Spawn without a Transform: a pure data entity. |
| `source` | `string` | `""` | — | — | — | Where a person would change it (`src/enemies.ts:42`), the probe's source of it (pick, marks). Outside a publish build (which keeps none) the runtime fills in the game line calling spawn (the first stack frame outside the engine and node_modules); a given value wins, so a helper may name its caller. |

```rust
/// How to spawn an entity. `{}` spawns an unnamed entity at the origin with a Transform.
#[og::desc]
pub struct SpawnDesc {
    /// A unique name; the probe and the command channel address the entity by it. Empty leaves it unnamed.
    pub name: String,
    /// The parent entity; the new entity's Transform is then relative to it. It gives the new entity an og.Parent, so inside a system og.Parent must be among the system's writes (as og.Transform must, unless `bare`).
    pub parent: Option<Entity>,
    /// The initial Transform.position.
    #[og::unit(m)]
    pub position: Vector3,
    /// The initial Transform.quaternion.
    pub quaternion: Quaternion,
    /// The initial Transform.scale.
    #[og::default(1, 1, 1)]
    pub scale: Vector3,
    /// Spawn without a Transform: a pure data entity.
    pub bare: bool,
    /// Where a person would change it (`src/enemies.ts:42`), the probe's source of it (pick, marks). Outside a publish build (which keeps none) the runtime fills in the game line calling spawn (the first stack frame outside the engine and node_modules); a given value wins, so a helper may name its caller.
    pub source: String,
}
```

<sub>Module `world` line 14</sub>
