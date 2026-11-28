<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="type-Ease"></a>

### `Ease` (enum)

An easing curve from the start (0) to the end (1). In starts slow, out ends slow, inOut both. back overshoots, elastic rings, bounce bounces at the end.

A string: one of the variants below. The zero value is `"power1.out"`.

| Variant | Doc |
|---|---|
| `"power1.out"` | Gentle ease out: the default for most motion. |
| `"none"` | Constant speed: scrolling, timers, colour cycles. |
| `"power1.in"` | Gentle ease in. |
| `"power1.inOut"` | Gentle in and out. |
| `"power2.in"` | Ease in. |
| `"power2.out"` | Ease out: UI sliding in, things settling. |
| `"power2.inOut"` | In and out: camera moves, deliberate motion. |
| `"power3.in"` | Strong ease in. |
| `"power3.out"` | Strong ease out. |
| `"power3.inOut"` | Strong in and out. |
| `"expo.in"` | Exponential ease in: things falling away, warp-outs. |
| `"expo.out"` | Exponential ease out: snappy arrivals. |
| `"expo.inOut"` | Exponential in and out. |
| `"back.in"` | Pulls back first, then goes: anticipation. |
| `"back.out"` | Overshoots, then settles: pops, squash recovery, buttons. |
| `"back.inOut"` | Pulls back and overshoots. |
| `"elastic.in"` | Rings before leaving. |
| `"elastic.out"` | Rings after arriving: springy, cartoon impacts. |
| `"elastic.inOut"` | Rings at both ends. |
| `"bounce.in"` | Bounces before leaving. |
| `"bounce.out"` | Bounces at the end: drops, landings. |
| `"bounce.inOut"` | Bounces at both ends. |
| `cubic-bezier(${string})` | Four finite controls x1,y1,x2,y2; x1 and x2 must be in [0,1]. Validated by the shared timing parser. |
| `steps(${string})` | Positive integer count and optional start/end/jump-start/jump-end/jump-none/jump-both; jump-none requires count > 1. Discrete jumps, not interpolated ramps. |

```rust
/// An easing curve from the start (0) to the end (1). In starts slow, out ends slow, inOut both. back overshoots, elastic rings, bounce bounces at the end.
pub enum Ease {
    /// Gentle ease out: the default for most motion.
    #[og::name("power1.out")]
    Power1Out,
    /// Constant speed: scrolling, timers, colour cycles.
    none,
    /// Gentle ease in.
    #[og::name("power1.in")]
    Power1In,
    /// Gentle in and out.
    #[og::name("power1.inOut")]
    Power1InOut,
    /// Ease in.
    #[og::name("power2.in")]
    Power2In,
    /// Ease out: UI sliding in, things settling.
    #[og::name("power2.out")]
    Power2Out,
    /// In and out: camera moves, deliberate motion.
    #[og::name("power2.inOut")]
    Power2InOut,
    /// Strong ease in.
    #[og::name("power3.in")]
    Power3In,
    /// Strong ease out.
    #[og::name("power3.out")]
    Power3Out,
    /// Strong in and out.
    #[og::name("power3.inOut")]
    Power3InOut,
    /// Exponential ease in: things falling away, warp-outs.
    #[og::name("expo.in")]
    ExpoIn,
    /// Exponential ease out: snappy arrivals.
    #[og::name("expo.out")]
    ExpoOut,
    /// Exponential in and out.
    #[og::name("expo.inOut")]
    ExpoInOut,
    /// Pulls back first, then goes: anticipation.
    #[og::name("back.in")]
    BackIn,
    /// Overshoots, then settles: pops, squash recovery, buttons.
    #[og::name("back.out")]
    BackOut,
    /// Pulls back and overshoots.
    #[og::name("back.inOut")]
    BackInOut,
    /// Rings before leaving.
    #[og::name("elastic.in")]
    ElasticIn,
    /// Rings after arriving: springy, cartoon impacts.
    #[og::name("elastic.out")]
    ElasticOut,
    /// Rings at both ends.
    #[og::name("elastic.inOut")]
    ElasticInOut,
    /// Bounces before leaving.
    #[og::name("bounce.in")]
    BounceIn,
    /// Bounces at the end: drops, landings.
    #[og::name("bounce.out")]
    BounceOut,
    /// Bounces at both ends.
    #[og::name("bounce.inOut")]
    BounceInOut,
    /// Four finite controls x1,y1,x2,y2; x1 and x2 must be in [0,1]. Validated by the shared timing parser.
    #[og::pattern("cubic-bezier(${string})")]
    Pattern0,
    /// Positive integer count and optional start/end/jump-start/jump-end/jump-none/jump-both; jump-none requires count > 1. Discrete jumps, not interpolated ramps.
    #[og::pattern("steps(${string})")]
    Pattern1,
}
```

<sub>Module `tween` line 14</sub>
