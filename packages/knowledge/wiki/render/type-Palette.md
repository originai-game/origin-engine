<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-Palette"></a>

### `Palette` (handle)

A colour palette for Stylise.palette, from og.load.palette (a `.hex` or GIMP `.gpl` file of up to 256 colours).

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A colour palette for Stylise.palette, from og.load.palette (a `.hex` or GIMP `.gpl` file of up to 256 colours).
#[og::handle]
pub struct Palette;
```

<sub>Module `render` line 1836</sub>
