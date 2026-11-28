<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="type-MotionPresentationState"></a>

### `MotionPresentationState` (enum)

Presentation progress, dependent on GPU timing, never simulation state.

A string: one of the variants below. The zero value is `"loading"`.

| Variant | Doc |
|---|---|
| `"loading"` | Waiting for the model or renderer. |
| `"warming"` | Weights are resident; this agent has no generated palette yet. |
| `"ready"` | Generated frames and their palette are ready for the current rendered frame; authored fallback never counts. |
| `"failed"` | Loading, inference or this agent's retarget failed; reason explains why. |

```rust
/// Presentation progress, dependent on GPU timing, never simulation state.
pub enum MotionPresentationState {
    /// Waiting for the model or renderer.
    loading,
    /// Weights are resident; this agent has no generated palette yet.
    warming,
    /// Generated frames and their palette are ready for the current rendered frame; authored fallback never counts.
    ready,
    /// Loading, inference or this agent's retarget failed; reason explains why.
    failed,
}
```

<sub>Module `motion` line 261</sub>
