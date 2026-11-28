<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-stepKey"></a>
### `stepKey`

The keys a range value steps by (ui-sdk's `number/keys`): the arrows one step, Page Up and Down a tenth, Home and End the ends.

`import { stepKey } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/manipulation.ts`).

```ts
stepKey(key: string, value: number, min: number, max: number, step: number, vertical = false): number | undefined
```
