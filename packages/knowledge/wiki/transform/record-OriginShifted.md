<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`transform`](../transform.md) · [index](../index.md)

<a id="record-OriginShifted"></a>

### `og.OriginShifted` (event)

og.WorldOrigin shifted the world as this tick started, before any system ran: every marked place moved by `delta`. Values a game keeps outside the marked fields (a world position in its own component, a key it set in an og.ai blackboard) are its own: add `delta` to them.

Token `og.OriginShifted`, registered under the schema name `og.OriginShifted`; its value type is `OriginShifted`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `delta` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `none` | How far every place moved (a whole multiple of og.WorldOrigin.step along each axis of its plane). |
| `x` | `number` | `0` | — | `m` | — | Where the zero is now in the world, along x (og.WorldOrigin.x). |
| `y` | `number` | `0` | — | `m` | — | Along y. |
| `z` | `number` | `0` | — | `m` | — | Along z. |

```rust
/// og.WorldOrigin shifted the world as this tick started, before any system ran: every marked place moved by `delta`. Values a game keeps outside the marked fields (a world position in its own component, a key it set in an og.ai blackboard) are its own: add `delta` to them.
#[og::event]
pub struct OriginShifted {
    /// How far every place moved (a whole multiple of og.WorldOrigin.step along each axis of its plane).
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub delta: Vector3,
    /// Where the zero is now in the world, along x (og.WorldOrigin.x).
    #[og::unit(m)]
    pub x: f64,
    /// Along y.
    #[og::unit(m)]
    pub y: f64,
    /// Along z.
    #[og::unit(m)]
    pub z: f64,
}
```

<sub>Module `transform` line 104</sub>
