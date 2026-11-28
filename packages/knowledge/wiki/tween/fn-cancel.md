<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="fn-cancel"></a>

### `og.tween.cancel`

Stop a tween where it is (no event).

Also known as: stop tween, kill tween

```ts
og.tween.cancel(world: World, tween: Tween): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `tween` | `Tween` | no | The handle. |

**Returns** `boolean`: False when it was not running.

Binding symbol `og_tween_cancel` · publish builds: kept

```rust
/// Stop a tween where it is (no event).
#[og::aliases("stop tween, kill tween")]
#[og::returns("False when it was not running.")]
pub fn cancel(
    /// The world.
    world: World,
    /// The handle.
    tween: Tween,
) -> bool {
}
```

<sub>Module `tween` line 567</sub>
