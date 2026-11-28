<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-focusRequest"></a>
### `focusRequest`

A focus request: give the result to a part's `autofocus` and it takes the focus at the next tick boundary, as an `autofocus` node does when it shows. Each call answers a fresh value, so asking again asks again.

`import { focusRequest } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/focus.ts`).

```ts
focusRequest(): string
```
