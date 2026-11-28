<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="type-TerrainData"></a>

### `TerrainData` (handle)

A loaded terrain: its heights, control map and layers.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A loaded terrain: its heights, control map and layers.
#[og::handle]
pub struct TerrainData;
```

<sub>Module `terrain` line 18</sub>
