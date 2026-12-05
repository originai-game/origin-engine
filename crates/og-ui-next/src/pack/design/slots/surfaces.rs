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
        "relative w-full justify-start py-2 px-4 @Surface.row text-stage-muted data-current:text-stage-fg focus-visible:text-stage-fg focus-visible:outline-hairline focus-visible:outline-transparent disabled:text-stage-muted/60",
    ),
    (
        "MenuList.entry.danger",
        "a menu entry that ends something (Quit game): in the danger's ink while current",
        "data-current:text-stage-danger focus-visible:text-stage-danger",
    ),
    (
        "MenuList.indicator",
        "the bar behind a menu list's current entry (MenuList): it glides from the entry it leaves to the one hovered or focused (Cursor.glide); the default pack's is a premium console menu's, a warm-white leading bar over a translucent plate that fades out, not a filled block",
        "absolute inset-0 pointer-events-none @Surface.row.selected",
    ),
    (
        "MenuList.indicator.danger",
        "the bar behind a current entry that ends something (Quit game)",
        "from-danger/35 to-danger/5 inset-shadow-danger",
    ),
    (
        "MenuList.cursor",
        "the mark beside a menu list's current entry (MenuList): a pack's pointer, arrow or glint at the entry's leading edge, over the indicator; none in the default pack, whose indicator is the selection",
        "absolute -start-1.5 top-1/2 -translate-y-1/2 size-3 @Surface.mark pointer-events-none",
    ),
    (
        "MenuList.cursor.danger",
        "the mark beside a current entry that ends something (Quit game)",
        "bg-danger",
    ),
    (
        "MenuList.label",
        "a menu entry's words (MenuEntry): the main menu's size; the pack sets the face, case and treatment",
        "@Type.label text-start text-menu @sm/menu:text-menu-wide text-shadow-lift",
    ),
    (
        "MenuList.label.md",
        "a pause menu's entry words (MenuEntry size md)",
        "text-menu-minor @sm/menu:text-menu-minor-wide",
    ),
    (
        "MenuList.line",
        "the line under a menu entry's words (where the last save stands)",
        "@Type.stage text-stroke-2 @Type.kicker text-hud-accent text-start mt-1.5 whitespace-nowrap overflow-hidden",
    ),
    (
        "MenuList.chevron",
        "the chevron at a major menu entry's trailing end, shown while it is the current one",
        "hidden",
    ),
    (
        "Settings.label",
        "a settings row's name, in the face and case of the pack's menu entries, a size under the pause menu's",
        "@Type.label text-start text-base",
    ),
    (
        "Settings.medallion",
        "the focused setting's icon medallion when it has no picture",
        "@Surface.face @Surface.face.accent shadow-glow shadow-accent/50",
    ),
    (
        "Settings.preview",
        "the focused setting's preview filling the details column: the game's picture of it, or its medallion and value in their own light, straight on the stage; a light pack's well",
        "@Surface.well",
    ),
    (
        "Settings.preview-glow",
        "the light behind the preview's medallion and value",
        "bg-radial from-accent/20 to-transparent to-70%",
    ),
    (
        "Settings.row",
        "a settings screen's row (a name and its control), drawn as the pack's menu entries are: type, not a card, dim until it is the current one (data-current), which the MenuList.indicator stands behind",
        "@Surface.row transition duration-control data-current:text-fg",
    ),
    (
        "Settings.value",
        "the focused setting's value in display type: gold, muted when off",
        "@Type.figure text-accent-ink text-shadow-lift data-off:text-fg-muted",
    ),
    (
        "Dialog.scrim",
        "the atmospheric translucent backdrop behind a dialog",
        "absolute inset-0 bg-scrim backdrop-blur-thin",
    ),
    (
        "Dialog.frame",
        "a dialog's board, over Modal.scrim (Modal.frame is how it pops in)",
        "@Layout.pane @Surface.window flex-col w-pane-sm max-w-full max-h-full overflow-hidden m-auto shadow-overlay",
    ),
    (
        "Dialog.header",
        "a dialog's band: its title, and its close button at the end",
        "@Surface.band flex-row items-center gap-3 min-h-12 ps-5 pe-3 py-2",
    ),
    (
        "Dialog.close",
        "a dialog's dismiss icon button",
        "size-control-sm shrink-0 rounded-control text-fg-muted hover:bg-hover hover:text-fg active:bg-pressed",
    ),
    ("Dialog.title", "a dialog's heading", "@Type.title"),
    (
        "Dialog.content",
        "a dialog's body: its emblem, its description and what it holds",
        "flex-col gap-3 px-5 py-4",
    ),
    (
        "Dialog.body",
        "what a dialog says under its heading",
        "text-base leading-normal text-fg-muted",
    ),
    (
        "Dialog.actions",
        "a dialog's foot: its buttons at the end; its input hints stand in a second one",
        "@Surface.strip @Surface.strip.foot flex-row flex-wrap items-center gap-2 min-h-12 px-5 py-2",
    ),
    (
        "Sheet.frame",
        "a sheet's panel at the bottom of the screen",
        "@Layout.pane @Surface.window flex-col gap-md w-full max-w-pane-lg max-h-full mx-auto mt-auto px-safe-gutter pt-sm pb-safe-gutter overflow-hidden rounded-none rounded-t-sheet shadow-overlay transition ease-out duration-base starting:translate-y-12 starting:opacity-0 exit:translate-y-12 exit:opacity-0 exit:duration-fast exit:ease-exit",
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
        "Sheet.grabber",
        "the subtle handle at the top of a sheet",
        "self-center w-10 h-1.5 my-xs rounded-capsule bg-fg-subtle opacity-dim",
    ),
    (
        "Menu.backdrop",
        "the outside-dismiss backdrop behind a popup menu",
        "absolute inset-0 bg-transparent",
    ),
    (
        "Menu.frame",
        "a menu's popup by its trigger, around its items",
        "@Layout.pane @Surface.plate flex-col w-pane-xs overflow-hidden p-1 shadow-float transition duration-instant ease-out starting:opacity-0 starting:scale-95 starting:-translate-y-1 exit:opacity-0 exit:duration-90",
    ),
    (
        "Menu.item",
        "an item of a menu; focus: is the one the keys are on",
        "flex-row items-center gap-2.5 min-h-control px-3 @Surface.row text-sm font-semibold transition duration-90 hover:@Surface.row.selected focus:@Surface.row.selected active:bg-pressed disabled:text-fg-subtle",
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
        "@Surface.rule my-1 mx-2",
    ),
    (
        "Menu.label",
        "a group's heading in a menu",
        "@Type.kicker px-3 pt-2 pb-1",
    ),
    (
        "Tooltip.frame",
        "a tooltip's bevelled plate, its words at body size",
        "@Surface.plate max-w-pane-xs px-3 py-2 rounded-control text-sm font-semibold leading-snug shadow-float transition duration-instant ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:duration-90",
    ),
    (
        "Tooltip.arrow",
        "a tooltip's directional pointer beak",
        "size-2 rotate-45 bg-plate-lo inset-ring-hairline inset-ring-rim",
    ),
    (
        "Panel.header",
        "a panel's header row over an accent rule",
        "@Surface.band flex-row items-center gap-4 min-h-14 px-5 py-2",
    ),
    (
        "Panel.footer",
        "a panel v2 footer row",
        "@Surface.strip @Surface.strip.foot flex-row flex-wrap items-center gap-3 min-h-11 px-5 py-1.5",
    ),
    (
        "Screen.veil",
        "the shade over the game or the key art behind a full-screen built-in's words, under each of its variants (full, side, foot): what every shade shares; a fill here lies under the side and foot gradients too",
        "",
    ),
    (
        "Screen.veil.full",
        "the atmospheric translucent shade over the whole picture (a pause menu or modal screen over the running game)",
        "bg-veil",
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
        "@Type.title @Type.stage text-display-lg",
    ),
    (
        "Screen.note",
        "small words set straight over the picture: a legal line, a version, a key hint",
        "font-display text-xs font-bold uppercase tracking-kicker leading-none text-stage-muted text-shadow-lift",
    ),
    (
        "Title.crest",
        "the hex emblem crest above a title screen's wordmark",
        "@Surface.face @Surface.face.accent shadow-glow shadow-accent/50",
    ),
    (
        "Title.halo",
        "the soft light behind a title screen's wordmark",
        "bg-radial from-gold/20 via-gold/6 via-35% to-transparent to-65%",
    ),
    (
        "Title.prompt-halo",
        "the pulsing glow around a title screen's press-to-start plate",
        "bg-radial from-stage-surface/80 via-stage-surface/40 to-transparent to-70%",
    ),
    (
        "Screen.prompt",
        "a title screen's call to start (Press any button): its plate, if any, and its type",
        "@Type.label @Type.stage flex-row items-center gap-x-md text-2xl animate-breathe",
    ),
    (
        "Screen.backdrop",
        "what a full-screen built-in stands on where the game has no key art (the art slot is empty): the pack's own ground, a gradient in its palette, never a flat colour; the default pack grades it cool to warm",
        "bg-stage-surface bg-linear-to-br from-info/40 via-stage-surface to-warn/35",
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
        "@Surface.scrim portrait:bg-linear-to-t phone:bg-linear-to-t",
    ),
    (
        "Screen.veil.foot",
        "the shade under words set along the screen's foot (a loading screen's place and tip)",
        "@Surface.scrim bg-linear-to-t",
    ),
    (
        "Screen.figure",
        "a headline number set over the picture (a game over's score): the pack's display face at its largest",
        "@Type.figure @Type.stage text-display-3xl",
    ),
    (
        "MenuList.frame",
        "what a menu list stands in (a main or pause menu's column): none in the default pack, whose words sit straight over the screen's veil; a pack's drawn panel",
        "flex-col",
    ),
    (
        "Panel.body",
        "a titled panel's inside (Panel): the room around its parts and the gap between them",
        "flex-col gap-md p-panel",
    ),
    (
        "Panel.title",
        "a titled panel's heading (Panel): its words or the band they sit on",
        "@Type.title",
    ),
    (
        "Hero.frame",
        "a hero action's large button (End turn, Ultimate): a big cut gold plate with a bevel and a deep lip, glowing under a pointer and sinking while held",
        "@Surface.face min-h-16 min-w-5xl max-w-full px-8 py-3 gap-x-4 overflow-hidden transition duration-fast hover:brightness-110 active:translate-y-0.5 active:shadow-held disabled:bg-none disabled:bg-raised-pressed disabled:text-fg-subtle disabled:shadow-edge",
    ),
    (
        "Hero.frame.premium",
        "a premium hero action: a richer gold plate with its own glow",
        "@Surface.slot.selected @Surface.face.accent shadow-slot-selected",
    ),
    (
        "Hero.frame.secondary",
        "a secondary hero action: a steel plate",
        "text-fg",
    ),
    (
        "Hero.frame.danger",
        "a destructive hero action: a crimson plate",
        "@Surface.face.danger",
    ),
    (
        "Hero.label",
        "a hero action's words: big condensed capitals",
        "@Type.label text-2xl font-black text-center",
    ),
    (
        "Hero.charge",
        "the track a hero action's charge fills along its foot",
        "absolute inset-x-4 bottom-1.5 h-1.5 @Surface.track overflow-hidden",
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
        "the band along the foot of a full-screen stage (ScreenStage), where its legend of input hints stands: a hairline over it",
        "pt-sm",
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
        "@Type.label @Type.stage text-xl text-stage-muted data-new:text-hud-accent data-new:animate-breathe",
    ),
    (
        "GameOver.offer",
        "the revive offer: a dark board edged in the defeat colour",
        "@Surface.plate inset-ring-regular inset-ring-danger/70",
    ),
    (
        "GameOver.rule",
        "the red rules above and below the defeat title",
        "h-line-thick bg-linear-to-r from-transparent via-stage-danger to-transparent",
    ),
    (
        "GameOver.stat",
        "a stat tile of the run",
        "@Type.figure @Type.stage text-3xl",
    ),
    (
        "GameOver.title",
        "the defeat title, huge in the stage's danger colour",
        "@Type.title @Type.stage text-display-3xl text-stage-danger",
    ),
    (
        "Credits.heading",
        "a credits section's heading: large display type in gold over the key art",
        "@Type.title @Type.stage text-hud-accent tracking-xl whitespace-nowrap",
    ),
    (
        "Credits.name",
        "a person's name in the credits",
        "@Type.stage font-display font-bold leading-tight",
    ),
    (
        "Credits.role",
        "a person's role over their name in the credits",
        "@Type.kicker text-stage-muted text-shadow-lift",
    ),
    (
        "Splash.dot",
        "a mark's dot under the splash: lit and long for the mark showing",
        "@Surface.track data-on:w-md data-on:@Surface.fill",
    ),
    (
        "Splash.glow",
        "the light that blooms behind a splash mark",
        "bg-radial from-accent/30 to-transparent to-60%",
    ),
    (
        "Splash.sheen",
        "the sheen that sweeps once across a splash mark",
        "bg-linear-to-r from-transparent via-fx-sheen/60 to-transparent",
    ),
    (
        "ResultsStage.grade-letter",
        "the grade's letter on its medallion: gold, red on a loss",
        "@Type.figure text-accent-fill-fg group-data-outcome-lost/results-stage:text-danger-fill-fg",
    ),
    (
        "ResultsStage.medallion",
        "the grade's octagon medallion, stamped in after the verdict: gold and glowing, red on a loss",
        "@Surface.face @Surface.face.accent shadow-glow-lg shadow-accent/50 group-data-outcome-lost/results-stage:@Surface.face.danger group-data-outcome-lost/results-stage:via-danger group-data-outcome-lost/results-stage:shadow-danger/50",
    ),
    (
        "ResultsStage.progression",
        "the level and XP strip after the match",
        "@Surface.well",
    ),
    (
        "ResultsStage.rule",
        "the rules above and below the verdict",
        "h-line-thick bg-linear-to-r from-transparent via-accent to-transparent group-data-outcome-lost/results-stage:via-danger",
    ),
    (
        "ResultsStage.verdict",
        "the verdict (Victory, Defeat) in huge display type: gold on a win, red on a loss",
        "@Type.title @Type.stage text-display-2xl leading-flat group-data-outcome-won/results-stage:text-hud-accent group-data-outcome-lost/results-stage:text-stage-danger",
    ),
    (
        "Leaderboard.league",
        "the league banner over the leaderboard",
        "@Surface.well",
    ),
    (
        "Leaderboard.portrait",
        "a player's portrait medallion, rimmed gold, silver or bronze on the podium",
        "@Surface.slot rounded-full text-fg-muted data-[rank=1]:@Surface.slot.selected",
    ),
    (
        "Leaderboard.rank",
        "a rank figure in the list",
        "@Type.figure text-xl text-fg-muted data-[rank=1]:text-gold-fg data-[rank=2]:text-silver-fg data-[rank=3]:text-bronze-fg",
    ),
    (
        "Leaderboard.row",
        "a ranked row: a dark plate, the player's own lit in the accent, promotion and demotion edged",
        "@Surface.row transition duration-control hover:bg-hover focus-visible:@Focus.ring data-selected:@Surface.row.selected data-you:@Surface.row.selected data-you:text-fg data-promote:inset-shadow-bar data-promote:text-fg data-demote:text-fg-subtle",
    ),
    (
        "Leaderboard.score",
        "a score figure",
        "@Type.figure text-end whitespace-nowrap text-fg",
    ),
    (
        "ModeSelect.art",
        "the bright glow behind a mode's medallion when it has no picture; grey when locked",
        "bg-radial from-fg/10 via-transparent to-transparent to-75% group-data-selected/mode:from-accent/35 group-data-locked/mode:from-transparent",
    ),
    (
        "ModeSelect.medallion",
        "a mode's icon medallion: a lit accent hex, gold when chosen, steel when locked",
        "@Surface.face text-fg transition duration-base group-hover/mode:scale-105 group-data-selected/mode:@Surface.face.accent group-data-selected/mode:shadow-glow group-data-selected/mode:shadow-accent/50 group-data-locked/mode:text-fg-subtle group-data-locked/mode:brightness-75",
    ),
    (
        "Controls.action",
        "an action's name on the controls screen, over the row label's type (Settings.label): faint when its binding is fixed, red on a conflict",
        "group-data-locked/row:text-fg-subtle group-data-conflict/row:text-danger",
    ),
    (
        "Controls.cell",
        "a binding cell holding its keycap plate: ringed in the accent while waiting for an input",
        "rounded-control data-listening:inset-ring-regular data-listening:inset-ring-accent-border",
    ),
    (
        "Controls.device",
        "a device column's heading (keyboard, gamepad): type over its column",
        "@Type.kicker text-fg-muted",
    ),
    (
        "Controls.row",
        "a binding's row: type on the stage, dim until the focus is in it (data-current), which the MenuList.indicator stands behind; its name is red on a conflict",
        "@Surface.row transition duration-control data-current:text-fg",
    ),
    (
        "SaveLoad.slot",
        "a save slot's row: type and its picture on the stage, not a card, dim until it is the current one (data-current), which the MenuList.indicator stands behind",
        "@Surface.plate text-fg-muted transition duration-control hover:brightness-110 focus-visible:@Focus.ring data-current:text-fg data-current:inset-ring-accent-border",
    ),
    (
        "Tutorial.pip",
        "a step segment of a tutorial's progress: lit for steps done",
        "@Surface.track data-on:@Surface.fill",
    ),
    (
        "Panel.window",
        "the window a panel stands in: its bands run edge to edge",
        "@Surface.window flex-col overflow-hidden",
    ),
    (
        "Panel.window.plate",
        "a panel as a card inside another window",
        "@Surface.plate flex-col overflow-hidden",
    ),
    (
        "Panel.header.plate",
        "a card's heading row: no band",
        "flex-row items-center gap-3 px-panel-tight pt-panel-tight",
    ),
    (
        "Panel.emblem",
        "the emblem before the heading: the motif, with the panel's icon in it",
        "relative size-10 items-center justify-center",
    ),
    (
        "Panel.emblem.plate",
        "a card's emblem: the icon alone",
        "relative size-6 items-center justify-center",
    ),
    (
        "Panel.emblem-edge",
        "the emblem's gilt edge",
        "@Surface.mark.gilt absolute inset-0.5 rounded-control",
    ),
    (
        "Panel.emblem-edge.plate",
        "a card has no emblem edge",
        "hidden",
    ),
    (
        "Panel.emblem-well",
        "the emblem's dark centre",
        "absolute inset-1.25 rotate-45 rounded-sm bg-layer-1",
    ),
    (
        "Panel.emblem-well.plate",
        "a card has no emblem centre",
        "hidden",
    ),
    (
        "Panel.emblem-icon",
        "the icon in the emblem",
        "size-5 text-accent-ink",
    ),
    (
        "Panel.emblem-icon.plate",
        "a card's icon",
        "size-5 text-fg-muted",
    ),
    (
        "Panel.subtitle",
        "the line under the heading",
        "@Type.kicker",
    ),
    (
        "Panel.strip",
        "the row under the band: tabs, a sort, a filter",
        "@Surface.strip flex-row items-center gap-2 min-h-11 px-5",
    ),
    ("Panel.body.tight", "a closer body", "p-panel-tight gap-sm"),
    ("Panel.body.flush", "a body to the window's edges", "p-0"),
    (
        "Screen.kicker",
        "the small accent line on the scene over or under a heading",
        "@Type.stage text-stroke-2 @Type.kicker text-hud-accent",
    ),
    (
        "Screen.line",
        "running text set on the scene",
        "text-stage-fg text-shadow-lift",
    ),
    (
        "Screen.mark",
        "the diamond on the scene: a bullet, the middle or ends of a ruled line",
        "@Surface.mark size-2 shrink-0",
    ),
    (
        "Screen.rule",
        "a short accent rule that fades in toward a mark",
        "h-px bg-linear-to-r from-transparent to-accent",
    ),
    (
        "Screen.rule.end",
        "the rule on the far side of the mark, fading out the other way",
        "bg-linear-to-l",
    ),
    (
        "Screen.divider",
        "a rule between groups set on the scene",
        "@Surface.rule",
    ),
    (
        "Title.tagline",
        "the line under a wordmark, set between the rule's diamonds",
        "@Type.stage text-stroke-2 @Type.kicker text-hud-accent text-base tracking-xl",
    ),
    (
        "MainMenu.name",
        "the player's name on the plate at the top end",
        "@Type.label @Type.stage text-xl",
    ),
    (
        "MainMenu.wallet",
        "a currency's well under the player's name",
        "@Surface.well rounded-capsule gap-1.5 h-7 ps-1 pe-2.5",
    ),
    (
        "MainMenu.amount",
        "a currency's amount in its well",
        "@Type.figure text-base",
    ),
    (
        "MainMenu.level",
        "the level's tag at the portrait's foot",
        "@Surface.tag @Type.figure text-xs text-accent-ink px-1.5 py-0.5",
    ),
    (
        "MainMenu.news",
        "the news plate at the bottom end; it lifts when pressable",
        "@Surface.plate transition duration-control hover:brightness-110 active:scale-press focus-visible:@Focus.ring",
    ),
    (
        "MainMenu.news-art",
        "the news picture's well across the plate's top",
        "@Surface.well rounded-none",
    ),
    (
        "MainMenu.news-shade",
        "the shade that fades the picture into the plate",
        "bg-linear-to-t from-plate-lo via-transparent to-transparent pointer-events-none",
    ),
    (
        "MainMenu.news-icon",
        "the news icon where there is no picture, and the chevron",
        "text-accent-ink",
    ),
    (
        "MainMenu.news-badge",
        "the badge over the news picture (Live)",
        "@Surface.face @Surface.face.danger @Type.label text-xs h-6 px-2 rounded-control",
    ),
    (
        "MainMenu.news-title",
        "the news line under its kicker",
        "font-display text-2xl font-bold leading-tight text-fg",
    ),
    (
        "MainMenu.news-dot",
        "a news slide's segment; the lit one is filled",
        "@Surface.track data-on:@Surface.fill",
    ),
    (
        "Title.shade",
        "the soft shade at the screen's middle, under the lockup",
        "bg-radial from-stage/70 via-scrim/45 via-45% to-transparent to-85%",
    ),
    (
        "Title.shade-top",
        "the shade that darkens the top of the key art",
        "bg-linear-to-b from-stage/55 via-transparent via-30% to-transparent",
    ),
    (
        "Title.shade-foot",
        "the shade that grounds the foot of the key art",
        "bg-linear-to-t from-stage via-scrim via-25% to-transparent to-65%",
    ),
    (
        "Title.legal",
        "the legal line at the foot",
        "text-caption text-stage-muted text-shadow-lift",
    ),
    (
        "Screen.title",
        "a heading set on the scene under a kicker: an objective, a place",
        "@Type.label @Type.stage text-display-sm leading-snug",
    ),
    (
        "Screen.step",
        "a step's line on the scene; a done one is struck through and quiet",
        "text-stage-fg font-medium text-shadow-lift data-done:line-through data-done:text-stage-muted data-done:font-normal",
    ),
    (
        "Screen.done",
        "the check before a done step",
        "text-stage-success",
    ),
    (
        "Screen.hint",
        "what a control does, beside its glyph on the scene",
        "@Type.label @Type.stage text-base",
    ),
    (
        "Hero.frame.primary",
        "the face of the one big action at rest: the accent",
        "@Surface.face.accent",
    ),
    (
        "GameOver.stat-label",
        "what a run figure counts, under it",
        "@Type.kicker text-stage-muted text-shadow-lift",
    ),
    (
        "GameOver.stat-icon",
        "the icon before a run figure",
        "text-stage-muted",
    ),
    (
        "GameOver.stat-rule",
        "the upright rule between two run figures",
        "bg-linear-to-b from-transparent via-border-strong to-transparent",
    ),
    (
        "GameOver.offer-title",
        "the revive offer's question",
        "@Type.label text-lg text-fg",
    ),
    (
        "ModeSelect.card",
        "a mode's socket; the selected one takes the gilt rim, a locked one stays put",
        "@Surface.slot rounded-panel transition duration-control focus-visible:@Focus.ring hover:-translate-y-xxs active:scale-press data-selected:@Surface.slot.selected data-locked:hover:translate-y-0",
    ),
    (
        "ModeSelect.ground",
        "the ground behind a mode's picture or medallion",
        "bg-linear-to-b from-stage-raised via-stage-surface to-stage",
    ),
    (
        "ModeSelect.shade",
        "the shade that lets a mode's words read over its picture",
        "bg-linear-to-b from-transparent from-40% via-stage/70 via-70% to-stage",
    ),
    (
        "ModeSelect.tag",
        "a mode's small label in its corner (Ranked, New), or its lock",
        "@Surface.tag @Type.label text-xs px-2 py-1",
    ),
    (
        "ModeSelect.name",
        "a mode's name",
        "@Type.title @Type.stage leading-tight",
    ),
    (
        "ModeSelect.line",
        "a mode's line under its name",
        "text-stage-fg text-shadow-lift",
    ),
    (
        "ModeSelect.reason",
        "why a mode is locked, with its lock",
        "@Type.label text-sm text-warn text-shadow-lift",
    ),
    (
        "Settings.name",
        "the focused setting's name over its help",
        "@Type.label text-2xl text-fg",
    ),
    (
        "Settings.help",
        "a setting's help and the screen's note",
        "text-fg-muted",
    ),
    (
        "Settings.note-icon",
        "the icon before the screen's note",
        "text-accent-ink",
    ),
    (
        "Settings.pending",
        "the words on the band while changes wait to be applied",
        "@Type.kicker",
    ),
    (
        "Settings.section",
        "a section's name over its run of rows",
        "@Type.kicker text-fg-subtle",
    ),
    (
        "Settings.rule",
        "the rule between two rows, and after a section's name",
        "@Surface.rule",
    ),
    (
        "Settings.split",
        "the upright rule between the rows and the details column",
        "bg-linear-to-b from-transparent via-border-strong to-transparent",
    ),
    (
        "Settings.bind",
        "a binding's capture button; it lights while it listens",
        "data-listening:@Surface.face data-listening:@Surface.face.accent",
    ),
    (
        "Controls.lock",
        "the lock beside an action the player cannot rebind",
        "text-fg-subtle",
    ),
    (
        "Controls.conflict",
        "the warning under an action bound twice",
        "@Type.label text-sm text-danger",
    ),
    (
        "Controls.listening",
        "the line under an action while it waits for an input",
        "@Type.label text-sm text-accent-ink animate-pulse",
    ),
    (
        "Hero.ready",
        "the big action when the game says it is the moment: a gilt glow that breathes",
        "shadow-slot-selected animate-breathe",
    ),
    (
        "SaveLoad.thumb",
        "the well a save's picture sits in",
        "@Surface.well",
    ),
    (
        "SaveLoad.thumb-icon",
        "the icon in a save's well where it has no picture (a plus on a free slot)",
        "text-accent-ink group-data-empty-slot/slot:text-fg-subtle",
    ),
    (
        "SaveLoad.title",
        "a save's title; a free slot's words are quieter",
        "@Type.label text-lg text-fg data-empty-slot:text-fg-muted",
    ),
    (
        "SaveLoad.tag",
        "the Auto tag beside an autosave's title",
        "@Surface.tag @Type.label text-xs px-1.5 py-0.5 text-accent-ink",
    ),
    (
        "SaveLoad.meta",
        "a save's place, time played and date",
        "text-sm tabular-nums text-fg-muted",
    ),
    (
        "Leaderboard.medal",
        "the diamond under a top-three place: gilt, silver or bronze",
        "rotate-45 rounded-control shadow-raise data-[rank=1]:bg-linear-to-b data-[rank=1]:from-accent-edge-hi data-[rank=1]:via-accent-active data-[rank=1]:to-accent-edge-lo data-[rank=2]:bg-linear-to-b data-[rank=2]:from-silver-hi data-[rank=2]:to-silver data-[rank=3]:bg-linear-to-b data-[rank=3]:from-bronze-hi data-[rank=3]:to-bronze",
    ),
    (
        "Leaderboard.name",
        "a player's name on their row and on the foot band",
        "@Type.label text-lg text-fg",
    ),
    (
        "Leaderboard.cut",
        "the words on a league's promotion or demotion line",
        "@Type.kicker data-[zone=promote]:text-success data-[zone=demote]:text-danger",
    ),
    (
        "Leaderboard.cut-rule",
        "a league's promotion or demotion line",
        "h-px data-[zone=promote]:bg-success/60 data-[zone=demote]:bg-danger/60",
    ),
    (
        "Leaderboard.league-icon",
        "the league's trophy on its banner",
        "text-accent-ink",
    ),
    (
        "Leaderboard.league-name",
        "the league's name on its banner",
        "@Type.title text-2xl text-accent-ink",
    ),
    (
        "Leaderboard.league-line",
        "the league's rule of promotion and its clock",
        "text-fg-muted",
    ),
    (
        "Confirm.warning",
        "the line that says confirming cannot be undone",
        "@Type.label text-base text-danger",
    ),
    (
        "Tutorial.art",
        "the well the step's picture sits in",
        "@Surface.well",
    ),
    (
        "Tutorial.text",
        "what the step asks the player to do",
        "text-fg",
    ),
    (
        "Tutorial.spot",
        "the shade over the rest of the screen while a step lights an element",
        "data-lit:bg-scrim",
    ),
    (
        "ResultsStage.grade-label",
        "the word under the grade's medallion",
        "@Type.kicker",
    ),
    (
        "ResultsStage.level",
        "the level's plate at the head of the progression",
        "@Surface.face @Surface.face.accent",
    ),
    (
        "ResultsStage.level-figure",
        "the level's figure on its plate",
        "@Type.figure text-accent-fill-fg",
    ),
    (
        "ResultsStage.level-label",
        "the level's words beside its bar",
        "@Type.label text-lg text-fg",
    ),
    (
        "ResultsStage.gained",
        "the XP gained, at the bar's end",
        "@Type.figure text-xl text-accent-ink",
    ),
    (
        "Results.tag",
        "a small label on a figure or a row (Best); its tone colours it",
        "@Surface.tag @Type.label text-xs px-1.5 py-0.5 data-[tone=gold]:text-accent-ink data-[tone=success]:text-success data-[tone=danger]:text-danger data-[tone=warn]:text-warn",
    ),
    (
        "Results.metric-label",
        "what a metric counts, over its figure",
        "@Type.kicker text-fg-muted",
    ),
    ("Results.figure", "a metric's figure", "@Type.figure"),
    (
        "Results.note",
        "a quiet line under a metric or the board",
        "text-fg-muted",
    ),
    (
        "Results.column",
        "a board column's name",
        "@Type.kicker text-fg-muted",
    ),
    (
        "Results.cell",
        "a board cell's words",
        "font-semibold tabular-nums",
    ),
    (
        "Results.heading",
        "a section's heading on the results (Rewards)",
        "@Type.label text-xl text-fg",
    ),
    (
        "Results.amount",
        "a reward's amount on its slot",
        "@Type.figure text-base text-accent-ink text-shadow-lift",
    ),
    (
        "Results.reward-name",
        "a reward's name under its slot",
        "font-semibold leading-snug text-fg",
    ),
    (
        "Screen.quiet",
        "quiet running text on the scene: lore, a legal line",
        "text-stage-muted text-shadow-lift",
    ),
    (
        "Splash.figure",
        "the boot progress figure over its track",
        "@Type.figure @Type.stage",
    ),
    (
        "Subtitles.scrim",
        "the soft shade behind the lines; it fades into the scene at every edge",
        "bg-radial from-stage-surface/60 via-stage-surface/30 via-45% to-transparent to-70%",
    ),
    (
        "Subtitles.speaker",
        "who speaks, over their words",
        "@Type.label @Type.stage text-hud-accent",
    ),
    (
        "Subtitles.line",
        "the spoken words; an older line steps back quieter",
        "@Type.stage font-semibold leading-snug group-data-past/line:text-stage-muted",
    ),
];
