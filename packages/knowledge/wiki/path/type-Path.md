<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`path`](../path.md) · [index](../index.md)

<a id="type-Path"></a>

### `Path` (handle)

A path: its points, kind and arc-length table.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A path: its points, kind and arc-length table.
#[og::handle]
pub struct Path;
```

<sub>Module `path` line 5</sub>
