<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="type-Tween"></a>

### `Tween` (handle)

A running tween or group.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A running tween or group.
#[og::handle]
pub struct Tween;
```

<sub>Module `tween` line 6</sub>
