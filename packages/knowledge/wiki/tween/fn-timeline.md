<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="fn-timeline"></a>

### `og.tween.timeline`

A GSAP timeline: tweens, calls, labels and nested timelines placed on its own clock, played, paused, reversed and sought as one. It starts playing in this tick's og.tween run unless paused.

Also known as: gsap.timeline, GSAP timeline, tween sequence, stagger, keyframes, choreography, DOTween Sequence

```ts
og.tween.timeline(world: World, desc?: TimelineDesc): TweenTimeline
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `desc` | `TimelineDesc` | yes | Defaults, repeat, yoyo, paused, callbacks. |

**Returns** `TweenTimeline`: Refused settings are reported in its `error`; it still answers the timeline.

Binding symbol `og_tween_timeline` · publish builds: kept

```rust
/// A GSAP timeline: tweens, calls, labels and nested timelines placed on its own clock, played, paused, reversed and sought as one. It starts playing in this tick's og.tween run unless paused.
#[og::aliases(
    "gsap.timeline, GSAP timeline, tween sequence, stagger, keyframes, choreography, DOTween Sequence"
)]
#[og::returns("Refused settings are reported in its `error`; it still answers the timeline.")]
pub fn timeline(
    /// The world.
    world: World,
    /// Defaults, repeat, yoyo, paused, callbacks.
    #[og::optional]
    desc: TimelineDesc,
) -> TweenTimeline {
}
```

<sub>Module `tween` line 553</sub>
