<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tilemap`](../tilemap.md) · [index](../index.md)

<a id="type-TilemapAsset"></a>

### `TilemapAsset` (handle)

A loaded map: its layers, tilesets and objects.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A loaded map: its layers, tilesets and objects.
#[og::handle]
pub struct TilemapAsset;
```

<sub>Module `tilemap` line 9</sub>
