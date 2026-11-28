<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-ParticleEmitter"></a>

### `ParticleEmitter` (handle)

A particle emitter asset for ParticleSystem.emitter, from og.load.emitter (a `file.particles` declaration).

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A particle emitter asset for ParticleSystem.emitter, from og.load.emitter (a `file.particles` declaration).
#[og::handle]
pub struct ParticleEmitter;
```

<sub>Module `render` line 1146</sub>
