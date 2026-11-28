<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-Geometry"></a>

### `Geometry` (handle)

Vertex and index data, as three.js BufferGeometry. Comes from a loaded glTF.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// Vertex and index data, as three.js BufferGeometry. Comes from a loaded glTF.
#[og::handle]
pub struct Geometry;
```

<sub>Module `render` line 31</sub>
