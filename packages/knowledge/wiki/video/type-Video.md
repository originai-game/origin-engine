<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`video`](../video.md) · [index](../index.md)

<a id="type-Video"></a>

### `Video` (handle)

Cooked footage: its frames as a texture array, its sound (og.load.video).

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// Cooked footage: its frames as a texture array, its sound (og.load.video).
#[og::handle]
pub struct Video;
```

<sub>Module `video` line 5</sub>
