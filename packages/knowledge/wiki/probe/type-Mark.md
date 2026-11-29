<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-Mark"></a>

### `Mark` (struct)

One numbered box of a marked capture (Set-of-Mark): what it is and where a person would change it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `n` | `number` | `0` | — | — | — | Its number on the image, from 1. |
| `kind` | `string` | `""` | — | — | — | `ui` for a UI element, `entity` for a scene entity. |
| `id` | `string` | `""` | — | — | — | The element's id, or the entity's probe id. |
| `path` | `string` | `""` | — | — | — | The element's full path (as dump_ui, pickUi and touch_move_to name it), or the entity's probe id. |
| `what` | `string` | `""` | — | — | — | The element's kind (`button`, `label`, a kit's own), or what draws the entity (describe's labels, comma-separated). |
| `text` | `string` | `""` | — | — | — | The text the element shows, or the entity's name; empty for none. |
| `rect` | `MarkRect` | `{ x: 0, y: 0, width: 0, height: 0 }` | — | — | — | Its box on the image. |
| `point` | `ScreenPoint` | `{ x: 0, y: 0 }` | — | — | — | A point of the play surface on it, for pick, pickUi or touch_move_to: the element's centre, or a visible point of the entity (describe's point). |
| `source` | `string \| null` | `null` | — | — | — | Where a person would change it: the document line that built the element (`ui/shop.tsx:42`), the TS scene declaration (`content/scenes/main.ts:12`), or the TypeScript line that spawned it (SpawnDesc.source); null for code-built UI, and for spawned entities in a publish build. |
| `part` | `string \| null` | `null` | — | — | — | The style part the element is drawn as (`Button.base[primary]`); null for an entity or an element no style dresses. |
| `rule` | `UiPickRule \| null` | `null` | — | — | — | The most specific style rule that dresses the element; null when none does. |
| `depth` | `number \| null` | `null` | — | `m` | — | The entity's distance from the camera to its nearest visible point; null for an element. |

```rust
/// One numbered box of a marked capture (Set-of-Mark): what it is and where a person would change it.
pub struct Mark {
    /// Its number on the image, from 1.
    pub n: u32,
    /// `ui` for a UI element, `entity` for a scene entity.
    pub kind: String,
    /// The element's id, or the entity's probe id.
    pub id: String,
    /// The element's full path (as dump_ui, pickUi and touch_move_to name it), or the entity's probe id.
    pub path: String,
    /// The element's kind (`button`, `label`, a kit's own), or what draws the entity (describe's labels, comma-separated).
    pub what: String,
    /// The text the element shows, or the entity's name; empty for none.
    pub text: String,
    /// Its box on the image.
    pub rect: MarkRect,
    /// A point of the play surface on it, for pick, pickUi or touch_move_to: the element's centre, or a visible point of the entity (describe's point).
    pub point: ScreenPoint,
    /// Where a person would change it: the document line that built the element (`ui/shop.tsx:42`), the TS scene declaration (`content/scenes/main.ts:12`), or the TypeScript line that spawned it (SpawnDesc.source); null for code-built UI, and for spawned entities in a publish build.
    pub source: Option<String>,
    /// The style part the element is drawn as (`Button.base[primary]`); null for an entity or an element no style dresses.
    pub part: Option<String>,
    /// The most specific style rule that dresses the element; null when none does.
    pub rule: Option<UiPickRule>,
    /// The entity's distance from the camera to its nearest visible point; null for an element.
    #[og::unit(m)]
    pub depth: Option<f32>,
}
```

<sub>Module `probe` line 474</sub>
