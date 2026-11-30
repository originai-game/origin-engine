<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-Breakpoint"></a>

### `Breakpoint` (enum)

The play surface's size class.

A string: one of the variants below. The zero value is `"desktop"`.

| Variant | Doc |
|---|---|
| `"desktop"` | 1024 CSS px wide or more, the shorter side 600 or more. |
| `"tablet"` | The shorter side 600 or more, under 1024 wide. |
| `"phoneLandscape"` | The shorter side under 600, wider than tall. |
| `"phonePortrait"` | The shorter side under 600, taller than wide. |

```rust
/// The play surface's size class.
pub enum Breakpoint {
    /// 1024 CSS px wide or more, the shorter side 600 or more.
    desktop,
    /// The shorter side 600 or more, under 1024 wide.
    tablet,
    /// The shorter side under 600, wider than tall.
    phoneLandscape,
    /// The shorter side under 600, taller than wide.
    phonePortrait,
}
```

<sub>Module `ui` line 448</sub>
