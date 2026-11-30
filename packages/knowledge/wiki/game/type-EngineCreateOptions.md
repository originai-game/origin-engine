<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EngineCreateOptions"></a>

### `EngineCreateOptions` (struct)

Host startup options, transported as OGWire on every host.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seed` | `number` | `0` | — | — | optional | Replay override of the game's seed. |
| `root` | `string` | `""` | — | — | — | Project directory or URL base. |
| `content` | `string` | `""` | — | — | — | Content catalogue directory or URL base. |
| `contentLater` | `boolean` | `false` | — | — | — | The host will provide the content base after startup. |
| `project` | `ProjectStartup` | `{}` | — | — | optional | Checked project startup data. |
| `deferStart` | `boolean` | `false` | — | — | — | Run start at the first tick boundary after renderer attachment. |
| `locale` | `string` | `""` | — | — | — | Requested locale. |
| `a11y` | `boolean` | `false` | — | — | — | Mirror accessibility changes in frame answers. |

```rust
/// Host startup options, transported as OGWire on every host.
#[og::strict]
pub struct EngineCreateOptions {
    /// Replay override of the game's seed.
    #[og::optional]
    pub seed: u32,
    /// Project directory or URL base.
    pub root: String,
    /// Content catalogue directory or URL base.
    pub content: String,
    /// The host will provide the content base after startup.
    pub contentLater: bool,
    /// Checked project startup data.
    #[og::optional]
    pub project: ProjectStartup,
    /// Run start at the first tick boundary after renderer attachment.
    pub deferStart: bool,
    /// Requested locale.
    pub locale: String,
    /// Mirror accessibility changes in frame answers.
    pub a11y: bool,
}
```

<sub>Module `game` line 14</sub>
