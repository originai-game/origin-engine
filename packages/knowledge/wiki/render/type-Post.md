<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-Post"></a>

### `Post` (handle)

A custom post pass from og.load.post (a `file.post` declaration): a WGSL `post` function over the lit image and the parameters it reads.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A custom post pass from og.load.post (a `file.post` declaration): a WGSL `post` function over the lit image and the parameters it reads.
#[og::handle]
pub struct Post;
```

<sub>Module `render` line 4948</sub>
