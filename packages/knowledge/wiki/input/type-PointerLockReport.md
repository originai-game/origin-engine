<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-PointerLockReport"></a>

### `PointerLockReport` (struct)

The host reports whether the pointer is locked to the play surface now: the web shell sends one from the page's pointerlockchange, and a playtest can send its own; og.PointerLock.locked follows it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `locked` | `boolean` | `false` | — | — | — | Locked now (true) or unlocked (false). |

```rust
/// The host reports whether the pointer is locked to the play surface now: the web shell sends one from the page's pointerlockchange, and a playtest can send its own; og.PointerLock.locked follows it.
pub struct PointerLockReport {
    /// Locked now (true) or unlocked (false).
    pub locked: bool,
}
```

<sub>Module `input` line 918</sub>
