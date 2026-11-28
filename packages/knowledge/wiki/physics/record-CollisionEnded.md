<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-CollisionEnded"></a>

### `og.CollisionEnded` (event)

Two solid colliders stopped touching, or one of them went away.

Token `og.CollisionEnded`, registered under the schema name `og.CollisionEnded`; its value type is `CollisionEnded`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `a` | `Entity` | `0` | — | — | — | The entity with the lower id. |
| `b` | `Entity` | `0` | — | — | — | The entity with the higher id. |

```rust
/// Two solid colliders stopped touching, or one of them went away.
#[og::event]
pub struct CollisionEnded {
    /// The entity with the lower id.
    pub a: Entity,
    /// The entity with the higher id.
    pub b: Entity,
}
```

<sub>Module `physics` line 368</sub>
