<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-ClipAsset"></a>

### `ClipAsset` (handle)

An animation clip, resampled at the cook's rate, with its markers.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// An animation clip, resampled at the cook's rate, with its markers.
#[og::handle]
pub struct ClipAsset;
```

<sub>Module `anim` line 25</sub>
