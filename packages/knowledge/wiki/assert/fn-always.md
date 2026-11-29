<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="fn-always"></a>

### `og.assert.always`

The condition holds on every call: a false one is a violation, reported with its tick, its name, its place and `details`.

Also known as: invariant, assertion, must always hold, Antithesis always

```ts
og.assert.always(condition: boolean, name: string, details?: WireValue | null): void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `condition` | `boolean` | no | What must hold. |
| `name` | `string` | no | What it means, in a few words: `hp never negative`. |
| `details` | `WireValue \| null` | yes | Values worth seeing when it fails, as `{ hp, damage }`. |

**Returns** `void`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The condition holds on every call: a false one is a violation, reported with its tick, its name, its place and `details`.
#[og::aliases("invariant, assertion, must always hold, Antithesis always")]
#[og::host(false)]
pub fn always(
    /// What must hold.
    condition: bool,
    /// What it means, in a few words: `hp never negative`.
    name: String,
    /// Values worth seeing when it fails, as `{ hp, damage }`.
    #[og::optional]
    details: Option<WireValue>,
) {
}
```

<sub>Module `assert` line 234</sub>
