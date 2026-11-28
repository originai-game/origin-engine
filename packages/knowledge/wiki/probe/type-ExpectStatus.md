<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ExpectStatus"></a>

### `ExpectStatus` (enum)

How an expectation came out.

A string: one of the variants below. The zero value is `"pass"`.

| Variant | Doc |
|---|---|
| `"pass"` | It held. |
| `"fail"` | It did not: the result carries the tick and the observed value. |
| `"unchecked"` | It reads a frame and the host has no renderer. |

```rust
/// How an expectation came out.
pub enum ExpectStatus {
    /// It held.
    pass,
    /// It did not: the result carries the tick and the observed value.
    fail,
    /// It reads a frame and the host has no renderer.
    unchecked,
}
```

<sub>Module `probe` line 1024</sub>
