<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`commands`](../commands.md) · [index](../index.md)

<a id="type-CommandDesc"></a>

### `CommandDesc` (desc struct)

How a registered action describes itself in `og run --help` and the wiki.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `usage` | `string` | `""` | — | — | — | The argument form, such as `<count>`. |
| `doc` | `string` | `""` | — | — | — | One sentence on what it does. |

```rust
/// How a registered action describes itself in `og run --help` and the wiki.
#[og::desc]
pub struct CommandDesc {
    /// The argument form, such as `<count>`.
    pub usage: String,
    /// One sentence on what it does.
    pub doc: String,
}
```

<sub>Module `commands` line 94</sub>
