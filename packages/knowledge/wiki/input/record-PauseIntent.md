<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="record-PauseIntent"></a>

### `og.PauseIntent` (event)

An engine gameplay intent: apply scale at the next tick boundary. UI pause layers send this through the same recorded intent path as game controls.

Token `og.PauseIntent`, registered under the schema name `og.PauseIntent`; its value type is `PauseIntent`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `scale` | `number` | `0` | 0 … 10 | — | — | Simulation time scale; zero pauses. |

```rust
/// An engine gameplay intent: apply scale at the next tick boundary. UI pause layers send this through the same recorded intent path as game controls.
#[og::event]
pub struct PauseIntent {
    /// Simulation time scale; zero pauses.
    #[og::min(0)]
    #[og::max(10)]
    pub scale: f32,
}
```

<sub>Module `input` line 51</sub>
