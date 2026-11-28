<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="fn-capabilities"></a>

### `og.motion.capabilities`

Where the model runs: gpu (or cpu with the opt-in) once its weights are resident, none before (loading) or when they failed to load. Asking starts the load when no agent has yet.

```ts
og.motion.capabilities(world: World): MotionCapabilities
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `MotionCapabilities`: Never refused.

Binding symbol `og_motion_capabilities` · publish builds: kept

```rust
/// Where the model runs: gpu (or cpu with the opt-in) once its weights are resident, none before (loading) or when they failed to load. Asking starts the load when no agent has yet.
#[og::returns("Never refused.")]
pub fn capabilities(
    /// The world.
    world: World,
) -> MotionCapabilities {
}
```

<sub>Module `motion` line 408</sub>
