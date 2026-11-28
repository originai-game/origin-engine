<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-StorySaliency"></a>

### `StorySaliency` (enum)

How Yarn node and line groups choose eligible content. All random draws use the checkpointed story RNG fork.

A string: one of the variants below. The zero value is `"first"`.

| Variant | Doc |
|---|---|
| `"first"` | First eligible content in source order. |
| `"best"` | Most specific eligible condition, with source order breaking ties. |
| `"bestLeastRecentlyViewed"` | Least viewed eligible content, then most specific, with source order breaking ties. |
| `"randomBestLeastRecentlyViewed"` | Least viewed, then most specific, with random ties. |
| `"conditionalFirstWeighted"` | Prefer conditional content over fallback content; draw ties by #weight (the engine default). |

```rust
/// How Yarn node and line groups choose eligible content. All random draws use the checkpointed story RNG fork.
pub enum StorySaliency {
    /// First eligible content in source order.
    first,
    /// Most specific eligible condition, with source order breaking ties.
    best,
    /// Least viewed eligible content, then most specific, with source order breaking ties.
    bestLeastRecentlyViewed,
    /// Least viewed, then most specific, with random ties.
    randomBestLeastRecentlyViewed,
    /// Prefer conditional content over fallback content; draw ties by #weight (the engine default).
    conditionalFirstWeighted,
}
```

<sub>Module `story` line 5</sub>
