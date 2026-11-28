<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="type-AssertOrigin"></a>

### `AssertOrigin` (enum)

Who declared an assertion.

A string: one of the variants below. The zero value is `"game"`.

| Variant | Doc |
|---|---|
| `"game"` | The game's og.assert calls. |
| `"default"` | The engine's default invariants from reflection. |
| `"playtest"` | A playtest's `invariant:` steps (PlaytestDesc.invariants). |

```rust
/// Who declared an assertion.
pub enum AssertOrigin {
    /// The game's og.assert calls.
    game,
    /// The engine's default invariants from reflection.
    default,
    /// A playtest's `invariant:` steps (PlaytestDesc.invariants).
    playtest,
}
```

<sub>Module `assert` line 39</sub>
