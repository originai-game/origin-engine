<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`vfx`](../vfx.md) · [index](../index.md)

<a id="type-VfxAsset"></a>

### `VfxAsset` (handle)

A loaded composed effect (og.load.vfx): its elements and the emitters, effect materials, meshes, textures and sounds they name.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A loaded composed effect (og.load.vfx): its elements and the emitters, effect materials, meshes, textures and sounds they name.
#[og::handle]
pub struct VfxAsset;
```

<sub>Module `vfx` line 5</sub>
