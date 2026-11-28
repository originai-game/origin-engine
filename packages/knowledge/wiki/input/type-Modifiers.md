<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-Modifiers"></a>

### `Modifiers` (struct)

Modifier keys held during a key event.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `alt` | `boolean` | `false` | — | — | — | Alt or Option. |
| `control` | `boolean` | `false` | — | — | — | Control. |
| `platform` | `boolean` | `false` | — | — | — | Command on macOS, the Windows key on Windows. |
| `shift` | `boolean` | `false` | — | — | — | Shift. |

```rust
/// Modifier keys held during a key event.
pub struct Modifiers {
    /// Alt or Option.
    pub alt: bool,
    /// Control.
    pub control: bool,
    /// Command on macOS, the Windows key on Windows.
    pub platform: bool,
    /// Shift.
    pub shift: bool,
}
```

<sub>Module `input` line 834</sub>
