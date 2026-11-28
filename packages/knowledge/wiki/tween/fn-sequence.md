<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="fn-sequence"></a>

### `og.tween.sequence`

Start tweens one after another (each with its own delay, duration and repeat); the time one leaves over goes to the next.

```ts
og.tween.sequence(world: World, steps: readonly TweenDesc[], desc?: TweenGroupDesc): Result<Tween>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `steps` | `readonly TweenDesc[]` | no | The tweens, in order. |
| `desc` | `TweenGroupDesc` | yes | Repeat, scaling and the tag. |

**Returns** `Result<Tween>`.

Binding symbol `og_tween_sequence` · publish builds: kept

```rust
/// Start tweens one after another (each with its own delay, duration and repeat); the time one leaves over goes to the next.
pub fn sequence(
    /// The world.
    world: World,
    /// The tweens, in order.
    steps: List<TweenDesc>,
    /// Repeat, scaling and the tag.
    #[og::optional]
    desc: TweenGroupDesc,
) -> Result<Tween> {
}
```

<sub>Module `tween` line 529</sub>
