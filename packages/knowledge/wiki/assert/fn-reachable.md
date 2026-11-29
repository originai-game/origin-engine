<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="fn-reachable"></a>

### `og.assert.reachable`

This line runs at least once in the run; one that never ran is listed as uncovered.

Also known as: coverage, reached, milestone, progress check, Antithesis reachable

```ts
og.assert.reachable(name: string, details?: WireValue | null): void
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | What reaching it means: `door opened`. |
| `details` | `WireValue \| null` | yes | Values worth seeing the first time. |

**Returns** `void`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// This line runs at least once in the run; one that never ran is listed as uncovered.
#[og::aliases("coverage, reached, milestone, progress check, Antithesis reachable")]
#[og::host(false)]
pub fn reachable(
    /// What reaching it means: `door opened`.
    name: String,
    /// Values worth seeing the first time.
    #[og::optional]
    details: Option<WireValue>,
) {
}
```

<sub>Module `assert` line 261</sub>
