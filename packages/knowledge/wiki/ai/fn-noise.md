<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ai`](../ai.md) · [index](../index.md)

<a id="fn-noise"></a>

### `og.ai.noise`

Make a noise agents may hear next tick (a gunshot, a door, a thrown stone).

```ts
og.ai.noise(world: World, desc?: NoiseDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `NoiseDesc` | yes | Where and how loud. |

**Returns** `Result<void>`: Refused for a world without og.ai.

Binding symbol `og_ai_noise` · publish builds: kept

```rust
/// Make a noise agents may hear next tick (a gunshot, a door, a thrown stone).
#[og::returns("Refused for a world without og.ai.")]
pub fn noise(
    /// The world.
    world: World,
    /// Where and how loud.
    desc: NoiseDesc,
) -> Result<Void> {
}
```

<sub>Module `ai` line 315</sub>
