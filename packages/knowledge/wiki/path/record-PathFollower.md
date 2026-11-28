<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`path`](../path.md) · [index](../index.md)

<a id="record-PathFollower"></a>

### `og.PathFollower` (component)

Moves the entity along a path at `speed`, by the engine's og.path system after the game's systems and before physics: og.Transform.position is the path's point at `distance` plus `offset` (in the path's frame with align, else in world axes). Advanced by scaled time (slow motion, hit stop). The distance is the component's own field, so a snapshot, a restore and the world hash carry it, and writing it moves the entity there.

Token `og.PathFollower`, registered under the schema name `og.PathFollower`; its value type is `PathFollower`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `path` | `Path` | `0` | — | — | — | The path (og.path.create or og.path.find); 0 does nothing. |
| `speed` | `number` | `1` | — | `mps` | tunable | Metres per second along the path; negative goes backwards. |
| `distance` | `number` | `0` | — | `m` | — | How far along the path it is, from its start; written every tick, set it to place the entity. |
| `loop` | `boolean` | `true` | — | — | — | Wrap at the end (and the start, going backwards); otherwise stop there and set `finished`. |
| `align` | `boolean` | `false` | — | — | — | Turn og.Transform.quaternion to face along the tangent: the entity's forward (+Z) along it and +Y the path's up. For a camera riding the path, sample it and use og.transform.lookAt. |
| `offset` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Added to the path's point: along the path's right, up and backward axes with align, else world x, y and z. |
| `playing` | `boolean` | `true` | — | — | — | Moves while true. |
| `finished` | `boolean` | `false` | — | — | read only | Written: a path without loop reached its end. |

```rust
/// Moves the entity along a path at `speed`, by the engine's og.path system after the game's systems and before physics: og.Transform.position is the path's point at `distance` plus `offset` (in the path's frame with align, else in world axes). Advanced by scaled time (slow motion, hit stop). The distance is the component's own field, so a snapshot, a restore and the world hash carry it, and writing it moves the entity there.
#[og::component]
pub struct PathFollower {
    /// The path (og.path.create or og.path.find); 0 does nothing.
    pub path: Path,
    /// Metres per second along the path; negative goes backwards.
    #[og::default(1)]
    #[og::unit(mps)]
    #[og::tunable]
    pub speed: f32,
    /// How far along the path it is, from its start; written every tick, set it to place the entity.
    #[og::unit(m)]
    pub distance: f32,
    /// Wrap at the end (and the start, going backwards); otherwise stop there and set `finished`.
    #[og::default(true)]
    pub r#loop: bool,
    /// Turn og.Transform.quaternion to face along the tangent: the entity's forward (+Z) along it and +Y the path's up. For a camera riding the path, sample it and use og.transform.lookAt.
    pub align: bool,
    /// Added to the path's point: along the path's right, up and backward axes with align, else world x, y and z.
    #[og::unit(m)]
    pub offset: Vector3,
    /// Moves while true.
    #[og::default(true)]
    pub playing: bool,
    /// Written: a path without loop reached its end.
    #[og::readonly]
    pub finished: bool,
}
```

<sub>Module `path` line 67</sub>
