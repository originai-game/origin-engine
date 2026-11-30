<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="component-ScreenStage"></a>
### `ScreenStage`

Responsive screen shell driven by the active UI layout (`useLayout().screens[screen]`). Applies `p-hud` safe-area and ultrawide HUD-band padding on every breakpoint, adapts its spatial arrangement (`rail-start`, `rail-end`, `center`, `split`, `bottom-stack`, `sheet`), and keeps `header` and `footer` (`HintBar`, actions) in normal document flow so overlays never collide with content.

`import { ScreenStage } from "@origingame/engine/ui/components"` (kit `layout`, `packages/engine/src/ui/layout/screen-stage.tsx`).

| Prop | Type | What |
|---|---|---|
| `screen` | `string` | Screen role key read from the active layout's `screens` table (e.g. `"main-menu"`, `"pause"`, `"settings"`). |
| `arrangement?` | `UiScreenArrangement \| undefined` | Override the resolved layout rule's spatial arrangement. |
| `measure?` | `UiLayoutMeasure \| undefined` | Override the resolved layout rule's primary column width measure. |
| `showAside?` | `boolean \| undefined` | Override whether the secondary `aside` rail shows at the active breakpoint. |
| `showFooter?` | `boolean \| undefined` | Override whether the in-flow `footer` bar shows at the active breakpoint. |
| `keyArt?` | `Texture \| 0 \| undefined` | Key art texture drawn behind the stage (`0` draws the pack's `Screen.backdrop` when `keyArt` is passed). |
| `veil?` | `"none" \| "full" \| "side" \| "foot" \| undefined` | Veil treatment drawn over key art or the paused game (`"none"`, `"full"`, `"side"`, `"foot"`). |
| `glass?` | `boolean \| undefined` | Draw a smoked glass backdrop wash behind the stage instead of a key-art veil. |
| `scheme?` | `"dark" \| "light" \| undefined` | Force a colour scheme on this screen (`"dark"` over key art or dimmed gameplay). |
| `background?` | `(() => UiChild) \| undefined` | Custom background layer rendered between key art and veil. |
| `header?` | `(() => UiChild) \| undefined` | Optional in-flow top header region (Back button, title, page actions). |
| `aside?` | `(() => UiChild) \| undefined` | Optional secondary rail/pane rendered when `showAside` holds at the active breakpoint. |
| `footer?` | `(() => UiChild) \| undefined` | Optional in-flow bottom footer bar (HintBar, version, primary actions) that never overlaps main content. |
| `class?` | `string \| undefined` | Extra classes on the root screen frame. |
| `stageClass?` | `string \| undefined` | Extra classes on the inner stage wrapper (`Screen.stage`). |
| `mainClass?` | `string \| undefined` | Extra classes on the primary content column (`Screen.main`). |
| `asideClass?` | `string \| undefined` | Extra classes on the secondary rail (`Screen.aside`). |
| `headerClass?` | `string \| undefined` | Extra classes on the header bar (`Screen.header`). |
| `footerClass?` | `string \| undefined` | Extra classes on the footer bar (`Screen.footer`). |
| `onAction?` | `HostProps["onAction"]` | Named input actions handled on the root frame (`onAction`). |
| `onPress?` | `HostProps["onPress"]` | Pointer press handler on the root frame (`onPress`). |
| `sound?` | `HostProps["sound"]` | Sound event played when the screen opens. |
| `autofocus?` | `boolean \| undefined` | Focus the root frame on mount. |
| `id?` | `string \| undefined` | Semantic agent id forwarded to root. |
| `role?` | `HostProps["role"]` | Accessibility role forwarded to root. |
| `label?` | `string \| undefined` | Accessibility label forwarded to root. |
| `children?` | `UiChild` | Primary screen content placed in `Screen.main`. |

Pack slots: `Screen.aside`, `Screen.footer`, `Screen.frame`, `Screen.header`, `Screen.main`, `Screen.stage`.
