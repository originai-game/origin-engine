<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="type-InstanceSet"></a>

### `InstanceSet` (handle)

A cooked instance set: the copies a TS file.scatter places, 32 bytes each (og.procgen.place's layout), loaded with the scene that names it. og.TerrainScatter draws its instances of one kind and og.Collider stands a shape at each.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A cooked instance set: the copies a TS file.scatter places, 32 bytes each (og.procgen.place's layout), loaded with the scene that names it. og.TerrainScatter draws its instances of one kind and og.Collider stands a shape at each.
#[og::handle]
pub struct InstanceSet;
```

<sub>Module `terrain` line 26</sub>
