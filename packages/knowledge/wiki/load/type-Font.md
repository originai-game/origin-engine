<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-Font"></a>

### `Font` (handle)

A cooked font: its file, which text is laid out and rastered from at the size it is drawn, or an icon set.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A cooked font: its file, which text is laid out and rastered from at the size it is drawn, or an icon set.
#[og::handle]
pub struct Font;
```

<sub>Module `load` line 37</sub>
