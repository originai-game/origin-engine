<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-FlipMode"></a>

### `FlipMode` (enum)

How a flipbook clip runs past its last frame.

A string: one of the variants below. The zero value is `"loop"`.

| Variant | Doc |
|---|---|
| `"loop"` | Back to the first frame. |
| `"pingPong"` | Back and forth, without repeating the end frames. |
| `"once"` | Hold the last frame and set Flipbook.finished. |

```rust
/// How a flipbook clip runs past its last frame.
pub enum FlipMode {
    /// Back to the first frame.
    r#loop,
    /// Back and forth, without repeating the end frames.
    pingPong,
    /// Hold the last frame and set Flipbook.finished.
    once,
}
```

<sub>Module `anim` line 1043</sub>
