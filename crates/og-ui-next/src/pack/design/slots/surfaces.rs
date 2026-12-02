//! Screens, panels, sheets, dialogs, menus and the layout frames around them.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Screen.frame",
        "a full-screen built-in's root: how it enters and leaves (Timing::screen)",
        "",
    ),
    (
        "Modal.frame",
        "a dialog or popup: how it pops in and leaves (Timing::modal)",
        "",
    ),
    (
        "Modal.scrim",
        "the scrim behind a dialog: what dims the screen and how it fades in and out, apart from the dialog's pop (Timing::scrim)",
        "",
    ),
    (
        "MenuList.indicator",
        "the bar behind a menu list's current entry (MenuList): it glides from the entry it leaves to the one hovered or focused (Timing::indicator); the default pack's is a premium console menu's, a warm-white leading bar over a translucent plate that fades out, not a filled block",
        "absolute inset-0 rounded-sm bg-linear-to-r from-sheen to-transparent border-s-4 border-fg shadow-glow shadow-sheen pointer-events-none",
    ),
    (
        "MenuList.indicator.danger",
        "the bar behind a current entry that ends something (Quit game)",
        "from-danger/40 border-danger",
    ),
    (
        "MenuList.cursor",
        "the mark beside a menu list's current entry (MenuList): a pack's pointer, arrow or glint at the entry's leading edge, over the indicator; none in the default pack, whose indicator is the selection",
        "hidden",
    ),
    (
        "MenuList.cursor.danger",
        "the mark beside a current entry that ends something (Quit game)",
        "",
    ),
    (
        "MenuList.label",
        "a menu entry's words (MenuEntry): the main menu's size; the pack sets the face, case and treatment",
        "text-start text-menu @sm/menu:text-menu-wide leading-tight font-semibold text-shadow-lift text-shadow-bg",
    ),
    (
        "MenuList.label.md",
        "a pause menu's entry words (MenuEntry size md)",
        "text-menu-minor @sm/menu:text-menu-minor-wide",
    ),
    (
        "MenuList.line",
        "the line under a menu entry's words (where the last save stands)",
        "text-start text-base font-medium text-fg-muted group-data-current/entry:text-fg text-shadow-lift text-shadow-bg whitespace-nowrap overflow-hidden",
    ),
    (
        "MenuList.chevron",
        "the chevron at a major menu entry's trailing end, shown while it is the current one",
        "relative opacity-0 size-4 transition-opacity duration-control group-data-current/entry:opacity-100 rtl:-scale-x-100 rtl:scale-y-100",
    ),
    (
        "Settings.row",
        "a settings screen's row (a name and its control), drawn as the pack's menu entries are: type, not a card, dim until it is the current one (data-current), which the MenuList.indicator stands behind",
        "rounded-button text-fg-muted transition duration-control data-current:text-fg",
    ),
    (
        "Settings.label",
        "a settings row's name, in the face and case of the pack's menu entries, a size under the pause menu's",
        "text-start text-lg leading-tight font-semibold text-shadow-lift text-shadow-bg",
    ),
    (
        "Dialog.scrim",
        "the atmospheric translucent backdrop behind a dialog",
        "absolute inset-0 bg-scrim backdrop-blur-thin",
    ),
    (
        "Dialog.frame",
        "a dialog's frosted glass panel, over Modal.scrim (Modal.frame is how it pops in)",
        "@Layout.pane flex-col gap-3 w-pane-sm max-w-full max-h-full overflow-hidden m-auto p-xl rounded-panel bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular backdrop-saturate-150 surface-rim surface-grain text-fg shadow-overlay inset-ring-hairline inset-ring-border",
    ),
    (
        "Dialog.header",
        "a dialog's pinned header row outside its scroll viewport",
        "flex-row items-start justify-between gap-3 shrink-0",
    ),
    (
        "Dialog.close",
        "a dialog's dismiss icon button",
        "size-control-sm shrink-0 rounded-control text-fg-muted hover:bg-hover hover:text-fg active:bg-pressed",
    ),
    (
        "Dialog.title",
        "a dialog's heading",
        "font-display text-title font-bold leading-tight text-fg",
    ),
    (
        "Dialog.body",
        "what a dialog says under its heading",
        "text-base leading-normal text-fg-muted",
    ),
    (
        "Dialog.actions",
        "the row of a dialog's buttons",
        "flex-row flex-wrap justify-end gap-2 pt-2",
    ),
    (
        "Sheet.frame",
        "a sheet's panel at the bottom of the screen",
        "@Layout.pane flex-col gap-md w-full max-w-pane-lg max-h-full mx-auto mt-auto px-safe-gutter pt-sm pb-safe-gutter overflow-hidden rounded-t-sheet bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular backdrop-saturate-150 surface-rim text-fg shadow-overlay inset-ring-hairline inset-ring-border transition ease-out duration-base starting:translate-y-12 starting:opacity-0 exit:translate-y-12 exit:opacity-0 exit:duration-fast exit:ease-exit",
    ),
    (
        "Sheet.frame.start",
        "a side drawer sheet anchored at the leading edge",
        "h-full w-full max-w-pane-sm mt-0 mx-0 me-auto rounded-none rounded-e-sheet px-xl py-safe-gutter starting:-translate-x-12 starting:translate-y-0 exit:-translate-x-12 exit:translate-y-0",
    ),
    (
        "Sheet.frame.end",
        "a side drawer sheet anchored at the trailing edge",
        "h-full w-full max-w-pane-sm mt-0 mx-0 ms-auto rounded-none rounded-s-sheet px-xl py-safe-gutter starting:translate-x-12 starting:translate-y-0 exit:translate-x-12 exit:translate-y-0",
    ),
    (
        "Sheet.header",
        "a sheet's top header row",
        "flex-row items-center justify-between gap-3 shrink-0",
    ),
    (
        "Sheet.grabber",
        "the subtle handle at the top of a sheet",
        "self-center w-10 h-1.5 my-xs rounded-capsule bg-fg-subtle opacity-dim",
    ),
    (
        "Popover.frame",
        "a popover's panel by its trigger",
        "@Layout.pane flex-col gap-2 w-pane-xs overflow-hidden p-3 rounded-card bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-regular backdrop-saturate-150 surface-rim text-fg shadow-float inset-ring-hairline inset-ring-border transition duration-instant ease-out starting:opacity-0 starting:scale-95 starting:-translate-y-1 exit:opacity-0 exit:duration-90",
    ),
    (
        "Menu.backdrop",
        "the outside-dismiss backdrop behind a popup menu",
        "absolute inset-0 bg-transparent",
    ),
    (
        "Menu.frame",
        "a menu's popup by its trigger, around its items",
        "@Layout.pane flex-col w-pane-xs overflow-hidden p-1 rounded-card bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-regular backdrop-saturate-150 surface-rim text-fg shadow-float inset-ring-hairline inset-ring-border transition duration-instant ease-out starting:opacity-0 starting:scale-95 starting:-translate-y-1 exit:opacity-0 exit:duration-90",
    ),
    (
        "Menu.item",
        "an item of a menu; focus: is the one the keys are on",
        "flex-row items-center gap-2.5 min-h-control px-3 rounded-control text-sm font-semibold text-fg transition duration-90 hover:bg-hover focus:bg-hover active:bg-pressed disabled:text-fg-subtle",
    ),
    (
        "Menu.item.danger",
        "a menu item that destroys or cannot be undone",
        "text-danger",
    ),
    (
        "Menu.indicator",
        "the check before a checkable menu item's text, shown while it is checked",
        "flex items-center justify-center size-4.5 shrink-0 text-accent opacity-0 checked:opacity-100",
    ),
    (
        "Menu.shortcut",
        "a menu item's hint after its text: a key or a count",
        "@Layout.content ms-auto ps-4 text-xs font-semibold text-fg-muted tabular-nums",
    ),
    (
        "Menu.separator",
        "a line between groups of a menu's items",
        "h-px my-1 mx-2 bg-border",
    ),
    (
        "Menu.label",
        "a group's heading in a menu",
        "px-3 pt-2 pb-1 text-xs font-bold uppercase tracking-label text-fg-muted",
    ),
    (
        "Tooltip.frame",
        "a tooltip's frosted bubble",
        "max-w-64 px-2.5 py-1.5 rounded-control bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin surface-rim text-fg text-xs font-semibold shadow-float inset-ring-hairline inset-ring-border transition duration-instant ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:duration-90",
    ),
    (
        "Tooltip.arrow",
        "a tooltip's directional pointer beak",
        "size-2 rotate-45 bg-plate-lo inset-ring-hairline inset-ring-border",
    ),
    (
        "Panel.frame",
        "a window or panel's frame (the first frosted glass layer) and the room inside it",
        "p-panel rounded-panel bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular backdrop-saturate-150 surface-rim surface-grain text-fg shadow-panel inset-ring-hairline inset-ring-border",
    ),
    (
        "Panel.frame.tight",
        "a panel that holds a toolbar, a tool pane or a small card: a closer room inside the same frame",
        "p-panel-tight",
    ),
    (
        "Panel.frame.flush",
        "a panel whose rows, table or picture run to its frame's inner edge: no room inside the rim",
        "p-0",
    ),
    (
        "Panel.frame.plate",
        "a nested secondary glass plate panel",
        "p-panel-tight rounded-card bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin surface-rim text-fg shadow-plate inset-ring-hairline inset-ring-border",
    ),
    (
        "Panel.header",
        "a panel v2 header row",
        "flex-row items-center justify-between gap-3 pb-3 border-b border-border-muted",
    ),
    (
        "Panel.footer",
        "a panel v2 footer row",
        "flex-row items-center justify-end gap-2 pt-3 border-t border-border-muted",
    ),
    (
        "Panel.frame.preview",
        "an optional preview pane: folds into its document when narrow or data-blank, removing the frame and its room together",
        "@max-md:nine-none @max-md:border-0 @max-md:p-0 @max-md:bg-none @max-md:bg-transparent @max-md:shadow-none @max-md:inset-ring-0 data-blank:nine-none data-blank:border-0 data-blank:p-0 data-blank:bg-none data-blank:bg-transparent data-blank:shadow-none data-blank:inset-ring-0",
    ),
    (
        "SplitView.divider",
        "the divider's own opaque well, paired with SplitView.grip; independent of the surrounding panel artwork",
        "bg-surface text-fg hover:bg-surface-hover",
    ),
    (
        "SplitView.grip",
        "the grip's contrasting ink on SplitView.divider, dimmed but retained while read-only",
        "rounded-capsule bg-fg data-dim:opacity-70",
    ),
    (
        "Viewport.frame",
        "a graph or map viewport's focus rim outside the content edge, where map imagery cannot cover it",
        "focus-visible:ring-regular focus-visible:ring-focus",
    ),
    (
        "Screen.veil",
        "the shade over the game or the key art behind a full-screen built-in's words, under each of its variants (full, side, foot): what every shade shares; a fill here lies under the side and foot gradients too",
        "",
    ),
    (
        "Screen.veil.full",
        "the atmospheric translucent shade over the whole picture (a pause menu or modal screen over the running game)",
        "bg-scrim backdrop-blur-thin",
    ),
    (
        "Screen.mood",
        "full-bleed atmospheric lighting wash behind a screen stage",
        "pointer-events-none",
    ),
    (
        "Screen.mood.neutral",
        "neutral atmospheric wash",
        "bg-radial from-accent/12 via-transparent to-transparent to-75%",
    ),
    (
        "Screen.mood.victory",
        "warm golden celebration radiance behind a victory/results screen",
        "bg-radial from-gold/26 via-warn/10 to-transparent to-80%",
    ),
    (
        "Screen.mood.defeat",
        "deep crimson dramatic atmosphere behind a game-over/defeat screen",
        "bg-radial from-danger/28 via-danger/10 to-transparent to-80%",
    ),
    (
        "Screen.mood.accent",
        "theme-accent atmospheric bloom",
        "bg-radial from-accent/26 via-accent/8 to-transparent to-80%",
    ),
    (
        "Screen.heading",
        "a full-screen built-in's title set straight over the game or the key art (Paused, Settings, You died): the pack's display face and the treatment that keeps it legible on any picture",
        "font-display text-display-lg leading-tight font-bold uppercase text-fg text-shadow-soft text-shadow-bg",
    ),
    (
        "Screen.note",
        "small words set straight over the picture: a legal line, a version, a key hint",
        "text-xs text-fg-muted text-shadow-lift text-shadow-bg",
    ),
    (
        "Screen.prompt",
        "a title screen's call to start (Press any button): its plate, if any, and its type",
        "flex-row items-center gap-x-3 py-2 px-5 text-lg font-semibold uppercase tracking-kicker text-fg text-shadow-soft text-shadow-bg",
    ),
    (
        "Screen.backdrop",
        "what a full-screen built-in stands on where the game has no key art (the art slot is empty): the pack's own ground, a gradient in its palette, never a flat colour; the default pack grades it cool to warm",
        "bg-layer-2 bg-linear-to-br from-info/40 via-layer-2 to-warn/35",
    ),
    (
        "Screen.glow",
        "a soft light over the backdrop (Screen.backdrop), so the empty ground reads as lit: a radial wash, warm in the default pack, in a pack's accent",
        "bg-radial from-warn/30 via-warn/10 to-transparent to-90%",
    ),
    (
        "Screen.texture",
        "a faint pattern over the backdrop (Screen.backdrop) where the game has no key art, in the pack's idiom (a dither, dots, a halftone, a grid, speed lines): none in the default pack, whose ground is light alone",
        "",
    ),
    (
        "Screen.vignette",
        "the darkened edges over a backdrop or key art, so words at the edges hold",
        "bg-radial from-transparent via-transparent via-55% to-bg",
    ),
    (
        "Screen.veil.side",
        "the shade behind a menu set down the leading third of the screen (a main menu over its key art); in portrait it rises from the foot",
        "bg-linear-to-r from-bg via-scrim to-transparent portrait:bg-linear-to-t phone:bg-linear-to-t",
    ),
    (
        "Screen.veil.foot",
        "the shade under words set along the screen's foot (a loading screen's place and tip)",
        "bg-linear-to-t from-bg via-scrim via-40% to-transparent",
    ),
    (
        "Screen.figure",
        "a headline number set over the picture (a game over's score): the pack's display face at its largest",
        "font-display text-display-3xl leading-none font-bold tabular-nums text-fg text-shadow-soft text-shadow-bg",
    ),
    (
        "MenuList.frame",
        "what a menu list stands in (a main or pause menu's column): none in the default pack, whose words sit straight over the screen's veil; a pack's drawn panel",
        "flex-col",
    ),
    (
        "Panel.body",
        "a titled panel's inside (Panel): the gap between its parts (Panel.frame is the room around them)",
        "flex-col gap-4",
    ),
    (
        "Panel.title",
        "a titled panel's heading (Panel): its words or the band they sit on",
        "font-display text-title font-bold leading-tight text-fg",
    ),
    (
        "Hero.frame",
        "a hero action's large button (End turn, Ultimate): its face, edge and the lift it stands on",
        "min-h-12 w-full max-w-50 py-3 px-4 gap-x-3 rounded-card bg-linear-to-b from-accent-hi to-accent-lo surface-rim text-accent-fill-fg shadow-key inset-ring-hairline inset-ring-lit transition duration-fast hover:-translate-y-px hover:shadow-glow-sm hover:shadow-accent/40 active:translate-y-0.5 disabled:translate-y-0 disabled:opacity-dim",
    ),
    (
        "Hero.frame.premium",
        "a premium hero action",
        "bg-linear-to-b from-sheen to-transparent to-48% bg-gold text-gold-fg",
    ),
    (
        "Hero.frame.secondary",
        "a secondary hero action",
        "bg-none bg-raised-lo text-fg inset-ring-hairline inset-ring-border-strong",
    ),
    (
        "Hero.frame.danger",
        "a destructive hero action",
        "bg-linear-to-b from-sheen to-transparent to-48% bg-danger text-danger-fg",
    ),
    (
        "Hero.frame.ready",
        "a hero action whose charge is full: lit, and breathing while it waits",
        "shadow-glow animate-breathe",
    ),
    (
        "Hero.label",
        "a hero action's words",
        "text-lg uppercase text-center",
    ),
    (
        "Hero.charge",
        "the track a hero action's charge fills along its foot",
        "absolute inset-x-2 bottom-1 h-1 rounded-capsule bg-scrim overflow-hidden",
    ),
    (
        "Hero.charge.fill",
        "the charge filling it",
        "h-full rounded-capsule bg-fg-inverse",
    ),
    (
        "HudLayout.region",
        "one placed HUD region inside a HudLayout",
        "",
    ),
    (
        "Layout.stack",
        "an in-flow column (Stack), with density-scaled spacing",
        "flex-col flex-none gap-md",
    ),
    (
        "Layout.inline",
        "a wrapping in-flow row (Inline), with density-scaled spacing",
        "flex-row flex-wrap items-center flex-none gap-sm",
    ),
    (
        "Layout.grid",
        "a grid (Grid), whose caller supplies columns and container queries",
        "grid auto-rows-max",
    ),
    (
        "Layout.labelled",
        "an intrinsic label track followed by a bounded value track",
        "grid-cols-[auto_minmax(0,1fr)]",
    ),
    (
        "Layout.trailing",
        "a bounded content track followed by intrinsic trailing actions",
        "grid-cols-[minmax(0,1fr)_auto]",
    ),
    (
        "Layout.break",
        "a full-line item in a wrapping flow",
        "basis-full",
    ),
    (
        "Layout.master-detail",
        "a bounded master and detail grid",
        "grid grid-cols-[minmax(0,5fr)_minmax(0,4fr)] grid-rows-1",
    ),
    (
        "Layout.master-detail.stacked",
        "stacked master and intrinsic detail panes",
        "grid-cols-1 grid-rows-[minmax(0,1fr)_auto]",
    ),
    (
        "Layout.content",
        "intrinsic in-flow content that does not surrender its height to its parent's viewport",
        "flex-none",
    ),
    (
        "Layout.fill",
        "a bounded region sharing remaining space with its siblings",
        "flex-1 min-w-0 min-h-0",
    ),
    (
        "Layout.action",
        "an action's equal row share, retaining its content width and the control's minimum height",
        "flex-1 min-w-auto",
    ),
    (
        "Layout.action.intrinsic",
        "an action sharing spare row space after its preferred width",
        "flex-auto",
    ),
    (
        "Layout.action.primary",
        "a primary action's larger share of an action row",
        "grow-[1.4]",
    ),
    (
        "Layout.fill.double",
        "two shares of a bounded row",
        "grow-2",
    ),
    (
        "Layout.pane",
        "a shrinkable pane retaining its intrinsic basis in auto grid tracks",
        "flex-initial min-w-0 min-h-0",
    ),
    (
        "Layout.viewport",
        "a Scroll viewport, shrinkable when bounded and content-sized in an auto row",
        "flex-auto min-w-0 min-h-0",
    ),
    (
        "Layout.document",
        "a Scroll's nonshrinking document; contentClass owns its flow and spacing",
        "flex-col flex-none w-fit min-w-full min-h-full",
    ),
    (
        "Layout.text",
        "bounded label or summary text, allowed to wrap or truncate within its allocated width",
        "min-w-0 shrink",
    ),
    (
        "Layout.equal",
        "equal bounded grid tracks; content grids retain intrinsic implicit rows",
        "auto-rows-fr",
    ),
    (
        "Layout.overlay",
        "a full-parent overlay (Overlay), with no implicit HUD placement",
        "absolute inset-0",
    ),
    (
        "Screen.stage",
        "a full-screen built-in's layout root around header, main, aside and footer (ScreenStage)",
        "",
    ),
    (
        "Screen.header",
        "the header band of a full-screen stage (ScreenStage)",
        "",
    ),
    (
        "Screen.main",
        "the primary content column or panel of a full-screen stage (ScreenStage)",
        "",
    ),
    (
        "Screen.aside",
        "the secondary preview or detail rail of a full-screen stage (ScreenStage)",
        "",
    ),
    (
        "Screen.footer",
        "the in-flow footer bar of a full-screen stage (ScreenStage, HintBar)",
        "",
    ),
    (
        "Screen.body",
        "Measured arrangement row/column between ScreenStage header and footer",
        "",
    ),
];
