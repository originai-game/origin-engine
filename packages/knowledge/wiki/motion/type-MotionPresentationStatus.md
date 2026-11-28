<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="type-MotionPresentationStatus"></a>

### `MotionPresentationStatus` (struct)

Visual readiness only, outside snapshots and hashes.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `state` | `MotionPresentationState` | `"loading"` | — | — | — | The agent's presentation progress. |
| `reason` | `string` | `""` | — | — | — | Why it is loading, warming or failed; empty when ready. |

```rust
/// Visual readiness only, outside snapshots and hashes.
pub struct MotionPresentationStatus {
    /// The agent's presentation progress.
    pub state: MotionPresentationState,
    /// Why it is loading, warming or failed; empty when ready.
    pub reason: String,
}
```

<sub>Module `motion` line 273</sub>
