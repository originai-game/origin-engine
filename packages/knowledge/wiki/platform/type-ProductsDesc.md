<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-ProductsDesc"></a>

### `ProductsDesc` (desc struct)

Which products to describe.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ids` | `readonly string[]` | `[]` | — | — | — | Product ids as the game's store lists them (1 to 64 of letters, digits, `.`, `_` and `-`), at most 100; empty: every product the game sells. |

```rust
/// Which products to describe.
#[og::desc]
pub struct ProductsDesc {
    /// Product ids as the game's store lists them (1 to 64 of letters, digits, `.`, `_` and `-`), at most 100; empty: every product the game sells.
    pub ids: List<String>,
}
```

<sub>Module `platform` line 455</sub>
