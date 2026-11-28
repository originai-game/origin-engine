<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-Navigation"></a>

### `Navigation` (handle)

A grid, a navmesh or a flow field agents plan on.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A grid, a navmesh or a flow field agents plan on.
#[og::handle]
pub struct Navigation;
```

<sub>Module `nav` line 5</sub>
