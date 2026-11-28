<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`loading`](../loading.md) · [index](../index.md)

<a id="fn-done"></a>

### `og.loading.done`

The game's loading is done: a `page` screen uncovers the canvas, the page hears `og:loaded`, and with `game` the play gate (if any) shows. Call it once og.loading.idle is true, so the first frame shown draws the whole scene. Calling it again does nothing.

```ts
og.loading.done(world: World): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `Result<void>`.

Binding symbol `og_loading_done` · publish builds: kept

```rust
/// The game's loading is done: a `page` screen uncovers the canvas, the page hears `og:loaded`, and with `game` the play gate (if any) shows. Call it once og.loading.idle is true, so the first frame shown draws the whole scene. Calling it again does nothing.
pub fn done(
    /// The world.
    world: World,
) -> Result<Void> {
}
```

<sub>Module `loading` line 57</sub>
