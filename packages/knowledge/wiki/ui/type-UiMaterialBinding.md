<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiMaterialBinding"></a>

### `UiMaterialBinding` (struct)

A loaded custom UI material and its explicit parameter overrides.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shader` | `UiMaterial` | `0` | — | — | — | A loaded UiMaterial handle. |
| `params` | `Readonly<Record<string, number \| readonly number[]>>` | `{}` | — | — | optional | Named finite scalars or vectors; omitted parameters use tuned defaults. |

```rust
/// A loaded custom UI material and its explicit parameter overrides.
pub struct UiMaterialBinding {
    /// A loaded UiMaterial handle.
    pub shader: UiMaterial,
    /// Named finite scalars or vectors; omitted parameters use tuned defaults.
    #[og::optional]
    pub params: Map<OneOf<f64, List<f64>>>,
}
```

<sub>Module `ui` line 794</sub>
