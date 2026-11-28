<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`timeline`](../timeline.md) · [index](../index.md)

<a id="type-TimelineAsset"></a>

### `TimelineAsset` (handle)

A loaded timeline: its tracks, paths, sounds and clips.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A loaded timeline: its tracks, paths, sounds and clips.
#[og::handle]
pub struct TimelineAsset;
```

<sub>Module `timeline` line 5</sub>
