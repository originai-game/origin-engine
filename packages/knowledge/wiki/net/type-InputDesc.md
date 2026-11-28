<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`net`](../net.md) · [index](../index.md)

<a id="type-InputDesc"></a>

### `InputDesc` (desc struct)

This peer's player's input: og.PlayerInput's fields but `player` and `tick`.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `buttons` | `number` | `0` | — | — | — | The buttons held, one bit each. |
| `x` | `number` | `0` | — | — | — | The move axis, -1 to 1. |
| `y` | `number` | `0` | — | — | — | The move axis, -1 to 1. |
| `aimX` | `number` | `0` | — | — | — | A second axis. |
| `aimY` | `number` | `0` | — | — | — | A second axis. |

```rust
/// This peer's player's input: og.PlayerInput's fields but `player` and `tick`.
#[og::desc]
pub struct InputDesc {
    /// The buttons held, one bit each.
    pub buttons: u32,
    /// The move axis, -1 to 1.
    pub x: f32,
    /// The move axis, -1 to 1.
    pub y: f32,
    /// A second axis.
    pub aimX: f32,
    /// A second axis.
    pub aimY: f32,
}
```

<sub>Module `net` line 143</sub>
