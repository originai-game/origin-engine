<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-applyLook"></a>

### `og.render.applyLook`

Apply a look: every resource the look names is replaced whole (the fields it sets take its values, the rest the engine's defaults for the world's profile, so in 3D SSR and GI stay on unless it names them; PostEffects.flash and PostEffects.shakeTrauma keep theirs), and the UI is configured with its style, keeping the rest of the last UiDesc. Resources it does not name are left as they are. Inside a system, the system must declare those resources among its writes, except the art contract's, which are left as they are when undeclared. A look that switches the stylisation starts TAA's history over.

```ts
og.render.applyLook(world: World, look: Look): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose look changes. |
| `look` | `Look` | no | The look, from og.load.look. |

**Returns** `Result<void>`: Refused for a look not loaded in this world, one in a streaming group that is not resident (the reason names it), or a resource the system did not declare.

Binding symbol `og_render_apply_look` · publish builds: kept

```rust
/// Apply a look: every resource the look names is replaced whole (the fields it sets take its values, the rest the engine's defaults for the world's profile, so in 3D SSR and GI stay on unless it names them; PostEffects.flash and PostEffects.shakeTrauma keep theirs), and the UI is configured with its style, keeping the rest of the last UiDesc. Resources it does not name are left as they are. Inside a system, the system must declare those resources among its writes, except the art contract's, which are left as they are when undeclared. A look that switches the stylisation starts TAA's history over.
#[og::returns(
    "Refused for a look not loaded in this world, one in a streaming group that is not resident (the reason names it), or a resource the system did not declare."
)]
pub fn applyLook(
    /// The world whose look changes.
    world: World,
    /// The look, from og.load.look.
    look: Look,
) -> Result<Void> {
}
```

<sub>Module `render` line 3520</sub>
