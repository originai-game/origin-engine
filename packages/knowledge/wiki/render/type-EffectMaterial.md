<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-EffectMaterial"></a>

### `EffectMaterial` (handle)

An effect material for og.Trail.effect and og.Beam.effect, from og.load.effect (a `file.effect` declaration).

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// An effect material for og.Trail.effect and og.Beam.effect, from og.load.effect (a `file.effect` declaration).
#[og::handle]
pub struct EffectMaterial;
```

<sub>Module `render` line 1150</sub>
