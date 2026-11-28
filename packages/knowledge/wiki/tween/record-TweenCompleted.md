<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="record-TweenCompleted"></a>

### `og.TweenCompleted` (event)

A tween or group ended on its own (read in the tick after).

Token `og.TweenCompleted`, registered under the schema name `og.TweenCompleted`; its value type is `TweenCompleted`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tween` | `Tween` | `0` | — | — | — | The handle og.tween.to, sequence, parallel, squash or flash answered. |
| `entity` | `Entity` | `0` | — | — | — | The entity of its (first) tween. |
| `tag` | `number` | `0` | — | — | — | Its tag. |

```rust
/// A tween or group ended on its own (read in the tick after).
#[og::event]
pub struct TweenCompleted {
    /// The handle og.tween.to, sequence, parallel, squash or flash answered.
    pub tween: Tween,
    /// The entity of its (first) tween.
    pub entity: Entity,
    /// Its tag.
    pub tag: u32,
}
```

<sub>Module `tween` line 175</sub>
