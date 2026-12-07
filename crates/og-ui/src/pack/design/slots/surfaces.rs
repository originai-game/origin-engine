//! Screens, panels, sheets, dialogs, menus and the layout frames around them.

pub const SLOTS: &[(&str, &str)] = &[
    ("Screen.frame", ""),
    ("Modal.frame", ""),
    ("Modal.scrim", ""),
    (
        "MenuList.entry",
        "relative w-full justify-start py-2 px-4 @Surface.row text-fg-muted data-current:text-fg focus-visible:text-fg focus-visible:outline-hairline focus-visible:outline-transparent disabled:text-fg-subtle",
    ),
    (
        "MenuList.entry.stage",
        "text-stage-muted data-current:text-stage-fg focus-visible:text-stage-fg disabled:text-stage-muted/60",
    ),
    (
        "MenuList.entry.danger",
        "data-current:text-danger focus-visible:text-danger",
    ),
    (
        "MenuList.indicator",
        "absolute inset-0 pointer-events-none @Surface.row.selected",
    ),
    (
        "MenuList.indicator.danger",
        "from-danger/35 to-danger/5 inset-shadow-danger",
    ),
    (
        "MenuList.cursor",
        "absolute -start-1.5 top-1/2 -translate-y-1/2 size-3 @Surface.mark pointer-events-none",
    ),
    ("MenuList.cursor.danger", "bg-danger"),
    (
        "MenuList.label",
        "@Type.label text-start text-menu @sm/menu:text-menu-wide text-shadow-lift",
    ),
    (
        "MenuList.label.md",
        "text-menu-minor @sm/menu:text-menu-minor-wide",
    ),
    (
        "MenuList.line",
        "@Type.stage text-stroke-2 @Type.kicker text-accent text-start mt-1.5 whitespace-nowrap overflow-hidden",
    ),
    ("MenuList.chevron", "hidden"),
    ("Settings.label", "@Type.label text-start text-base"),
    (
        "Settings.medallion",
        "@Surface.control @Surface.control.accent shadow-accent-surface shadow-accent/50",
    ),
    (
        "Settings.preview-glow",
        "bg-radial from-accent/20 to-transparent to-70%",
    ),
    (
        "Settings.row",
        "@Surface.row transition duration-control data-current:text-fg",
    ),
    (
        "Settings.value",
        "@Type.figure text-accent-ink text-shadow-lift data-off:text-fg-muted",
    ),
    (
        "Dialog.scrim",
        "absolute inset-0 bg-scrim backdrop-blur-thin",
    ),
    (
        "Dialog.frame",
        "@Layout.pane @Surface.window @Frame.window flex-col w-pane-sm max-w-full max-h-full overflow-hidden m-auto shadow-overlay",
    ),
    (
        "Dialog.header",
        "@Surface.band flex-row items-center gap-3 min-h-12 ps-5 pe-3 py-2",
    ),
    (
        "Dialog.close",
        "size-control-sm shrink-0 rounded-control text-fg-muted hover:bg-hover hover:text-fg active:bg-pressed",
    ),
    ("Dialog.title", "@Type.title"),
    ("Dialog.content", "flex-col gap-3 px-5 py-4"),
    ("Dialog.body", "text-base leading-normal text-fg-muted"),
    (
        "Dialog.actions",
        "@Surface.strip @Surface.strip.foot flex-row flex-wrap items-center gap-2 min-h-12 px-5 py-2",
    ),
    (
        "Sheet.frame",
        "@Layout.pane @Surface.window @Frame.window flex-col gap-md w-full max-w-pane-lg max-h-full mx-auto mt-auto px-safe-gutter pt-sm pb-safe-gutter overflow-hidden rounded-none rounded-t-sheet shadow-overlay transition ease-out duration-base starting:translate-y-12 starting:opacity-0 exit:translate-y-12 exit:opacity-0 exit:duration-fast exit:ease-exit",
    ),
    (
        "Sheet.grabber",
        "self-center w-10 h-1.5 my-xs rounded-capsule bg-fg-subtle opacity-dim",
    ),
    ("Menu.backdrop", "absolute inset-0 bg-transparent"),
    (
        "Menu.frame",
        "@Layout.pane @Surface.plate flex-col w-pane-xs overflow-hidden p-1 shadow-float transition duration-instant ease-out starting:opacity-0 starting:scale-95 starting:-translate-y-1 exit:opacity-0 exit:duration-90",
    ),
    (
        "Menu.item",
        "flex-row items-center gap-2.5 min-h-control px-3 @Surface.row text-sm font-semibold transition duration-90 hover:@Surface.row.selected focus:@Surface.row.selected active:bg-pressed disabled:text-fg-subtle",
    ),
    ("Menu.item.danger", "text-danger"),
    (
        "Menu.indicator",
        "flex items-center justify-center size-4.5 shrink-0 text-accent opacity-0 checked:opacity-100",
    ),
    ("Menu.shortcut", "@Layout.content ms-auto ps-4"),
    ("Menu.separator", "@Surface.hairline my-1 mx-2"),
    ("Menu.label", "@Type.kicker px-3 pt-2 pb-1"),
    (
        "Tooltip.frame",
        "@Surface.plate max-w-pane-xs px-3 py-2 rounded-control text-sm font-semibold leading-snug shadow-float transition duration-instant ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:duration-90",
    ),
    (
        "Tooltip.arrow",
        "size-2 rotate-45 bg-layer-2 inset-ring-hairline inset-ring-border",
    ),
    (
        "Panel.header",
        "@Surface.band flex-row items-center gap-4 min-h-14 px-5 py-2",
    ),
    (
        "Panel.footer",
        "@Surface.strip @Surface.strip.foot flex-row flex-wrap items-center gap-3 min-h-11 px-5 py-1.5",
    ),
    ("Screen.veil", ""),
    ("Screen.veil.full", "bg-scrim"),
    ("Screen.hold", "backdrop-blur-regular backdrop-saturate-50"),
    ("Screen.glass", "bg-layer-1 backdrop-blur-regular"),
    ("Screen.mood", "pointer-events-none"),
    (
        "Screen.mood.neutral",
        "bg-radial from-accent/12 via-transparent to-transparent to-75%",
    ),
    (
        "Screen.mood.victory",
        "bg-radial from-gold/26 via-warn/10 to-transparent to-80%",
    ),
    (
        "Screen.mood.defeat",
        "bg-radial from-danger/28 via-danger/10 to-transparent to-80%",
    ),
    (
        "Screen.mood.accent",
        "bg-radial from-accent/26 via-accent/8 to-transparent to-80%",
    ),
    ("Screen.heading", "@Type.title text-display-lg"),
    ("Screen.heading.stage", "@Type.stage"),
    (
        "Screen.note",
        "@Type.kicker text-stage-muted text-shadow-lift",
    ),
    ("Title.crest", "text-accent text-shadow-lift"),
    (
        "Title.halo",
        "bg-radial from-gold/20 via-gold/6 via-35% to-transparent to-65%",
    ),
    (
        "Title.prompt-halo",
        "bg-radial from-stage-surface/80 via-stage-surface/40 to-transparent to-70%",
    ),
    (
        "Screen.prompt",
        "@Type.label @Type.stage flex-row items-center gap-x-md text-2xl animate-breathe",
    ),
    (
        "Screen.backdrop",
        "bg-stage-surface bg-linear-to-br from-info/40 via-stage-surface to-warn/35",
    ),
    (
        "Screen.glow",
        "bg-radial from-warn/30 via-warn/10 to-transparent to-90% animate-[breathe_9000ms]",
    ),
    ("Screen.ambience", "text-gold-hi/70 effect-ambience"),
    ("Screen.art", "animate-[breathe_28000ms]"),
    (
        "Screen.scene",
        "bg-linear-to-b from-stage/35 via-stage/10 to-stage/45",
    ),
    ("Screen.texture", ""),
    (
        "Screen.vignette",
        "bg-radial from-transparent via-transparent via-55% to-stage/82",
    ),
    (
        "Screen.veil.side",
        "@Surface.scrim portrait:bg-linear-to-t phone:bg-linear-to-t",
    ),
    ("Screen.veil.foot", "@Surface.scrim bg-linear-to-t"),
    ("Screen.figure", "@Type.figure @Type.stage text-display-3xl"),
    ("MenuList.frame", "flex-col"),
    ("Panel.body", "flex-col gap-md p-panel"),
    ("Panel.title", "@Type.title"),
    (
        "Hero.frame",
        "@Surface.face @Frame.button min-h-16 min-w-5xl max-w-full px-8 py-3 gap-x-4 overflow-hidden transition duration-fast hover:brightness-110 active:translate-y-0.5 active:shadow-held disabled:bg-none disabled:bg-layer-1 disabled:text-fg-subtle disabled:shadow-edge",
    ),
    (
        "Hero.frame.premium",
        "@State.selected @Surface.face.accent shadow-slot-selected",
    ),
    ("Hero.frame.secondary", "text-fg"),
    ("Hero.frame.danger", "@Surface.face.danger"),
    ("Hero.label", "@Type.label text-2xl font-black text-center"),
    (
        "Hero.charge",
        "absolute inset-x-4 bottom-1.5 h-1.5 @Surface.meter overflow-hidden",
    ),
    ("Layout.stack", "flex-col flex-none gap-md"),
    (
        "Layout.inline",
        "flex-row flex-wrap items-center flex-none gap-sm",
    ),
    ("Layout.grid", "grid auto-rows-max"),
    ("Layout.labelled", "grid-cols-[auto_minmax(0,1fr)]"),
    ("Layout.trailing", "grid-cols-[minmax(0,1fr)_auto]"),
    ("Layout.break", "basis-full"),
    ("Layout.content", "flex-none"),
    ("Layout.fill", "flex-1 min-w-0 min-h-0"),
    ("Layout.action", "flex-1 min-w-auto"),
    ("Layout.action.intrinsic", "flex-auto"),
    ("Layout.action.primary", "grow-[1.4]"),
    ("Layout.pane", "flex-initial min-w-0 min-h-0"),
    ("Layout.viewport", "flex-auto min-w-0 min-h-0"),
    (
        "Layout.document",
        "flex-col flex-none w-fit min-w-full min-h-full",
    ),
    ("Layout.text", "min-w-0 shrink"),
    ("Layout.overlay", "absolute inset-0"),
    ("Screen.stage", ""),
    ("Screen.header", ""),
    ("Screen.main", ""),
    ("Screen.aside", ""),
    ("Screen.footer", "pt-sm"),
    ("Screen.body", ""),
    (
        "Viewport.frame",
        "focus-visible:ring-regular focus-visible:ring-focus",
    ),
    (
        "Credits.heading",
        "@Type.title @Type.stage text-accent tracking-xl whitespace-nowrap",
    ),
    (
        "Credits.name",
        "@Type.stage font-display font-bold leading-tight",
    ),
    (
        "Credits.role",
        "@Type.kicker text-stage-muted text-shadow-lift",
    ),
    (
        "Controls.action",
        "group-data-locked/row:text-fg-subtle group-data-conflict/row:text-danger",
    ),
    (
        "Controls.cell",
        "rounded-control data-listening:inset-ring-regular data-listening:inset-ring-accent-border",
    ),
    ("Controls.device", "@Type.kicker text-fg-muted"),
    (
        "Controls.row",
        "@Surface.row transition duration-control data-current:text-fg",
    ),
    (
        "SaveLoad.slot",
        "@Surface.plate @Frame.card text-fg-muted transition duration-control hover:brightness-110 focus-visible:@Focus.ring data-current:text-fg data-current:inset-ring-accent-border",
    ),
    (
        "Panel.window",
        "@Surface.window @Frame.window flex-col overflow-hidden",
    ),
    (
        "Panel.window.plate",
        "@Surface.plate @Frame.card flex-col overflow-hidden",
    ),
    (
        "Panel.header.plate",
        "flex-row items-center gap-3 px-panel-tight pt-panel-tight",
    ),
    (
        "Panel.emblem",
        "relative size-10 items-center justify-center",
    ),
    (
        "Panel.emblem.plate",
        "relative size-6 items-center justify-center",
    ),
    (
        "Panel.emblem-edge",
        "@Surface.mark.gilt absolute inset-0.5 rounded-control",
    ),
    ("Panel.emblem-edge.plate", "hidden"),
    (
        "Panel.emblem-well",
        "absolute inset-1.25 rotate-45 rounded-sm bg-layer-1",
    ),
    ("Panel.emblem-well.plate", "hidden"),
    ("Panel.emblem-icon", "size-5 text-accent-ink"),
    ("Panel.emblem-icon.plate", "size-5 text-fg-muted"),
    ("Panel.subtitle", "@Type.kicker"),
    (
        "Panel.strip",
        "@Surface.strip flex-row items-center gap-2 min-h-11 px-5",
    ),
    ("Panel.body.tight", "p-panel-tight gap-sm"),
    ("Panel.body.flush", "p-0"),
    ("Screen.kicker", "@Type.kicker"),
    (
        "Screen.kicker.stage",
        "@Type.stage text-stroke-2 text-accent",
    ),
    ("Screen.line", "text-stage-fg text-shadow-lift"),
    ("Screen.mark", "@Surface.mark size-2 shrink-0"),
    (
        "Screen.rule",
        "h-px bg-linear-to-r from-transparent to-accent",
    ),
    ("Screen.rule.end", "bg-linear-to-l"),
    (
        "Title.tagline",
        "@Type.stage text-stroke-2 @Type.kicker text-accent text-base tracking-xl",
    ),
    (
        "Title.shade",
        "bg-radial from-stage/70 via-scrim/45 via-45% to-transparent to-85%",
    ),
    (
        "Title.shade-top",
        "bg-linear-to-b from-stage/55 via-transparent via-30% to-transparent",
    ),
    (
        "Title.shade-foot",
        "bg-linear-to-t from-stage via-scrim via-25% to-transparent to-65%",
    ),
    (
        "Title.legal",
        "text-caption text-stage-muted text-shadow-lift",
    ),
    (
        "Screen.title",
        "@Type.label @Type.stage text-display-sm leading-snug",
    ),
    (
        "Screen.step",
        "text-stage-fg font-medium text-shadow-lift data-done:line-through data-done:text-stage-muted data-done:font-normal",
    ),
    ("Screen.done", "text-stage-success"),
    ("Screen.hint", "@Type.label @Type.stage text-base"),
    ("Hero.frame.primary", "@Surface.face.accent"),
    ("Settings.name", "@Type.label text-2xl text-fg"),
    ("Settings.section", "@Type.kicker text-fg-subtle"),
    (
        "Settings.split",
        "bg-linear-to-b from-transparent via-border-strong to-transparent",
    ),
    (
        "Settings.bind",
        "data-listening:@Surface.control data-listening:@Surface.control.accent",
    ),
    ("Controls.lock", "text-fg-subtle"),
    ("Controls.conflict", "@Type.label text-sm text-danger"),
    (
        "Controls.listening",
        "@Type.label text-sm text-accent-ink animate-pulse",
    ),
    ("Hero.ready", "shadow-slot-selected animate-breathe"),
    (
        "SaveLoad.thumb-icon",
        "text-accent-ink group-data-empty-slot/slot:text-fg-subtle",
    ),
    (
        "SaveLoad.title",
        "@Type.label text-lg text-fg data-empty-slot:text-fg-muted",
    ),
    (
        "SaveLoad.tag",
        "@Surface.tag @Type.label text-xs px-1.5 py-0.5 text-accent-ink",
    ),
    ("SaveLoad.meta", "text-sm tabular-nums text-fg-muted"),
    ("Screen.quiet", "text-stage-muted text-shadow-lift"),
    (
        "Subtitles.scrim",
        "bg-radial from-stage-surface/60 via-stage-surface/30 via-45% to-transparent to-70%",
    ),
    ("Subtitles.speaker", "@Type.label @Type.stage text-accent"),
    (
        "Subtitles.line",
        "@Type.stage font-semibold leading-snug group-data-past/line:text-stage-muted",
    ),
];
