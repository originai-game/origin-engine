<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-ProjectStartup"></a>

### `ProjectStartup` (struct)

Checked project.ts startup data for CreateOptions.project on both hosts. Not project source text or the full manifest. Omitted simulation fields retain GameDesc defaults; conflicting explicit values refuse creation.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | 1 … 240 | — | optional | Fixed ticks per second, 1 to 240. |
| `seed` | `number` | `0` | — | — | optional | The project's deterministic seed; CreateOptions.seed is a separate replay override. |
| `scenes` | `Readonly<Record<string, string>>` | `{}` | — | — | optional | Startup scene names to physical cooked IDs, resolved by og inspect project from checked project refs; no scene contents or pack assembly. |
| `scene` | `string` | `""` | — | — | optional | Initial scene name. |
| `look` | `string` | `""` | — | — | optional | The look's physical cooked ID, resolved by og inspect project from its checked project ref. |
| `ui` | `ProjectStartupUi` | `{}` | — | — | optional | The UI's pack and seeds; omitted means the default pack in its own colours. |
| `saveVersion` | `number` | `0` | ≥ 1 | — | optional | The game's save version, at least 1. |
| `loading` | `LoadingScreen` | `"engine"` | — | — | optional | Who draws the loader; omitted means engine. |
| `flow` | `ProjectStartupFlow` | `{ dialogue: "" }` | — | — | optional | Dialogue to start before GameDesc.start. |
| `profile` | `ProjectProfile` | `"3d"` | — | — | optional | Normalized profile; omitted means 3d. Tools always emit this field. |

```rust
/// Checked project.ts startup data for CreateOptions.project on both hosts. Not project source text or the full manifest. Omitted simulation fields retain GameDesc defaults; conflicting explicit values refuse creation.
#[og::strict]
pub struct ProjectStartup {
    /// Fixed ticks per second, 1 to 240.
    #[og::min(1)]
    #[og::max(240)]
    #[og::optional]
    pub tick: u32,
    /// The project's deterministic seed; CreateOptions.seed is a separate replay override.
    #[og::optional]
    pub seed: u32,
    /// Startup scene names to physical cooked IDs, resolved by og inspect project from checked project refs; no scene contents or pack assembly.
    #[og::optional]
    pub scenes: Map<String>,
    /// Initial scene name.
    #[og::optional]
    pub scene: String,
    /// The look's physical cooked ID, resolved by og inspect project from its checked project ref.
    #[og::optional]
    pub look: String,
    /// The UI's pack and seeds; omitted means the default pack in its own colours.
    #[og::optional]
    pub ui: ProjectStartupUi,
    /// The game's save version, at least 1.
    #[og::min(1)]
    #[og::optional]
    pub saveVersion: u32,
    /// Who draws the loader; omitted means engine.
    #[og::optional]
    pub loading: LoadingScreen,
    /// Dialogue to start before GameDesc.start.
    #[og::optional]
    pub flow: ProjectStartupFlow,
    /// Normalized profile; omitted means 3d. Tools always emit this field.
    #[og::optional]
    pub profile: ProjectProfile,
}
```

<sub>Module `game` line 454</sub>
