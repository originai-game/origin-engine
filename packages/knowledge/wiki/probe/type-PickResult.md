<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-PickResult"></a>

### `PickResult` (struct)

What a screen point resolved to in the scene.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `string` | `""` | — | — | — | The probe id of the entity under the point. |
| `world` | `[number, number] \| [number, number, number]` | — | — | — | — | Where the pick landed in world space: two components in the 2D profile, three in 3D; nothing pads a plane with an unmeasured zero. |
| `source` | `string \| null` | `null` | — | — | — | Where a person would change it: the TS scene declaration (`content/scenes/main.ts:12`), or the TypeScript line that spawned it (`src/enemies.ts:42`, SpawnDesc.source; none in a publish build). Computed declarations report the nearest captured source expression. |
| `ui` | `UiPickElement` | `{ id: "", path: "", kind: "", text: "", rect: { x: 0, y: 0, width: 0, height: 0 }, layer: null, source: null, part: null, rule: null, rules: [] }` | — | — | optional | The UI element over the point, as pickUi answers: what the player sees there instead of the entity. |

```rust
/// What a screen point resolved to in the scene.
pub struct PickResult {
    /// The probe id of the entity under the point.
    pub entity: String,
    /// Where the pick landed in world space: two components in the 2D profile, three in 3D; nothing pads a plane with an unmeasured zero.
    pub world: OneOf<Array<f32, 2>, Array<f32, 3>>,
    /// Where a person would change it: the TS scene declaration (`content/scenes/main.ts:12`), or the TypeScript line that spawned it (`src/enemies.ts:42`, SpawnDesc.source; none in a publish build). Computed declarations report the nearest captured source expression.
    pub source: Option<String>,
    /// The UI element over the point, as pickUi answers: what the player sees there instead of the entity.
    #[og::optional]
    pub ui: UiPickElement,
}
```

<sub>Module `probe` line 19</sub>
