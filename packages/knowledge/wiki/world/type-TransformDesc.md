<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-TransformDesc"></a>

### `TransformDesc` (desc struct)

How SaveEdit.transform writes what it returns.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `into` | `string` | `""` | — | — | — | The type to write the results as, one this build declares; empty: the type itself. |

```rust
/// How SaveEdit.transform writes what it returns.
#[og::desc]
pub struct TransformDesc {
    /// The type to write the results as, one this build declares; empty: the type itself.
    pub into: String,
}
```

<sub>Module `world` line 76</sub>
