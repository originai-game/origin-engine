<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-RenderTarget"></a>

### `RenderTarget` (handle)

A texture a camera draws into (og.render.renderTarget), as three.js WebGLRenderTarget.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A texture a camera draws into (og.render.renderTarget), as three.js WebGLRenderTarget.
#[og::handle]
pub struct RenderTarget;
```

<sub>Module `render` line 4795</sub>
