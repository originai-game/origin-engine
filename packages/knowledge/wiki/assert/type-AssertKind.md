<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="type-AssertKind"></a>

### `AssertKind` (enum)

What an assertion asks.

A string: one of the variants below. The zero value is `"always"`.

| Variant | Doc |
|---|---|
| `"always"` | Its condition holds on every call: a false one is a violation. |
| `"sometimes"` | Its condition holds on at least one call in the run. |
| `"reachable"` | It runs at least once in the run. |
| `"unreachable"` | It never runs: a call is a violation. |
| `"each"` | Its condition holds once for each distinct key it was called with. |

```rust
/// What an assertion asks.
pub enum AssertKind {
    /// Its condition holds on every call: a false one is a violation.
    always,
    /// Its condition holds on at least one call in the run.
    sometimes,
    /// It runs at least once in the run.
    reachable,
    /// It never runs: a call is a violation.
    unreachable,
    /// Its condition holds once for each distinct key it was called with.
    each,
}
```

<sub>Module `assert` line 5</sub>
