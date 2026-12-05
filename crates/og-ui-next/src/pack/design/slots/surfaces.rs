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
        "MenuList.entry",
        "a front-end menu's entry (MenuEntry: the main menu's, the pause menu's): type on the stage, not a button, dim until it is the current one, then in the ink of the MenuList.indicator gliding under it; the indicator is its only selection mark, so the focus ring is not drawn on it",
        "relative w-full justify-start py-2 px-4 rounded-button text-fg-muted data-current:text-fg focus-visible:text-fg focus-visible:outline-hairline focus-visible:outline-transparent disabled:text-fg-subtle",
    ),
    (
        "MenuList.entry.danger",
        "a menu entry that ends something (Quit game): in the danger's ink while current",
        "data-current:text-danger-fg focus-visible:text-danger-fg",
    ),
    (
        "MenuList.indicator",
        "the bar behind a menu list's current entry (MenuList): it glides from the entry it leaves to the one hovered or focused (Cursor.glide); the default pack's is a premium console menu's, a warm-white leading bar over a translucent plate that fades out, not a filled block",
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
        "Settings.label",
        "a settings row's name, in the face and case of the pack's menu entries, a size under the pause menu's",
        "text-start text-lg leading-tight font-semibold text-shadow-lift text-shadow-bg",
    ),
    (
        "Settings.medallion",
        "the focused setting's icon medallion when it has no picture",
        "bg-linear-to-b from-accent-hi to-accent-lo surface-bevel text-accent-fill-fg shadow-glow-lg shadow-accent/50",
    ),
    (
        "Settings.preview",
        "the focused setting's preview stage filling the details column",
        "rounded-card bg-well surface-grain inset-ring-hairline inset-ring-border",
    ),
    (
        "Settings.preview-glow",
        "the light behind the preview's medallion and value",
        "bg-radial from-accent/25 to-transparent to-70%",
    ),
    (
        "Settings.row",
        "a settings screen's row (a name and its control), drawn as the pack's menu entries are: type, not a card, dim until it is the current one (data-current), which the MenuList.indicator stands behind",
        "rounded-button text-fg-muted transition duration-control data-current:text-fg",
    ),
    (
        "Settings.value",
        "the focused setting's value in display type: gold, muted when off",
        "font-display font-bold leading-flat tabular-nums text-gold text-shadow-lift text-shadow-bg data-off:text-fg-muted",
    ),
    (
        "Dialog.scrim",
        "the atmospheric translucent backdrop behind a dialog",
        "absolute inset-0 bg-scrim backdrop-blur-thin",
    ),
    (
        "Dialog.frame",
        "a dialog's board, over Modal.scrim (Modal.frame is how it pops in)",
        "@Layout.pane flex-col gap-3 w-pane-sm max-w-full max-h-full overflow-hidden m-auto p-xl rounded-panel corner-cut bg-linear-to-b from-glass-hi to-glass-lo surface-bevel surface-brackets text-fg shadow-overlay inset-ring-regular inset-ring-border-strong",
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
        "font-display text-title font-bold uppercase tracking-sm leading-tight text-fg",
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
        "@Layout.pane flex-col gap-md w-full max-w-pane-lg max-h-full mx-auto mt-auto px-safe-gutter pt-sm pb-safe-gutter overflow-hidden rounded-t-sheet bg-linear-to-b from-glass-hi to-glass-lo surface-rim text-fg shadow-overlay inset-ring-hairline inset-ring-border transition ease-out duration-base starting:translate-y-12 starting:opacity-0 exit:translate-y-12 exit:opacity-0 exit:duration-fast exit:ease-exit",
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
        "where a menu item's key cap stands: after its text, at the trailing edge",
        "@Layout.content ms-auto ps-4",
    ),
    (
        "Menu.separator",
        "a line between groups of a menu's items",
        "h-px my-1 mx-2 bg-border",
    ),
    (
        "Menu.label",
        "a group's heading in a menu",
        "px-3 pt-2 pb-1 text-sm font-bold text-fg-muted",
    ),
    (
        "Tooltip.frame",
        "a tooltip's bevelled plate, its words at body size",
        "max-w-pane-xs px-3 py-2 corner-cut rounded-control bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg text-sm font-semibold leading-snug shadow-float inset-ring-regular inset-ring-border-strong transition duration-instant ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:duration-90",
    ),
    (
        "Tooltip.arrow",
        "a tooltip's directional pointer beak",
        "size-2 rotate-45 bg-plate-lo inset-ring-hairline inset-ring-border",
    ),
    (
        "Panel.frame",
        "a window or panel's frame: a solid gunmetal board, cut corners, a lit bevel and corner brackets, and the room inside it",
        "p-panel rounded-panel corner-cut bg-linear-to-b from-glass-hi to-glass-lo surface-bevel surface-brackets text-fg shadow-panel inset-ring-regular inset-ring-border-strong",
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
        "a nested plate inside a panel: a darker inset board",
        "p-panel-tight rounded-card corner-cut bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg shadow-plate inset-ring-hairline inset-ring-border-strong",
    ),
    (
        "Panel.header",
        "a panel's header row over an accent rule",
        "flex-row items-center justify-between gap-3 pb-3 border-b-regular border-accent/40",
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
        "Screen.veil",
        "the shade over the game or the key art behind a full-screen built-in's words, under each of its variants (full, side, foot): what every shade shares; a fill here lies under the side and foot gradients too",
        "",
    ),
    (
        "Screen.veil.full",
        "the atmospheric translucent shade over the whole picture (a pause menu or modal screen over the running game)",
        "bg-scrim",
    ),
    (
        "Screen.hold",
        "the held picture under the screens that stand over a game they hold (a pause menu and what opens from it): the frame itself goes out of focus and loses its colour, as a console game holds its world behind a pause. Drawn once under those screens (ScreenHold), each screen's own shade over it",
        "backdrop-blur-regular backdrop-saturate-50",
    ),
    (
        "Screen.glass",
        "the frosted wash behind a full-screen built-in that browses things over the game (save slots, modes, a chart): the picture behind it blurred under the pack's glass",
        "bg-glass backdrop-blur-regular",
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
        "Title.crest",
        "the hex emblem crest above a title screen's wordmark",
        "bg-linear-to-b from-gold-hi to-gold text-gold-fg surface-bevel shadow-glow shadow-gold/60",
    ),
    (
        "Title.halo",
        "the soft light behind a title screen's wordmark",
        "bg-radial from-gold/20 via-gold/6 via-35% to-transparent to-65%",
    ),
    (
        "Title.prompt-halo",
        "the pulsing glow around a title screen's press-to-start plate",
        "rounded-panel shadow-glow-lg shadow-gold/60 animate-pulse",
    ),
    (
        "Screen.prompt",
        "a title screen's call to start (Press any button): its plate, if any, and its type",
        "flex-row items-center gap-x-md py-md px-xl font-display text-2xl font-bold text-fg text-shadow-soft text-shadow-bg inset-ring-regular inset-ring-gold/60",
    ),
    (
        "Screen.backdrop",
        "what a full-screen built-in stands on where the game has no key art (the art slot is empty): the pack's own ground, a gradient in its palette, never a flat colour; the default pack grades it cool to warm",
        "bg-layer-2 bg-linear-to-br from-info/40 via-layer-2 to-warn/35",
    ),
    (
        "Screen.glow",
        "a soft light over the backdrop (Screen.backdrop), so the empty ground reads as lit: a radial wash, warm in the default pack, in a pack's accent",
        "bg-radial from-warn/30 via-warn/10 to-transparent to-90% animate-[breathe_9000ms]",
    ),
    (
        "Screen.ambience",
        "what drifts over the backdrop (Screen.backdrop) so the empty ground is never still: the pack's ambience emitter in an ink of its palette (motes of light in the default pack; a pack may give embers, dust, snow or pixels, or `emitter-none`)",
        "text-gold-hi/70 emitter-ambience",
    ),
    (
        "Screen.art",
        "the key art's own slow movement behind a full-screen built-in, so a picture is not a still: a long swell in the default pack",
        "animate-[breathe_28000ms]",
    ),
    (
        "Screen.scene",
        "the grade over the running scene where a full-screen built-in stands on it in place of key art (a menu over its world): enough shade for the words to hold, the scene still read",
        "bg-linear-to-b from-stage/35 via-stage/10 to-stage/45",
    ),
    (
        "Screen.texture",
        "a faint pattern over the backdrop (Screen.backdrop) where the game has no key art, in the pack's idiom (a dither, dots, a halftone, a grid, speed lines): none in the default pack, whose ground is light alone",
        "",
    ),
    (
        "Screen.vignette",
        "the darkened edges over a backdrop or key art, so words at the edges hold",
        "bg-radial from-transparent via-transparent via-55% to-stage/82",
    ),
    (
        "Screen.veil.side",
        "the shade behind a menu set down the leading third of the screen (a main menu over its key art); in portrait it rises from the foot",
        "bg-linear-to-r from-stage/85 via-scrim to-transparent portrait:bg-linear-to-t phone:bg-linear-to-t",
    ),
    (
        "Screen.veil.foot",
        "the shade under words set along the screen's foot (a loading screen's place and tip)",
        "bg-linear-to-t from-stage/85 via-scrim via-40% to-transparent",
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
        "font-display text-title font-bold uppercase tracking-sm leading-tight text-fg",
    ),
    (
        "Hero.frame",
        "a hero action's large button (End turn, Ultimate): a big cut gold plate with a bevel and a deep lip, glowing under a pointer and sinking while held",
        "min-h-16 min-w-5xl max-w-full px-8 py-3 gap-x-4 corner-cut rounded-card overflow-hidden bg-linear-to-b from-accent-hi to-accent-lo surface-bevel surface-lip text-accent-fill-fg shadow-raise inset-ring-regular inset-ring-lit transition duration-fast hover:brightness-110 hover:shadow-glow hover:shadow-accent/50 active:translate-y-0.5 active:brightness-95 active:shadow-held disabled:bg-none disabled:bg-fill disabled:text-fg-subtle disabled:shadow-none disabled:inset-ring-border",
    ),
    (
        "Hero.frame.premium",
        "a premium hero action: a richer gold plate with its own glow",
        "bg-linear-to-b from-gold-hi to-gold text-gold-fg shadow-glow-sm shadow-gold/50",
    ),
    (
        "Hero.frame.secondary",
        "a secondary hero action: a steel plate",
        "bg-linear-to-b from-raised-hi to-raised-lo text-fg inset-ring-border-strong",
    ),
    (
        "Hero.frame.danger",
        "a destructive hero action: a crimson plate",
        "bg-linear-to-b from-danger-hi to-danger-lo text-danger-fill-fg",
    ),
    (
        "Hero.frame.ready",
        "a hero action that is ready (its charge full, or the game says so): lit, and breathing while it waits",
        "shadow-glow-lg shadow-accent/60 animate-breathe",
    ),
    (
        "Hero.label",
        "a hero action's words: big condensed capitals",
        "font-display text-2xl font-black uppercase tracking-md leading-none text-center",
    ),
    (
        "Hero.charge",
        "the track a hero action's charge fills along its foot",
        "absolute inset-x-4 bottom-1.5 h-1.5 rounded-capsule bg-shade-deep/60 overflow-hidden",
    ),
    (
        "Hero.charge.fill",
        "the charge filling it, bright against the plate",
        "h-full rounded-capsule bg-linear-to-r from-accent-fill-fg/60 to-accent-fill-fg",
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
    (
        "Viewport.frame",
        "a graph or map viewport's focus rim outside the content edge, where map imagery cannot cover it",
        "focus-visible:ring-regular focus-visible:ring-focus",
    ),
    (
        "GameOver.best",
        "the best score plate under the score: muted, or gold and glowing on a new best",
        "bg-well text-fg-muted inset-ring-hairline inset-ring-border data-new:bg-gold data-new:text-gold-fg data-new:shadow-glow-md data-new:shadow-gold/60 data-new:animate-breathe",
    ),
    (
        "GameOver.offer",
        "the revive offer: a dark board edged in the defeat colour",
        "bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg shadow-plate inset-ring-regular inset-ring-danger/70 shadow-glow-sm shadow-danger/40",
    ),
    (
        "GameOver.rule",
        "the red rules above and below the defeat title",
        "bg-linear-to-r from-transparent via-stage-danger to-transparent",
    ),
    (
        "GameOver.stat",
        "a stat tile of the run",
        "bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg shadow-plate inset-ring-hairline inset-ring-border-strong",
    ),
    (
        "GameOver.title",
        "the defeat title, huge in the stage's danger colour",
        "font-display text-display-3xl leading-none font-bold uppercase text-stage-danger text-shadow-soft text-shadow-bg",
    ),
    (
        "Credits.heading",
        "a credits section's heading: large display type in gold over the key art",
        "font-display text-display-md font-bold uppercase leading-tight text-gold text-shadow-soft text-shadow-bg whitespace-nowrap",
    ),
    (
        "Credits.name",
        "a person's name in the credits",
        "font-display text-3xl font-bold leading-tight text-stage-fg text-shadow-lift text-shadow-bg",
    ),
    (
        "Credits.role",
        "a person's role over their name in the credits",
        "text-base font-semibold text-stage-muted text-shadow-bg",
    ),
    (
        "Credits.rule",
        "the gold rule leading into a credits heading",
        "bg-linear-to-r from-transparent to-gold/70",
    ),
    (
        "Credits.rule-end",
        "the gold rule trailing a credits heading",
        "bg-linear-to-l from-transparent to-gold/70",
    ),
    (
        "Credits.stud",
        "the diamond studs beside a credits heading",
        "bg-gold shadow-glow-sm shadow-gold/60",
    ),
    (
        "Splash.dot",
        "a mark's dot under the splash: lit and long for the mark showing",
        "bg-stage-border data-on:w-md data-on:bg-accent data-on:shadow-glow-sm data-on:shadow-accent/60",
    ),
    (
        "Splash.glow",
        "the light that blooms behind a splash mark",
        "bg-radial from-accent/30 to-transparent to-60%",
    ),
    (
        "Splash.rule",
        "the rule drawn under a splash mark",
        "bg-linear-to-r from-transparent via-accent to-transparent",
    ),
    (
        "Splash.sheen",
        "the sheen that sweeps once across a splash mark",
        "bg-linear-to-r from-transparent via-fx-sheen/60 to-transparent",
    ),
    (
        "Splash.wordmark",
        "a splash mark set as type: display size over the ground",
        "text-display-2xl text-stage-fg text-shadow-soft text-shadow-bg",
    ),
    (
        "ResultsStage.grade-letter",
        "the grade's letter on its medallion: gold, red on a loss",
        "font-display font-bold leading-flat text-gold-fg group-data-outcome-lost/results-stage:text-danger-fg",
    ),
    (
        "ResultsStage.medallion",
        "the grade's octagon medallion, stamped in after the verdict: gold and glowing, red on a loss",
        "bg-linear-to-b from-gold-hi to-gold surface-bevel shadow-glow-lg shadow-gold/60 group-data-outcome-lost/results-stage:from-danger-hi group-data-outcome-lost/results-stage:to-danger group-data-outcome-lost/results-stage:shadow-danger/50",
    ),
    (
        "ResultsStage.progression",
        "the level and XP strip after the match",
        "rounded-card bg-well inset-ring-hairline inset-ring-border",
    ),
    (
        "ResultsStage.rule",
        "the rules above and below the verdict",
        "bg-linear-to-r from-transparent via-gold to-transparent group-data-outcome-lost/results-stage:via-danger",
    ),
    (
        "ResultsStage.verdict",
        "the verdict (Victory, Defeat) in huge display type: gold on a win, red on a loss",
        "font-display text-display-2xl font-bold leading-flat uppercase text-fg text-shadow-soft text-shadow-bg group-data-outcome-won/results-stage:text-gold-hi group-data-outcome-lost/results-stage:text-danger",
    ),
    (
        "Leaderboard.league",
        "the league banner over the leaderboard",
        "bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg shadow-plate inset-ring-regular inset-ring-gold/50",
    ),
    (
        "Leaderboard.me",
        "the player's own row pinned at the foot: lit in the accent",
        "bg-linear-to-b from-select-hi to-select-lo surface-bevel text-fg shadow-glow-sm shadow-accent/40 inset-ring-regular inset-ring-accent",
    ),
    (
        "Leaderboard.place",
        "the place figure on a podium step: gold, silver or bronze",
        "text-fg text-shadow-lift data-[rank=1]:text-gold-fg data-[rank=2]:text-silver-fg data-[rank=3]:text-bronze-fg",
    ),
    (
        "Leaderboard.portrait",
        "a player's portrait medallion, rimmed gold, silver or bronze on the podium",
        "bg-well text-fg-muted inset-ring-regular inset-ring-rim data-[rank=1]:inset-ring-gold data-[rank=1]:shadow-glow-md data-[rank=1]:shadow-gold/60 data-[rank=2]:inset-ring-silver data-[rank=3]:inset-ring-bronze",
    ),
    (
        "Leaderboard.rank",
        "a rank figure in the list",
        "font-display text-2xl font-bold tabular-nums text-fg-muted data-[rank=1]:text-gold data-[rank=2]:text-silver data-[rank=3]:text-bronze",
    ),
    (
        "Leaderboard.row",
        "a ranked row: a dark plate, the player's own lit in the accent, promotion and demotion edged",
        "bg-linear-to-b from-plate-hi to-plate-lo text-fg inset-ring-hairline inset-ring-border transition duration-control hover:brightness-110 focus-visible:@Focus.ring data-selected:inset-ring-regular data-selected:inset-ring-focus data-you:from-select-hi data-you:to-select-lo data-you:inset-ring-regular data-you:inset-ring-accent data-you:shadow-glow-sm data-you:shadow-accent/40 data-promote:border-s-thick data-promote:border-success data-demote:border-s-thick data-demote:border-danger",
    ),
    (
        "Leaderboard.score",
        "a score figure",
        "font-display font-bold tabular-nums leading-flat text-fg text-end whitespace-nowrap text-shadow-bg",
    ),
    (
        "Leaderboard.step",
        "a podium step: gold for first, silver, bronze",
        "bg-linear-to-b from-raised-hi to-raised-lo surface-bevel shadow-plate data-[rank=1]:from-gold-hi data-[rank=1]:to-gold data-[rank=1]:shadow-glow-md data-[rank=1]:shadow-gold/50 data-[rank=2]:from-silver-hi data-[rank=2]:to-silver data-[rank=3]:from-bronze-hi data-[rank=3]:to-bronze",
    ),
    (
        "ModeSelect.art",
        "the bright glow behind a mode's medallion when it has no picture; grey when locked",
        "bg-radial from-accent/45 via-accent/15 to-transparent to-75% group-data-selected/mode:from-gold/50 group-data-locked/mode:from-border-muted/20 group-data-locked/mode:via-transparent",
    ),
    (
        "ModeSelect.medallion",
        "a mode's icon medallion: a lit accent hex, gold when chosen, steel when locked",
        "bg-linear-to-b from-accent-hi to-accent-lo surface-bevel text-accent-fill-fg shadow-glow-lg shadow-accent/60 transition duration-base group-hover/mode:scale-105 group-data-selected/mode:from-gold-hi group-data-selected/mode:to-gold group-data-selected/mode:text-gold-fg group-data-selected/mode:shadow-gold/60 group-data-locked/mode:from-raised-hi group-data-locked/mode:to-raised-lo group-data-locked/mode:text-fg-muted group-data-locked/mode:shadow-none",
    ),
    (
        "ModeSelect.rim",
        "a mode card's rim: gold and glowing when chosen",
        "inset-shadow-lit inset-ring-hairline inset-ring-stage-border group-data-selected/mode:inset-ring-thick group-data-selected/mode:inset-ring-gold group-data-selected/mode:shadow-glow-md group-data-selected/mode:shadow-gold/50",
    ),
    (
        "Controls.action",
        "an action's name on the controls screen",
        "text-lg font-semibold text-fg group-data-locked/row:text-fg-muted group-data-conflict/row:text-danger",
    ),
    (
        "Controls.cell",
        "a binding cell holding its keycap plate: pulses in the accent while waiting for an input",
        "rounded-control data-listening:bg-accent/20 data-listening:inset-ring-regular data-listening:inset-ring-accent data-listening:animate-pulse",
    ),
    (
        "Controls.device",
        "a device column's header plate (keyboard, gamepad)",
        "bg-linear-to-b from-raised-hi to-raised-lo surface-bevel text-fg inset-ring-hairline inset-ring-border-strong",
    ),
    (
        "Controls.row",
        "a binding row: a dark plate, ringed red on a conflict and in the accent while rebinding",
        "bg-linear-to-b from-plate-hi to-plate-lo text-fg inset-ring-hairline inset-ring-border transition duration-control hover:brightness-110 focus-within:inset-ring-regular focus-within:inset-ring-focus data-conflict:inset-ring-regular data-conflict:inset-ring-danger data-conflict:bg-danger/10 data-listening:inset-ring-regular data-listening:inset-ring-accent data-listening:shadow-glow-sm data-listening:shadow-accent/40",
    ),
    (
        "SaveLoad.slot",
        "a save slot: a bevelled plate, lit in the accent when selected; an empty one a dashed-looking recessed well",
        "bg-linear-to-b from-plate-hi to-plate-lo surface-bevel text-fg shadow-plate inset-ring-hairline inset-ring-border transition duration-control hover:brightness-110 data-selected:from-select-hi data-selected:to-select-lo data-selected:inset-ring-regular data-selected:inset-ring-accent data-selected:shadow-glow-sm data-selected:shadow-accent/40 data-empty-slot:bg-none data-empty-slot:bg-well/70 data-empty-slot:shadow-sunk",
    ),
    (
        "Calibration.test",
        "the calibration test stage",
        "rounded-card bg-well surface-grain bg-radial from-accent/15 to-transparent to-75% inset-ring-hairline inset-ring-border",
    ),
    (
        "Calibration.figure",
        "the measured figure under a calibration test",
        "font-display text-display-md font-bold tabular-nums leading-flat text-fg text-shadow-lift",
    ),
    (
        "Calibration.beat",
        "the audio offset test's beat disc: an accent medallion that beats on each tap",
        "bg-linear-to-b from-accent-hi to-accent-lo surface-bevel text-accent-fill-fg shadow-glow-lg shadow-accent/50",
    ),
    (
        "Tutorial.pip",
        "a step segment of a tutorial's progress: lit for steps done",
        "bg-border-strong data-on:bg-accent data-on:shadow-glow-sm data-on:shadow-accent/50",
    ),
    (
        "Tutorial.card",
        "a tutorial card's rim and glow over its panel: lit in the accent so it reads as a coach mark",
        "shadow-overlay inset-ring-regular inset-ring-accent shadow-glow-md shadow-accent/30",
    ),
    (
        "Tutorial.badge",
        "the step's hex badge on a tutorial card",
        "bg-linear-to-b from-accent-hi to-accent-lo surface-bevel text-accent-fill-fg shadow-glow-sm shadow-accent/50",
    ),
];
