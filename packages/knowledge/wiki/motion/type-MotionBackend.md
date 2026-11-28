<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="type-MotionBackend"></a>

### `MotionBackend` (enum)

Where the motion model runs.

A string: one of the variants below. The zero value is `"none"`.

| Variant | Doc |
|---|---|
| `"none"` | Nowhere yet: the weights are not resident (still loading, or failed: MotionCapabilities.reason says why); agents draw og.anim's pose. |
| `"gpu"` | On the GPU beside the renderer (the default): a result is applied when it comes back. |
| `"cpu"` | On the CPU across the lanes (the opt-in): each generation spread over the ticks before it is due. |

```rust
/// Where the motion model runs.
pub enum MotionBackend {
    /// Nowhere yet: the weights are not resident (still loading, or failed: MotionCapabilities.reason says why); agents draw og.anim's pose.
    none,
    /// On the GPU beside the renderer (the default): a result is applied when it comes back.
    gpu,
    /// On the CPU across the lanes (the opt-in): each generation spread over the ticks before it is due.
    cpu,
}
```

<sub>Module `motion` line 39</sub>
