<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-Rig"></a>

### `Rig` (handle)

A humanoid map from og.load.rig (a checked file.rig TS declaration): the naming scheme a skeleton's node names follow, the standard bones it names outright and, with footHeight, how high its ankles stand above the ground.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A humanoid map from og.load.rig (a checked file.rig TS declaration): the naming scheme a skeleton's node names follow, the standard bones it names outright and, with footHeight, how high its ankles stand above the ground.
#[og::handle]
pub struct Rig;
```

<sub>Module `anim` line 939</sub>
