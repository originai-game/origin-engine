<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-VectorArt"></a>

### `VectorArt` (handle)

A cooked SVG subset from a TS file.vector declaration, loaded by og.load.vector.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A cooked SVG subset from a TS file.vector declaration, loaded by og.load.vector.
#[og::handle]
pub struct VectorArt;
```

<sub>Module `ui` line 600</sub>
