<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-LookInfo"></a>

### `LookInfo` (struct)

A loaded look: where it came from and what applying it sets.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `look` | `Look` | `0` | — | — | — | Its handle. |
| `path` | `string` | `""` | — | — | — | Its asset id. |
| `name` | `string` | `""` | — | — | — | Its name (the declaration's `name`, else its content stem). |
| `extends` | `readonly string[]` | `[]` | — | — | — | The looks it builds on, nearest first: asset ids under assets/ and built-in preset slugs. |
| `mood` | `string \| null` | `null` | — | — | — | The mood it is drawn in (bright, dark, warm, cold, soft or high-contrast): a preset's own, or the one the game's look asked for, whose layer the cook laid over the preset (docs/art.md §2.10); unset for a look that names none. |
| `resources` | `readonly string[]` | `[]` | — | — | — | The resources it sets, by IDL name (RenderSettings, PostEffects, Stylise, MaterialStyle, Fog, Sky, Environment, and the art contract's ArtPalette, ArtPixels, ArtTexels, ArtShape, ArtLine, ArtMotion, ArtCamera). Applying it replaces each whole. |
| `style` | `Style \| null` | `null` | — | — | — | The UI style its `ui` line names (a game's own or a built-in by slug), loaded with it; applying the look configures the UI with it. |
| `antialias` | `Antialias \| null` | `null` | — | — | — | The antialiasing it asks for. GameDesc.look's is the renderer's when GameDesc.render leaves antialias out; a running renderer keeps its method. |

```rust
/// A loaded look: where it came from and what applying it sets.
pub struct LookInfo {
    /// Its handle.
    pub look: Look,
    /// Its asset id.
    pub path: String,
    /// Its name (the declaration's `name`, else its content stem).
    pub name: String,
    /// The looks it builds on, nearest first: asset ids under assets/ and built-in preset slugs.
    pub extends: List<String>,
    /// The mood it is drawn in (bright, dark, warm, cold, soft or high-contrast): a preset's own, or the one the game's look asked for, whose layer the cook laid over the preset (docs/art.md §2.10); unset for a look that names none.
    pub mood: Option<String>,
    /// The resources it sets, by IDL name (RenderSettings, PostEffects, Stylise, MaterialStyle, Fog, Sky, Environment, and the art contract's ArtPalette, ArtPixels, ArtTexels, ArtShape, ArtLine, ArtMotion, ArtCamera). Applying it replaces each whole.
    pub resources: List<String>,
    /// The UI style its `ui` line names (a game's own or a built-in by slug), loaded with it; applying the look configures the UI with it.
    pub style: Option<Style>,
    /// The antialiasing it asks for. GameDesc.look's is the renderer's when GameDesc.render leaves antialias out; a running renderer keeps its method.
    pub antialias: Option<Antialias>,
}
```

<sub>Module `render` line 2351</sub>
