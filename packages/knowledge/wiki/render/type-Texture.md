<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-Texture"></a>

### `Texture` (handle)

A cooked texture.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A cooked texture.
#[og::handle]
pub struct Texture;
```

<sub>Module `render` line 39</sub>
