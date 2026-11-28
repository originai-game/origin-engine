<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="fn-scope"></a>

### `og.ui.scope`

The entry to named svelte/store-compatible presentation data. Rust owns the values and the dependency graph. See docs/ui.md for a worked example.

```ts
og.ui.scope(world: World, id: string): UiScope
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the presentation checkpoint. |
| `id` | `string` | no | An explicit, nonempty stable scope name. |

**Returns** `UiScope`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The entry to named svelte/store-compatible presentation data. Rust owns the values and the dependency graph. See docs/ui.md for a worked example.
#[og::host(false)]
pub fn scope(
    /// The world that owns the presentation checkpoint.
    world: World,
    /// An explicit, nonempty stable scope name.
    id: String,
) -> UiScope {
}
```

<sub>Module `ui` line 690</sub>
