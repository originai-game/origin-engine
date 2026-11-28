<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="type-MotionCapabilities"></a>

### `MotionCapabilities` (struct)

Where the motion model runs and what it knows. Presentation: a frame's answer, not the tick's; never branch the simulation on it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `backend` | `MotionBackend` | `"none"` | — | — | — | gpu (or cpu with the opt-in) once the weights are resident; none before, or when they failed. |
| `reason` | `string` | `""` | — | — | — | Why the backend is none: loading, the reason a load failed, or no GPU adapter (empty otherwise). |
| `modelBytes` | `number` | `0` | — | `bytes` | — | The size of cooked/motion/model.ogb, once read (0 before). |

```rust
/// Where the motion model runs and what it knows. Presentation: a frame's answer, not the tick's; never branch the simulation on it.
pub struct MotionCapabilities {
    /// gpu (or cpu with the opt-in) once the weights are resident; none before, or when they failed.
    pub backend: MotionBackend,
    /// Why the backend is none: loading, the reason a load failed, or no GPU adapter (empty otherwise).
    pub reason: String,
    /// The size of cooked/motion/model.ogb, once read (0 before).
    #[og::unit(bytes)]
    pub modelBytes: f64,
}
```

<sub>Module `motion` line 281</sub>
