<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`destruction`](../destruction.md) · [index](../index.md)

<a id="record-Fractured"></a>

### `og.Fractured` (event)

An island of chunks broke loose from a destructible during the tick (or the destructible shattered): read the tick after, for its sound, its camera shake, its score. Sent in the order the islands broke.

Token `og.Fractured`, registered under the schema name `og.Fractured`; its value type is `Fractured`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The og.Destructible. |
| `body` | `Entity` | `0` | — | — | — | The island's body: the entity with its og.RigidBody. |
| `chunks` | `number` | `0` | — | — | — | Its chunks. |
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `world` | Where it broke: the centre of its broken bonds. |
| `volume` | `number` | `0` | — | `m3` | — | Its volume. |
| `mass` | `number` | `0` | — | `kg` | — | Its mass. |
| `cause` | `number` | `0` | — | — | — | What broke it: one of the CAUSE_* codes. |

```rust
/// An island of chunks broke loose from a destructible during the tick (or the destructible shattered): read the tick after, for its sound, its camera shake, its score. Sent in the order the islands broke.
#[og::event]
#[og::split(destruction3d, physics)]
pub struct Fractured {
    /// The og.Destructible.
    pub entity: Entity,
    /// The island's body: the entity with its og.RigidBody.
    pub body: Entity,
    /// Its chunks.
    pub chunks: u32,
    /// Where it broke: the centre of its broken bonds.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// Its volume.
    #[og::unit(m3)]
    pub volume: f32,
    /// Its mass.
    #[og::unit(kg)]
    pub mass: f32,
    /// What broke it: one of the CAUSE_* codes.
    pub cause: u32,
}
```

<sub>Module `destruction` line 160</sub>
