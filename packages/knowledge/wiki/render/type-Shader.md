<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-Shader"></a>

### `Shader` (handle)

A material shader from og.load.shader (a `file.shader` declaration): WGSL hooks of the lit shader, or with `mode full` its own vertex and fragment entries, and the parameters they read.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A material shader from og.load.shader (a `file.shader` declaration): WGSL hooks of the lit shader, or with `mode full` its own vertex and fragment entries, and the parameters they read.
#[og::handle]
pub struct Shader;
```

<sub>Module `render` line 3461</sub>
