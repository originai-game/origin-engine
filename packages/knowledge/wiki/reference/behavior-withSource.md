<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-withSource"></a>
### `withSource`

Runs `run` with every change it asks counted as from `source`: how a slot's event handler marks its changes as the player's, and the semantic UI actions mark theirs as an agent's.

`import { withSource } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/change.ts`).

```ts
withSource<T>(source: ChangeSource, run: () => T): T
```
