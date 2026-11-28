<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="type-TweenGroupDesc"></a>

### `TweenGroupDesc` (desc struct)

How a sequence or parallel group runs.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `repeat` | `number` | `0` | ≥ -1 | — | — | Extra runs of the whole group: 0 once, -1 forever; each run replays the spans its tweens resolved in the first. |
| `unscaled` | `boolean` | `false` | — | — | — | Advance by real ticks, ignoring Time.scale and hit stop. |
| `tag` | `number` | `0` | — | — | — | A number of yours, carried by og.TweenCompleted. |

```rust
/// How a sequence or parallel group runs.
#[og::desc]
pub struct TweenGroupDesc {
    /// Extra runs of the whole group: 0 once, -1 forever; each run replays the spans its tweens resolved in the first.
    #[og::min(-1)]
    pub repeat: i32,
    /// Advance by real ticks, ignoring Time.scale and hit stop.
    pub unscaled: bool,
    /// A number of yours, carried by og.TweenCompleted.
    pub tag: u32,
}
```

<sub>Module `tween` line 163</sub>
