<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ai`](../ai.md) · [index](../index.md)

<a id="type-Behaviour"></a>

### `Behaviour` (handle)

A loaded behaviour tree or state machine.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A loaded behaviour tree or state machine.
#[og::handle]
pub struct Behaviour;
```

<sub>Module `ai` line 5</sub>
