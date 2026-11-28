<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-Look"></a>

### `Look` (handle)

A cooked file.look TypeScript declaration loaded by canonical content ID: the frame's whole art direction as data, applied with og.render.applyLook.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A cooked file.look TypeScript declaration loaded by canonical content ID: the frame's whole art direction as data, applied with og.render.applyLook.
#[og::handle]
pub struct Look;
```

<sub>Module `render` line 1840</sub>
