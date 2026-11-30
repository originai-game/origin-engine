<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-CatalogEntry"></a>

### `CatalogEntry` (desc struct)

A file of a content catalog's version: what og.load.data reads. A catalog is this game's content, published by its host in immutable versions; its content base is the host's (og run --content, the page's), never game code's.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `catalog` | `string` | `""` | — | — | — | The catalog, as the game names it (`world`): 1 to 64 of letters, digits, `.`, `_` and `-`. |
| `version` | `string` | `""` | — | — | — | The version, as the host named it: 1 to 128 of letters, digits, `.`, `_` and `-`. |
| `path` | `string` | `""` | — | — | — | The file within the version, as its manifest lists it (`index/small/3/-2.json`): `/`-separated, no empty, `.` or `..` part. |

```rust
/// A file of a content catalog's version: what og.load.data reads. A catalog is this game's content, published by its host in immutable versions; its content base is the host's (og run --content, the page's), never game code's.
#[og::desc]
pub struct CatalogEntry {
    /// The catalog, as the game names it (`world`): 1 to 64 of letters, digits, `.`, `_` and `-`.
    pub catalog: String,
    /// The version, as the host named it: 1 to 128 of letters, digits, `.`, `_` and `-`.
    pub version: String,
    /// The file within the version, as its manifest lists it (`index/small/3/-2.json`): `/`-separated, no empty, `.` or `..` part.
    pub path: String,
}
```

<sub>Module `load` line 821</sub>
