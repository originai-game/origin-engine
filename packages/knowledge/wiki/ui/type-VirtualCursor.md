<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-VirtualCursor"></a>

### `VirtualCursor` (struct)

Where a pad's virtual cursor is.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | `cssPx` | — | Its x, from the surface's left. |
| `y` | `number` | `0` | — | `cssPx` | — | Its y, from the surface's top. |
| `shown` | `boolean` | `false` | — | — | — | It is shown: the stick moved it since the real pointer last moved. |

```rust
/// Where a pad's virtual cursor is.
pub struct VirtualCursor {
    /// Its x, from the surface's left.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Its y, from the surface's top.
    #[og::unit(cssPx)]
    pub y: f32,
    /// It is shown: the stick moved it since the real pointer last moved.
    pub shown: bool,
}
```

<sub>Module `ui` line 433</sub>
