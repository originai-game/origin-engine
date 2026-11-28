<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-Lut"></a>

### `Lut` (handle)

A colour lookup table for PostEffects.lut, from og.load.lut (a `.cube` file).

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A colour lookup table for PostEffects.lut, from og.load.lut (a `.cube` file).
#[og::handle]
pub struct Lut;
```

<sub>Module `render` line 1138</sub>
