<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="fn-hasIcon"></a>

### `og.ui.hasIcon`

Whether the icon atlas has an icon of this name (components draw a fallback otherwise).

```ts
og.ui.hasIcon(name: string): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The icon's name. |

**Returns** `boolean`.

Binding symbol `og_ui_has_icon` · publish builds: kept

```rust
/// Whether the icon atlas has an icon of this name (components draw a fallback otherwise).
pub fn hasIcon(
    /// The icon's name.
    name: String,
) -> bool {
}
```

<sub>Module `ui` line 383</sub>
