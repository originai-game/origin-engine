<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-Layout"></a>

### `Layout` (handle)

A cooked UI layout: declarative screen arrangements, HUD docking slots, density and breakpoint overrides, for og.ui.configure.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A cooked UI layout: declarative screen arrangements, HUD docking slots, density and breakpoint overrides, for og.ui.configure.
#[og::handle]
pub struct Layout;
```

<sub>Module `load` line 49</sub>
