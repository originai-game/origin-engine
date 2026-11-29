<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-PostError"></a>

### `PostError` (struct)

A custom post pass the device failed to compile.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `post` | `Post` | `0` | — | — | — | The pass. |
| `message` | `string` | `""` | — | — | — | The device's message. |

```rust
/// A custom post pass the device failed to compile.
pub struct PostError {
    /// The pass.
    pub post: Post,
    /// The device's message.
    pub message: String,
}
```

<sub>Module `render` line 4970</sub>
