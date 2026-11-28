<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shared`](../shared.md) · [index](../index.md)

<a id="type-SharedJoinDesc"></a>

### `SharedJoinDesc` (desc struct)

Which world to join (og.shared.join).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `world` | `string` | `"main"` | — | — | — | The world's name on the server (at most 64 of letters, digits, `.`, `_` and `-`). |

```rust
/// Which world to join (og.shared.join).
#[og::desc]
pub struct SharedJoinDesc {
    /// The world's name on the server (at most 64 of letters, digits, `.`, `_` and `-`).
    #[og::default("main")]
    pub world: String,
}
```

<sub>Module `shared` line 204</sub>
