<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-TextureArray"></a>

### `TextureArray` (handle)

A cooked texture array: same-sized layers uploaded as one 2D-array texture (og.load.textureArray).

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A cooked texture array: same-sized layers uploaded as one 2D-array texture (og.load.textureArray).
#[og::handle]
pub struct TextureArray;
```

<sub>Module `load` line 49</sub>
