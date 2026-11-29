<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="type-BackgroundFit"></a>

### `BackgroundFit` (enum)

How a camera or flow video plate fits the viewport.

A string: one of the variants below. The zero value is `"cover"`.

| Variant | Doc |
|---|---|
| `"cover"` | Crop to fill the whole viewport without letterboxing (default). |
| `"contain"` | Fit the whole picture inside the viewport with Camera.background bars. |

```rust
/// How a camera or flow video plate fits the viewport.
pub enum BackgroundFit {
    /// Crop to fill the whole viewport without letterboxing (default).
    cover,
    /// Fit the whole picture inside the viewport with Camera.background bars.
    contain,
}
```

<sub>Module `camera` line 5</sub>
