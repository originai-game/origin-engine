<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-Rig2D"></a>

### `Rig2D` (handle)

A native 2D rig from a checked file.rig2d TS declaration: bones, slots, attachments, constraints, skins, child armatures and clips, loaded by canonical content ID through og.load.rig2d.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A native 2D rig from a checked file.rig2d TS declaration: bones, slots, attachments, constraints, skins, child armatures and clips, loaded by canonical content ID through og.load.rig2d.
#[og::handle]
pub struct Rig2D;
```

<sub>Module `anim` line 1164</sub>
