<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-RumbleDesc"></a>

### `RumbleDesc` (desc struct)

A rumble of a pad's motors: output for the host, never world state (a replay does not repeat it).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `pad` | `number` | `-1` | -1 … 7 | — | — | The pad, 0 to 7; -1 every connected pad. |
| `low` | `number` | `0` | 0 … 1 | `ratio` | — | The heavy (low-frequency) motor. |
| `high` | `number` | `0` | 0 … 1 | `ratio` | — | The light (high-frequency) motor. |
| `ms` | `number` | `200` | ≥ 0 | `ms` | — | How long; 0 stops the pad's rumble. |

```rust
/// A rumble of a pad's motors: output for the host, never world state (a replay does not repeat it).
#[og::desc]
pub struct RumbleDesc {
    /// The pad, 0 to 7; -1 every connected pad.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(7)]
    pub pad: i32,
    /// The heavy (low-frequency) motor.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub low: f32,
    /// The light (high-frequency) motor.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub high: f32,
    /// How long; 0 stops the pad's rumble.
    #[og::default(200)]
    #[og::min(0)]
    #[og::unit(ms)]
    pub ms: f32,
}
```

<sub>Module `input` line 372</sub>
