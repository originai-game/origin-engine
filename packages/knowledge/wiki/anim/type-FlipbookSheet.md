<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-FlipbookSheet"></a>

### `FlipbookSheet` (handle)

A sprite sheet's native frames and clips, including checked file.vfx2d recipe output, from og.load.flipbook.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A sprite sheet's native frames and clips, including checked file.vfx2d recipe output, from og.load.flipbook.
#[og::handle]
pub struct FlipbookSheet;
```

<sub>Module `anim` line 1035</sub>
