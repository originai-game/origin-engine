<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-layout"></a>

### `og.load.layout`

Load a cooked declarative UI layout (`file.layout` or built-in `@layouts/<slug>`) for UiDesc.layout. The cook validates every field and flattens `extends` into a native binary payload. Loaded once per ID.

```ts
og.load.layout(world: World, path: string): Result<Layout>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose UI uses it. |
| `path` | `string` | no | The exact canonical layout ID, such as base/ui/hud or @layouts/standard. |

**Returns** `Result<Layout>`: Refused if the exact ID is absent, is not a native layout, or its native fields fail validation.

Binding symbol `og_load_layout` · publish builds: kept

```rust
/// Load a cooked declarative UI layout (`file.layout` or built-in `@layouts/<slug>`) for UiDesc.layout. The cook validates every field and flattens `extends` into a native binary payload. Loaded once per ID.
#[og::returns(
    "Refused if the exact ID is absent, is not a native layout, or its native fields fail validation."
)]
pub fn layout(
    /// The world whose UI uses it.
    world: World,
    /// The exact canonical layout ID, such as base/ui/hud or @layouts/standard.
    path: String,
) -> Result<Layout> {
}
```

<sub>Module `load` line 577</sub>
