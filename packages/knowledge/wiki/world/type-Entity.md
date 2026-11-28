<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-Entity"></a>

### `Entity` (handle)

An entity: an index and a generation. The value is index + generation * 2^32, with the generation below 2^21, so it stays an exact JavaScript number.

Generations start at 1, so 0 is never a live entity.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// An entity: an index and a generation. The value is index + generation * 2^32, with the generation below 2^21, so it stays an exact JavaScript number.
/// Generations start at 1, so 0 is never a live entity.
#[og::handle]
pub struct Entity;
```

<sub>Module `world` line 5</sub>
