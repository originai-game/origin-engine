<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="fn-setFlowTargets"></a>

### `og.nav.setFlowTargets`

Move a flow field's targets (rebuilds it).

```ts
og.nav.setFlowTargets(world: World, field: Navigation, targets: readonly Vector3[]): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `field` | `Navigation` | no | The flow field. |
| `targets` | `readonly Vector3[]` | no | The new targets. |

**Returns** `Result<void>`: Refused for an unknown flow field.

Binding symbol `og_nav_set_flow_targets` · publish builds: kept

```rust
/// Move a flow field's targets (rebuilds it).
#[og::returns("Refused for an unknown flow field.")]
pub fn setFlowTargets(
    /// The world.
    world: World,
    /// The flow field.
    field: Navigation,
    /// The new targets.
    targets: List<Vector3>,
) -> Result<Void> {
}
```

<sub>Module `nav` line 646</sub>
