<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiMaterial"></a>

### `UiMaterial` (handle)

A custom UI material resource (a `file.uiMaterial` declaration) from og.load.uiMaterial.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A custom UI material resource (a `file.uiMaterial` declaration) from og.load.uiMaterial.
#[og::handle]
pub struct UiMaterial;
```

<sub>Module `ui` line 595</sub>
