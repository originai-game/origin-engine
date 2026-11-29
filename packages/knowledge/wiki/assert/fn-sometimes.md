<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="fn-sometimes"></a>

### `og.assert.sometimes`

The condition holds on at least one call in the run; one that never held is listed as uncovered when the run ends.

```ts
og.assert.sometimes(condition: boolean, name: string, details?: WireValue | null): void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `condition` | `boolean` | no | What must hold at least once. |
| `name` | `string` | no | What it means: `boss reaches phase 2`. |
| `details` | `WireValue \| null` | yes | Values worth seeing at the first time it holds. |

**Returns** `void`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The condition holds on at least one call in the run; one that never held is listed as uncovered when the run ends.
#[og::host(false)]
pub fn sometimes(
    /// What must hold at least once.
    condition: bool,
    /// What it means: `boss reaches phase 2`.
    name: String,
    /// Values worth seeing at the first time it holds.
    #[og::optional]
    details: Option<WireValue>,
) {
}
```

<sub>Module `assert` line 248</sub>
