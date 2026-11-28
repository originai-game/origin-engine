<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="fn-squash"></a>

### `og.tween.squash`

Squash and stretch the entity's og.Transform.scale (cancels its earlier squash).

```ts
og.tween.squash(world: World, desc?: SquashDesc): Result<Tween>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `SquashDesc` | yes | The entity and the impact. |

**Returns** `Result<Tween>`: Refused for an entity without og.Transform.

Binding symbol `og_tween_squash` · publish builds: kept

```rust
/// Squash and stretch the entity's og.Transform.scale (cancels its earlier squash).
#[og::returns("Refused for an entity without og.Transform.")]
pub fn squash(
    /// The world.
    world: World,
    /// The entity and the impact.
    desc: SquashDesc,
) -> Result<Tween> {
}
```

<sub>Module `tween` line 597</sub>
