<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`scene`](../scene.md) · [index](../index.md)

<a id="record-SceneChanged"></a>

### `og.SceneChanged` (event)

A scene change was put in place: sent as the tick starts, before any system runs, with the previous scene's entities despawned and the new one's spawned.

Token `og.SceneChanged`, registered under the schema name `og.SceneChanged`; its value type is `SceneChanged`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `scene` | `Asset` | `0` | — | — | — | The scene now in place. |
| `previous` | `Asset` | `0` | — | — | — | The scene it replaced (0: the boot scene). |
| `root` | `Entity` | `0` | — | — | — | The root the new scene's entities are under. |
| `entities` | `number` | `0` | — | — | — | How many entities it spawned. |

```rust
/// A scene change was put in place: sent as the tick starts, before any system runs, with the previous scene's entities despawned and the new one's spawned.
#[og::event]
pub struct SceneChanged {
    /// The scene now in place.
    pub scene: Asset,
    /// The scene it replaced (0: the boot scene).
    pub previous: Asset,
    /// The root the new scene's entities are under.
    pub root: Entity,
    /// How many entities it spawned.
    pub entities: u32,
}
```

<sub>Module `scene` line 22</sub>
