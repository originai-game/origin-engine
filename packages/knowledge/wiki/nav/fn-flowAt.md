<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="fn-flowAt"></a>

### `og.nav.flowAt`

The direction a flow field gives at a point (unit length, or zero at a target or where nothing is reachable).

```ts
og.nav.flowAt(world: World, field: Navigation, point: Vector3): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `field` | `Navigation` | no | The flow field. |
| `point` | `Vector3` | no | A world point. |

**Returns** `Vector3`.

Binding symbol `og_nav_flow_at` · publish builds: kept

```rust
/// The direction a flow field gives at a point (unit length, or zero at a target or where nothing is reachable).
pub fn flowAt(
    /// The world.
    world: World,
    /// The flow field.
    field: Navigation,
    /// A world point.
    point: Vector3,
) -> Vector3 {
}
```

<sub>Module `nav` line 658</sub>
