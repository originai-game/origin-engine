<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`loading`](../loading.md) · [index](../index.md)

<a id="fn-status"></a>

### `og.loading.status`

The screen, the last stage reported and whether loading is done.

```ts
og.loading.status(world: World): LoadingStatus
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `LoadingStatus`.

Binding symbol `og_loading_status` · publish builds: kept

```rust
/// The screen, the last stage reported and whether loading is done.
pub fn status(
    /// The world.
    world: World,
) -> LoadingStatus {
}
```

<sub>Module `loading` line 71</sub>
