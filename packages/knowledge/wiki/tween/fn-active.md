<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="fn-active"></a>

### `og.tween.active`

Whether a tween is still running.

```ts
og.tween.active(world: World, tween: Tween): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `tween` | `Tween` | no | The handle. |

**Returns** `boolean`.

Binding symbol `og_tween_active` · publish builds: kept

```rust
/// Whether a tween is still running.
pub fn active(
    /// The world.
    world: World,
    /// The handle.
    tween: Tween,
) -> bool {
}
```

<sub>Module `tween` line 588</sub>
