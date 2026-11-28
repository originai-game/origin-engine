<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-Style"></a>

### `Style` (handle)

A cooked UI style: its values, atlas, fonts, icons and sounds loaded with it, for og.ui.configure.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A cooked UI style: its values, atlas, fonts, icons and sounds loaded with it, for og.ui.configure.
#[og::handle]
pub struct Style;
```

<sub>Module `load` line 45</sub>
