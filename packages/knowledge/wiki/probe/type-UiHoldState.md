<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-UiHoldState"></a>

### `UiHoldState` (struct)

A control's hold-to-confirm timing, in UI presentation time.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `duration` | `number` | `0` | — | — | — | Seconds needed to confirm. |
| `progress` | `number` | `0` | — | — | — | Fraction completed, 0 to 1; zero at rest and after release. |
| `active` | `boolean` | `false` | — | — | — | A pointer, confirm key or assistive activation currently holds it. |

```rust
/// A control's hold-to-confirm timing, in UI presentation time.
pub struct UiHoldState {
    /// Seconds needed to confirm.
    pub duration: f32,
    /// Fraction completed, 0 to 1; zero at rest and after release.
    pub progress: f32,
    /// A pointer, confirm key or assistive activation currently holds it.
    pub active: bool,
}
```

<sub>Module `probe` line 277</sub>
