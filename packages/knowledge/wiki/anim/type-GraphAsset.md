<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-GraphAsset"></a>

### `GraphAsset` (handle)

A structured blend-tree graph whose clip references were resolved to clip handles.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A structured blend-tree graph whose clip references were resolved to clip handles.
#[og::handle]
pub struct GraphAsset;
```

<sub>Module `anim` line 29</sub>
