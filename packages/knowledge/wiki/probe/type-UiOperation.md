<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-UiOperation"></a>

### `UiOperation` (struct)

The ui operation's payload.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `within` | `string` | `""` | — | — | optional | A selector whose subtree alone is listed; absent is the whole tree. |

```rust
/// The ui operation's payload.
pub struct UiOperation {
    /// A selector whose subtree alone is listed; absent is the whole tree.
    #[og::optional]
    pub within: String,
}
```

<sub>Module `probe` line 211</sub>
