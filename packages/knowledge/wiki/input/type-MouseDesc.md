<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-MouseDesc"></a>

### `MouseDesc` (desc struct)

How the host reads the mouse while the pointer is locked (og.PointerLock): the player's setting, kept by the game with its settings (og.platform.saveSettings). Host only: none of it is world state.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `raw` | `boolean` | `true` | — | — | — | Raw input: ask the browser for the mouse's movement without the OS's pointer acceleration (requestPointerLock with unadjustedMovement); where it refuses, the lock is the plain one (MouseInfo.rawUnsupported). Takes effect at the next lock. |

```rust
/// How the host reads the mouse while the pointer is locked (og.PointerLock): the player's setting, kept by the game with its settings (og.platform.saveSettings). Host only: none of it is world state.
#[og::desc]
pub struct MouseDesc {
    /// Raw input: ask the browser for the mouse's movement without the OS's pointer acceleration (requestPointerLock with unadjustedMovement); where it refuses, the lock is the plain one (MouseInfo.rawUnsupported). Takes effect at the next lock.
    #[og::default(true)]
    pub raw: bool,
}
```

<sub>Module `input` line 334</sub>
