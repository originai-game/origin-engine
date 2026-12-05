//! Notifications, hints, toasts, flourishes and celebrations.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Flourish.glow",
        "emitted light, independent of the ink",
        "text-fx-gold",
    ),
    (
        "Flourish.glow.common",
        "common reveal light",
        "text-fx-common",
    ),
    (
        "Flourish.glow.uncommon",
        "uncommon reveal light",
        "text-fx-uncommon",
    ),
    ("Flourish.glow.rare", "rare reveal light", "text-fx-rare"),
    ("Flourish.glow.epic", "epic reveal light", "text-fx-epic"),
    (
        "Flourish.glow.legendary",
        "legendary reveal light",
        "text-fx-legendary",
    ),
    (
        "Flourish.glow.mythic",
        "mythic reveal light",
        "text-fx-mythic",
    ),
    (
        "Flourish.spark",
        "the bright core of emitted light",
        "text-fx-spark",
    ),
    (
        "Flourish.beam",
        "the beam's distance fade inside three target heights",
        "mask-[linear-gradient(to_bottom,transparent,black_35%,black_65%,transparent)]",
    ),
    (
        "Flourish.charge",
        "the inward reveal charge",
        "emitter-flourish-charge",
    ),
    (
        "Flourish.charge-glow",
        "the gathering reveal light",
        "emitter-flourish-charge-glow",
    ),
    (
        "Flourish.coin-glints",
        "the coin fountain's glints",
        "emitter-flourish-coin-glints",
    ),
    (
        "Flourish.coins",
        "the purchase fountain",
        "emitter-flourish-coins",
    ),
    (
        "Flourish.flash",
        "the impact flash",
        "emitter-flourish-flash",
    ),
    (
        "Flourish.glints",
        "the outward stars",
        "emitter-flourish-glints",
    ),
    (
        "Flourish.column",
        "the level-up column",
        "emitter-flourish-light-column",
    ),
    (
        "Flourish.motes",
        "the settling motes",
        "emitter-flourish-motes",
    ),
    (
        "Flourish.rays",
        "the backlight rays",
        "emitter-flourish-rays",
    ),
    ("Flourish.rise", "the rising stars", "emitter-flourish-rise"),
    (
        "Flourish.shards",
        "the reveal's shards",
        "emitter-flourish-shards",
    ),
    (
        "Flourish.ring",
        "the expanding impact ring",
        "emitter-flourish-shock-ring",
    ),
    (
        "Flourish.twinkle",
        "the highlight's stars",
        "emitter-flourish-twinkle",
    ),
    (
        "Flourish.wash",
        "the level-up's scene light",
        "emitter-flourish-wash",
    ),
    (
        "Flourish.target",
        "the opaque foreground protecting content from every effect",
        "",
    ),
    ("Flourish.pose", "the target's per-kind motion", ""),
    (
        "Flourish.pose.reveal",
        "anticipation before the reveal's 240ms burst",
        "animate-charge",
    ),
    (
        "Flourish.pose.purchase",
        "the purchase's confirmation",
        "animate-beat",
    ),
    (
        "Flourish.aura",
        "the highlight's light behind its foreground",
        "rounded-panel bg-accent opacity-dim shadow-glow-lg shadow-accent animate-pulse",
    ),
    (
        "Flourish.edge",
        "the highlight's perimeter sheen clip",
        "rounded-panel",
    ),
    (
        "Flourish.sheen",
        "the sheen visible only outside the protected target",
        "bg-linear-to-r from-transparent via-fx-sheen to-transparent animate-shimmer",
    ),
    (
        "Celebrate.confetti",
        "the falling confetti resource",
        "emitter-confetti",
    ),
    (
        "Celebrate.embers",
        "the rising level-up embers resource",
        "emitter-embers",
    ),
    (
        "Celebrate.firework",
        "each firework shell's resource",
        "emitter-firework",
    ),
    (
        "Celebrate.sparks",
        "the radial burst's resource",
        "emitter-sparks",
    ),
    (
        "Reward.pop",
        "a reward or a reveal arriving: how it pops in (in its turn under List.cascade)",
        "animate-pop",
    ),
    (
        "Attention.cue",
        "what a control plays once when it turns from disabled to enabled",
        "animate-nudge",
    ),
    (
        "Toast.stack",
        "the column game notifications stack in, at the top trailing corner",
        "absolute inset-0 @Layout.pane flex-col items-end p-safe-gutter pointer-events-none",
    ),
    (
        "Hint.bar",
        "the footer of input hints a full-screen built-in shows (A Select · B Back): a bevelled plate with display words",
        "flex-row flex-wrap items-center gap-x-6 gap-y-1 w-fit max-w-full @Type.label text-base text-fg",
    ),
    (
        "HintBar.stage",
        "the input hints as a full-screen built-in's legend (ScreenFooter): type along the band at the screen's foot, with no plate of their own; a light pack keeps its plate",
        "flex-row flex-wrap items-center gap-x-6 gap-y-1 max-w-full @Type.label @Type.stage text-base",
    ),
    (
        "HintBar.frame",
        "the input hint bar's plate (matches Hint.bar across every theme)",
        "flex-row flex-wrap items-center gap-x-6 gap-y-1 w-fit max-w-full @Type.label text-base text-fg",
    ),
    (
        "Hint.item",
        "one input hint in the footer: the binding's keycap and its words",
        "flex-row items-center gap-x-2.5",
    ),
    (
        "HintBar.action",
        "a hint a mouse or a finger can press (Apply, Delete): over Hint.item, the same words at rest, a lit plate while hovered or pressed",
        "-mx-2 -my-1 px-2 py-1 corner-cut rounded-control transition duration-instant hover:bg-hover hover:text-accent-ink active:bg-pressed active:scale-press",
    ),
    (
        "Celebrate.heading",
        "the heading's optional plate and entrance after the level badge",
        "animate-[zoom_320ms_280ms]",
    ),
    (
        "Celebrate.title",
        "the reward heading, clearing before the crest's exit",
        "@Type.stage @Type.title text-display-3xl phone:text-display-xl text-accent-hi leading-flat animate-[fade-out_100ms_1300ms]",
    ),
    (
        "Celebrate.stage",
        "the level-up composition's hold and exit",
        "animate-[fade-out_200ms_1400ms]",
    ),
    (
        "Celebrate.scrim",
        "scene dim and vignette behind the reward",
        "bg-scrim material-celebrate-scrim",
    ),
    (
        "Celebrate.shockwave",
        "the expanding ring at the badge's impact",
        "text-gold-hi emitter-celebrate-ring",
    ),
    (
        "Celebrate.flash",
        "the brief light at the badge's impact",
        "text-gold-hi emitter-celebrate-flash",
    ),
    (
        "Celebrate.light",
        "the backlight's entrance, independently of its slow turn",
        "animate-[pop_260ms_180ms]",
    ),
    (
        "Celebrate.backlight",
        "pack-owned radial light, always behind the opaque level badge",
        "bg-gold material-celebrate-light animate-[spin_20000ms]",
    ),
    (
        "Celebrate.impact",
        "the burst's large transient backlight",
        "bg-gold material-celebrate-light animate-[flash_900ms]",
    ),
    (
        "Celebrate.badge",
        "an opaque framed level number above all particles and rays",
        "animate-[zoom_400ms]",
    ),
    (
        "Celebrate.value",
        "the protected level number, clearing before the crest's exit",
        "@Type.figure @Type.stage text-display-4xl phone:text-display-3xl text-accent-hi animate-[fade-out_100ms_1300ms]",
    ),
    (
        "Celebrate.crest",
        "the pack's shaped opaque reward artwork behind the protected number",
        "nine-celebrate-crest",
    ),
    (
        "Results.metric",
        "One result metric, including score, race-player summary and combo; the pack owns its padding",
        "ps-md py-xs border-s border-border-strong",
    ),
    (
        "Results.row",
        "A classification or judgement row in the single canonical result board; the pack owns its padding",
        "@Surface.row min-h-row p-sm text-fg data-player:@Surface.row.selected data-dnf:text-fg-muted data-dsq:text-fg-muted data-judgement-perfect:text-gold data-judgement-great:text-hud-accent-ink data-judgement-good:text-boon-ink data-judgement-bad:text-warn data-judgement-miss:opacity-quiet",
    ),
    (
        "Results.actions",
        "Spacing of the pinned results action row; controls remain Button primitives",
        "gap-sm pt-md border-t border-outline inset-shadow-lit",
    ),
    (
        "Toast.stack.inline",
        "Toast.stack.inline",
        "relative inset-auto @Layout.content max-w-full max-h-full p-0",
    ),
    (
        "Notification.items",
        "Notification.items",
        "@Layout.content flex-col w-full gap-2",
    ),
    (
        "Notification.items.center",
        "Notification.items.center",
        "items-center",
    ),
    (
        "Notification.items.end",
        "Notification.items.end",
        "items-end",
    ),
    (
        "Notification.frame",
        "Notification.frame",
        "relative flex-row items-center gap-3 w-full max-w-120 min-w-0 transition duration-base ease-out starting:opacity-0 exit:opacity-0 exit:duration-instant",
    ),
    (
        "Notification.frame.toast",
        "a game notification banner (ToastStack): a bevelled plate led by its medallion that slides in from the trailing edge and slides back out",
        "@Surface.plate w-pane-sm max-w-full min-h-control-lg ps-2 pe-4 py-2 gap-3 pointer-events-auto starting:translate-x-12 starting:translate-y-0 rtl:starting:-translate-x-12 data-leaving:translate-x-12 rtl:data-leaving:-translate-x-12 data-leaving:opacity-0",
    ),
    (
        "Notification.frame.notice",
        "Notification.frame.notice",
        "@Surface.plate max-w-90 ps-4 pe-1 py-2 overflow-hidden pointer-events-auto",
    ),
    (
        "Notification.frame.compact",
        "Notification.frame.compact",
        "@Surface.plate w-auto max-w-full ps-4 pe-3 py-2 min-h-control overflow-hidden pointer-events-auto ease-exit data-leaving:translate-x-8 rtl:data-leaving:-translate-x-8 data-leaving:opacity-0",
    ),
    (
        "Notification.frame.banner",
        "Notification.frame.banner",
        "justify-center @Surface.scrim.center px-20 py-2 pointer-events-none starting:-translate-y-3 data-leaving:opacity-0 data-leaving:-translate-y-3",
    ),
    (
        "Notification.frame.announcement",
        "Notification.frame.announcement",
        "flex-col max-w-140 gap-2 items-center text-center pointer-events-none duration-slow starting:scale-enter",
    ),
    ("Notification.ink", "Notification.ink", "text-info"),
    (
        "Notification.ink.neutral",
        "Notification.ink.neutral",
        "text-fg-muted",
    ),
    (
        "Notification.ink.info",
        "Notification.ink.info",
        "text-info",
    ),
    (
        "Notification.ink.accent",
        "Notification.ink.accent",
        "text-hud-accent-ink",
    ),
    (
        "Notification.ink.success",
        "Notification.ink.success",
        "text-success",
    ),
    (
        "Notification.ink.warn",
        "Notification.ink.warn",
        "text-warn",
    ),
    (
        "Notification.ink.danger",
        "Notification.ink.danger",
        "text-danger",
    ),
    (
        "Notification.ink.epic",
        "Notification.ink.epic",
        "text-epic",
    ),
    (
        "Notification.ink.legendary",
        "Notification.ink.legendary",
        "text-legendary",
    ),
    (
        "Notification.stage-ink",
        "a notification's tone as ink over the scene (a banner, an announcement): the stage inks, luminous whatever the palette's tone",
        "text-stage-info",
    ),
    (
        "Notification.stage-ink.neutral",
        "the neutral tone over the scene",
        "text-stage-muted",
    ),
    (
        "Notification.stage-ink.info",
        "the info tone over the scene",
        "text-stage-info",
    ),
    (
        "Notification.stage-ink.accent",
        "the accent tone over the scene",
        "text-hud-accent",
    ),
    (
        "Notification.stage-ink.success",
        "the success tone over the scene",
        "text-stage-success",
    ),
    (
        "Notification.stage-ink.warn",
        "the warning tone over the scene",
        "text-stage-warn",
    ),
    (
        "Notification.stage-ink.danger",
        "the danger tone over the scene",
        "text-stage-danger",
    ),
    (
        "Notification.stage-ink.epic",
        "the epic tone over the scene",
        "text-stage-epic",
    ),
    (
        "Notification.stage-ink.legendary",
        "the legendary tone over the scene",
        "text-stage-legendary",
    ),
    (
        "Notification.rail",
        "Notification.rail",
        "absolute start-0 inset-y-0 w-1 bg-current",
    ),
    (
        "Notification.socket",
        "the medallion a notification's icon stands in",
        "@Layout.content relative size-8 shrink-0 flex-row items-center justify-center",
    ),
    (
        "Notification.socket.notice",
        "Notification.socket.notice",
        "size-12",
    ),
    (
        "Notification.socket.banner",
        "Notification.socket.banner",
        "size-12",
    ),
    (
        "Notification.socket.toast",
        "a game notification's medallion: a bevelled octagon plate ringed in the tone's ink",
        "size-12 animate-pop",
    ),
    (
        "Notification.mark",
        "Notification.mark",
        "size-icon-sm @Layout.content",
    ),
    (
        "Notification.mark.banner",
        "Notification.mark.banner",
        "size-icon-lg",
    ),
    (
        "Notification.mark.toast",
        "the icon in a game notification's medallion",
        "size-icon-lg",
    ),
    (
        "Notification.image",
        "Notification.image",
        "size-full rounded-control shadow-edge",
    ),
    (
        "Notification.body",
        "Notification.body",
        "@Layout.fill flex-col gap-0.5",
    ),
    (
        "Notification.body.announcement",
        "Notification.body.announcement",
        "@Layout.content w-full items-center gap-1",
    ),
    (
        "Notification.kicker",
        "the short display word over a notification's title (ACHIEVEMENT, FRIEND)",
        "@Layout.text @Type.kicker truncate",
    ),
    (
        "Notification.title",
        "a notification's title",
        "@Layout.text @Type.label text-base text-fg truncate",
    ),
    (
        "Notification.title.notice",
        "Notification.title.notice",
        "text-sm whitespace-normal",
    ),
    (
        "Notification.title.compact",
        "Notification.title.compact",
        "whitespace-normal",
    ),
    (
        "Notification.title.toast",
        "a game notification's title: display words in the foreground ink",
        "text-lg leading-tight whitespace-normal",
    ),
    (
        "Notification.title.banner",
        "a banner's title: stage type over the banner's shade",
        "@Type.stage text-stroke-2",
    ),
    (
        "Notification.title.announcement",
        "an announcement's title: stage type, large and centred on the scene",
        "@Type.stage text-7xl phone:text-display-md leading-tight tracking-wide text-balance whitespace-normal text-center",
    ),
    (
        "Notification.description",
        "Notification.description",
        "@Layout.text text-sm text-fg-muted whitespace-normal",
    ),
    (
        "Notification.description.notice",
        "Notification.description.notice",
        "text-base font-semibold text-fg",
    ),
    (
        "Notification.description.banner",
        "Notification.description.banner",
        "truncate text-stage-muted",
    ),
    (
        "Notification.description.announcement",
        "Notification.description.announcement",
        "@Type.stage @Type.kicker text-hud-accent text-reading phone:text-sm text-balance text-center",
    ),
    (
        "Notification.rule",
        "Notification.rule",
        "@Surface.rule w-64 via-accent",
    ),
    (
        "Notification.dismiss",
        "Notification.dismiss",
        "@Layout.content @Surface.key focus-visible:@Focus.ring self-center flex-row items-center justify-center size-6 hover:brightness-110 active:brightness-90",
    ),
    (
        "Notification.press",
        "Notification.press",
        "absolute inset-0 min-h-0 p-0 rounded-card",
    ),
    (
        "Notification.dismiss-press",
        "the dismiss button's motion and press",
        "transition duration-instant active:scale-press",
    ),
    (
        "Notification.motion",
        "how a notification enters and leaves",
        "transition duration-base ease-out starting:opacity-0 starting:-translate-y-sm starting:scale-95 exit:opacity-0 exit:-translate-y-sm exit:duration-fast data-leaving:opacity-0 data-leaving:-translate-y-sm",
    ),
    (
        "Notification.emblem",
        "the diamond emblem that holds a notification's glyph",
        "@Surface.slot rotate-45 rounded-control",
    ),
    (
        "Notification.emblem.legendary",
        "the emblem of a legendary notice: gilt",
        "@Surface.slot.selected rotate-45 rounded-control",
    ),
    (
        "Celebrate.underline",
        "the rule under the level-up's title, capped with diamonds",
        "animate-[fade-out_100ms_1300ms]",
    ),
    (
        "Celebrate.mark",
        "a diamond capping each end of the title's rule",
        "@Surface.mark size-3",
    ),
    (
        "Celebrate.rule",
        "the gilt rule under the title",
        "relative @Surface.rule h-0.5 via-accent",
    ),
    (
        "Celebrate.sweep",
        "the sheen sweeping along the title's rule",
        "bg-linear-to-r from-transparent via-fx-sheen to-transparent animate-shimmer",
    ),
];
