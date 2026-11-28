<!-- Generated from crates/og-api/api.ogt and checked input/component declarations by og api gen. -->

<a id="behavior-createDisclosure"></a>
### `createDisclosure`

A section that opens and closes (ui-sdk's `createDisclosure`): an accordion's item, a collapsible, a "show more". `trigger` says it is expanded and toggles it; `panel` is present only while open (or hidden, with `keepMounted`, so its state stays).

`import { createDisclosure } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/popup.ts`).

```ts
createDisclosure(options: { open: () => boolean; setOpen: (open: boolean, why: Why) => boolean; disabled?: (() => boolean) | undefined })
```
