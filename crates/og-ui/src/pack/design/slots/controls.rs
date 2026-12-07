//! Controls and the plates, cards, rows and chips they stand on.

pub const SLOTS: &[(&str, &str)] = &[
    ("Press.feedback", ""),
    ("List.cascade", ""),
    ("List.item", "animate-rise"),
    ("Cursor.glide", ""),
    ("Tab.indicator", ""),
    ("Count.roll", ""),
    (
        "Focus.ring",
        "outline-thick outline-focus outline-offset-2 transition duration-instant",
    ),
    (
        "Button.plate",
        "@Surface.face @Frame.button @Type.label transition duration-instant hover:from-layer-4 hover:to-layer-3 hover:shadow-raise-hover active:translate-y-0.5 active:bg-none active:bg-layer-1 active:shadow-held aria-pressed:bg-none aria-pressed:bg-accent-surface aria-pressed:text-accent-ink selected:bg-none selected:bg-accent-surface selected:text-accent-ink disabled:text-fg-subtle disabled:bg-none disabled:bg-fill disabled:shadow-edge aria-busy:cursor-wait",
    ),
    (
        "Button.plate.primary",
        "@Surface.face.accent text-shadow-none hover:from-accent-hi hover:via-accent-hover hover:to-accent-lo hover:brightness-105 hover:shadow-raise-hover active:bg-linear-to-b active:from-accent-active active:to-accent-lo aria-pressed:bg-linear-to-b selected:bg-linear-to-b aria-pressed:text-accent-fg selected:text-accent-fg",
    ),
    (
        "Button.plate.danger",
        "@Surface.face.danger hover:from-danger-hi hover:to-danger-lo hover:brightness-110 active:bg-linear-to-b active:brightness-90 aria-pressed:bg-linear-to-b selected:bg-linear-to-b aria-pressed:text-danger-fill-fg selected:text-danger-fill-fg",
    ),
    (
        "Button.plate.warning",
        "text-warn-fg bg-linear-to-b from-warn-hi to-warn-lo hover:from-warn-hi hover:to-warn-lo hover:brightness-110 active:bg-linear-to-b active:brightness-90 aria-pressed:bg-linear-to-b selected:bg-linear-to-b",
    ),
    (
        "Button.plate.contrast",
        "text-fg-inverse bg-linear-to-b from-fg to-fg-muted hover:from-fg hover:to-fg-muted hover:brightness-110 active:bg-linear-to-b active:brightness-90",
    ),
    (
        "Button.plate.outline",
        "nine-none bg-tex-none text-fg bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-hover hover:shadow-none active:bg-none active:bg-pressed disabled:bg-none disabled:bg-transparent disabled:inset-ring-0 inset-ring-hairline inset-ring-border-strong hover:inset-ring-border-strong",
    ),
    (
        "Button.plate.ghost",
        "nine-none bg-tex-none text-fg bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-hover hover:shadow-none active:bg-none active:bg-pressed disabled:bg-none disabled:bg-transparent disabled:inset-ring-0 disabled:shadow-none",
    ),
    (
        "Button.plate.ghost-muted",
        "nine-none bg-tex-none text-fg-muted hover:text-fg bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-hover hover:shadow-none active:bg-none active:bg-pressed disabled:bg-none disabled:bg-transparent disabled:inset-ring-0 disabled:shadow-none",
    ),
    (
        "Button.plate.ghost-faint",
        "nine-none bg-tex-none text-fg-subtle hover:text-fg-muted bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-hover hover:shadow-none active:bg-none active:bg-pressed disabled:bg-none disabled:bg-transparent disabled:inset-ring-0 disabled:shadow-none",
    ),
    (
        "Button.spinner",
        "size-5 shrink-0 rounded-capsule border-thick border-current border-t-transparent animate-spin",
    ),
    ("Button.glyph", "@Layout.content -ms-1"),
    (
        "Button.cost",
        "@Layout.content @Surface.well flex-row items-center gap-1 ms-1 px-2 py-0.5 rounded-control inset-ring-hairline inset-ring-border @Type.figure font-bold text-sm leading-tight whitespace-nowrap",
    ),
    ("Button.cost-icon", "size-icon-sm shrink-0 text-accent-ink"),
    (
        "Button.badge",
        "@Layout.content @Surface.control @Surface.control.danger @Type.label ms-1 px-1.5 py-0.5 rounded-control text-xs animate-pop",
    ),
    (
        "Checkbox.indicator",
        "flex items-center justify-center size-8 shrink-0 @Surface.well rounded-control transition duration-instant group-hover/checkbox:inset-ring-regular group-hover/checkbox:inset-ring-accent-border group-active/checkbox:scale-press checked:inset-ring-regular checked:inset-ring-accent-border indeterminate:inset-ring-regular indeterminate:inset-ring-accent-border aria-invalid:inset-ring-regular aria-invalid:inset-ring-danger disabled:opacity-50",
    ),
    ("Checkbox.mark", "size-3.5 @Surface.mark shadow-glow-sm"),
    (
        "Checkbox.dash",
        "w-3.5 h-1 rounded-capsule bg-accent shadow-edge",
    ),
    (
        "Switch.track",
        "relative flex-row items-center w-28 h-10 shrink-0 @Surface.well rounded-control transition duration-200 group-hover/switch:inset-ring-regular group-hover/switch:inset-ring-accent-border group-active/switch:scale-press disabled:opacity-50",
    ),
    (
        "Switch.range",
        "absolute top-1/2 -translate-y-1/2 end-5 size-2 @Surface.mark bg-fg-subtle/40 transition duration-200 checked:end-auto checked:start-5 checked:size-2.5 checked:bg-accent checked:shadow-glow-sm",
    ),
    (
        "Switch.thumb",
        "absolute top-1 start-1 flex-row items-center justify-center w-13 h-8 @Surface.control rounded-control transition-transform ease-spring-[520,32] group-active/switch:scale-95 checked:translate-x-13 rtl:checked:-translate-x-13 checked:@Surface.control.accent",
    ),
    ("Switch.state", "@Type.label text-sm"),
    ("Tab.list", "flex-row items-stretch gap-1"),
    ("Tab.list.underline", ""),
    ("Tab.list.pills", "gap-2"),
    (
        "Tab.item",
        "relative flex-row items-center justify-center gap-2 min-h-control-lg px-4 shrink-0 whitespace-nowrap @Type.label text-lg text-fg-subtle transition duration-instant hover:text-fg active:text-fg selected:text-fg selected:text-shadow-accent-surface disabled:text-fg-subtle disabled:opacity-60",
    ),
    ("Tab.item.underline", "min-h-control text-base"),
    (
        "Tab.item.pills",
        "@Surface.face @Frame.button min-h-control px-4 text-base text-fg hover:from-layer-4 hover:to-layer-3 selected:bg-linear-to-b selected:from-accent-hi selected:via-accent selected:to-accent-lo selected:text-accent-fg selected:text-shadow-none",
    ),
    (
        "Tab.mark",
        "inset-x-2 top-auto bottom-0 h-0.75 rounded-capsule bg-linear-to-r from-transparent via-accent to-transparent shadow-glow-sm",
    ),
    ("Tab.mark.underline", ""),
    (
        "Tab.count",
        "@Type.figure font-bold text-xs tracking-normal -mt-2 opacity-muted",
    ),
    (
        "Tab.dot",
        "size-2 shrink-0 @Surface.mark bg-danger shadow-glow-sm shadow-danger/60 animate-pulse",
    ),
    (
        "Tab.bumper",
        "@Layout.content flex-row items-center justify-center px-2 min-h-control-lg rounded-control transition duration-instant hover:bg-hover",
    ),
    (
        "Toggle.item",
        "flex-row items-center justify-center gap-2 min-h-control min-w-control px-5 @Surface.face @Frame.button @Type.label rounded-control text-base text-fg-muted transition duration-instant hover:text-fg hover:from-layer-4 hover:to-layer-3 active:translate-y-px active:shadow-held aria-pressed:@Surface.face.accent checked:@Surface.face.accent disabled:text-fg-subtle disabled:opacity-60",
    ),
    ("ToggleGroup.frame", "flex-row items-stretch gap-2"),
    (
        "Toolbar.frame",
        "@Surface.plate flex-row items-center gap-1.5 p-1.5 rounded-field",
    ),
    (
        "Toolbar.separator",
        "self-stretch w-0.5 my-1 bg-linear-to-b from-transparent via-border-strong to-transparent",
    ),
    (
        "Slider.track",
        "relative grow h-3 @Surface.meter disabled:opacity-50",
    ),
    ("Slider.range", "absolute top-0 h-full @Surface.fill"),
    (
        "Slider.segment",
        "absolute inset-y-0 w-0.5 -translate-x-1/2 rtl:translate-x-1/2 bg-scrim/55 data-passed:bg-scrim/35 pointer-events-none",
    ),
    (
        "Slider.thumb",
        "absolute top-1/2 flex items-center justify-center w-4 h-8 -translate-x-1/2 -translate-y-1/2 @Surface.control rounded-control transition-transform duration-instant group-hover/slider:scale-105 group-active/slider:scale-110 group-focus-visible/slider:@Surface.control.accent disabled:opacity-50",
    ),
    ("Slider.grip", "w-0.5 h-3.5 rounded-capsule bg-scrim/70"),
    (
        "Slider.value",
        "@Layout.content @Type.figure min-w-16 text-end text-2xl",
    ),
    (
        "Slider.bubble",
        "@Surface.plate @Type.figure px-2.5 py-1 rounded-control text-lg shadow-float",
    ),
    (
        "OptionCycle.frame",
        "gap-2 min-h-control-lg text-fg transition duration-instant disabled:text-fg-subtle disabled:opacity-50",
    ),
    (
        "OptionCycle.arrow",
        "flex items-center justify-center size-control-sm shrink-0 @Surface.control rounded-control transition duration-instant hover:from-layer-4 hover:to-layer-3 active:translate-y-px active:shadow-held group-focus-visible/cycle:@Surface.control.accent disabled:text-fg-subtle disabled:opacity-40",
    ),
    ("OptionCycle.value", "@Type.label text-2xl text-center"),
    (
        "OptionCycle.detail",
        "text-sm text-fg-muted text-center leading-snug",
    ),
    (
        "OptionCycle.pips",
        "flex-row items-center justify-center gap-2 h-2.5",
    ),
    (
        "OptionCycle.pip",
        "size-1.5 rotate-45 bg-fg-subtle/40 transition duration-instant",
    ),
    ("OptionCycle.pip.on", "size-2 @Surface.mark shadow-glow-sm"),
    (
        "NumberInput.frame",
        "flex-row items-center gap-1 p-1 @Surface.well focus-within:inset-ring-regular focus-within:inset-ring-accent-border disabled:opacity-50",
    ),
    (
        "NumberInput.field",
        "grow min-w-0 px-2 text-center @Type.figure text-2xl focus-visible:bg-hover",
    ),
    (
        "NumberInput.step",
        "flex items-center justify-center size-control shrink-0 @Surface.control rounded-control @Type.label text-xl transition duration-instant hover:from-layer-4 hover:to-layer-3 focus-visible:@Surface.control.accent active:translate-y-px active:shadow-held disabled:text-fg-subtle disabled:opacity-40",
    ),
    (
        "Scrollbar.track",
        "absolute z-10 top-1 bottom-1 end-0.5 w-2.5 flex-col items-center pointer-coarse:w-1.5",
    ),
    (
        "Scrollbar.track.horizontal",
        "absolute z-10 start-1 end-1 bottom-0.5 h-2.5 flex-row items-center pointer-coarse:h-1.5",
    ),
    (
        "Scrollbar.thumb",
        "w-1 rounded-capsule bg-fg-subtle opacity-muted transition duration-instant hover:scale-x-150 hover:opacity-90 active:scale-x-150 active:opacity-100",
    ),
    (
        "Scrollbar.thumb.horizontal",
        "h-1 rounded-capsule bg-fg-subtle opacity-muted transition duration-instant hover:scale-y-150 hover:opacity-90 active:scale-y-150 active:opacity-100",
    ),
    (
        "Select.trigger",
        "flex-row items-center gap-2 min-h-control-lg text-fg transition duration-instant aria-expanded:text-accent-ink aria-invalid:text-danger disabled:text-fg-subtle disabled:opacity-50 aria-invalid:inset-shadow-underline aria-invalid:inset-shadow-danger",
    ),
    (
        "Select.arrow",
        "flex items-center justify-center size-control-sm shrink-0 @Surface.control rounded-control transition duration-instant hover:from-layer-4 hover:to-layer-3 active:translate-y-px active:shadow-held group-focus-visible/select:@Surface.control.accent",
    ),
    ("Select.value", "@Type.label text-lg text-center"),
    (
        "Select.list",
        "@Surface.plate flex-col gap-0.5 p-1.5 shadow-float transition duration-instant ease-out starting:opacity-0 starting:-translate-y-1 exit:opacity-0",
    ),
    (
        "Select.option",
        "flex-row items-center gap-3 min-h-control px-4 @Surface.row text-base font-semibold hover:@Surface.row.selected focus:@Surface.row.selected active:bg-pressed selected:text-fg selected:font-bold disabled:text-fg-subtle disabled:opacity-60",
    ),
    (
        "Title.wordmark",
        "@Type.title text-stage-fg bg-linear-to-b from-stage-fg via-gold-hi to-accent bg-clip-text text-shadow-soft",
    ),
    (
        "InputGlyph.key",
        "@Surface.key px-2 py-0.5 uppercase transition duration-instant group-data-pressed/glyph:translate-y-xxs group-data-pressed/glyph:bg-none group-data-pressed/glyph:bg-accent group-data-pressed/glyph:text-accent-fg group-data-pressed/glyph:shadow-accent-surface group-data-disabled/glyph:grayscale group-data-disabled/glyph:opacity-muted",
    ),
    (
        "InputGlyph.key.badge",
        "bg-none @Surface.well text-fg rounded-control font-mono font-bold px-1.5 py-0 uppercase transition duration-instant group-data-pressed/glyph:bg-accent group-data-pressed/glyph:text-accent-fg group-data-disabled/glyph:opacity-muted",
    ),
    (
        "Card.frame",
        "@Surface.plate @Frame.card flex-col overflow-hidden",
    ),
    ("Card.header", "@Surface.band rounded-control px-3 py-1.5"),
    ("Card.art", "@Surface.well rounded-control overflow-hidden"),
    ("Card.rules", "px-3 py-2 text-xs leading-snug text-fg-muted"),
    (
        "Card.cost",
        "@Type.figure text-sm @Surface.control.accent rounded-full shadow-raise inset-ring-hairline inset-ring-accent-edge-hi",
    ),
    ("Card.rarity", ""),
    (
        "Card.rarity.common",
        "border-regular border-gradient-[linear-gradient(180deg,var(--color-edge-hi),var(--color-edge-lo))]",
    ),
    (
        "Card.rarity.uncommon",
        "border-regular @Surface.rim.uncommon",
    ),
    ("Card.rarity.rare", "border-regular @Surface.rim.rare"),
    (
        "Card.rarity.epic",
        "border-regular @Surface.rim.epic shadow-accent-surface shadow-epic/40",
    ),
    (
        "Card.rarity.legendary",
        "border-regular @Surface.rim.legendary surface-filigree shadow-accent-surface shadow-legendary/45",
    ),
    (
        "Card.rarity.mythic",
        "border-regular @Surface.rim.mythic surface-filigree shadow-accent-surface shadow-mythic/50",
    ),
    (
        "Plate.frame",
        "@Surface.plate @Frame.card px-plate-x py-plate-y",
    ),
    ("Plate.frame.tag", "px-plate-tag-x py-plate-tag-y"),
    (
        "Tile.frame",
        "@Surface.slot @Frame.slot transition duration-control hover:brightness-115 active:bg-tile-pressed selected:@State.selected",
    ),
    (
        "Tile.face",
        "@Surface.well rounded-control overflow-hidden bg-layer-1/60 shadow-none",
    ),
    ("Tile.rarity", ""),
    (
        "Tile.rarity.common",
        "border-gradient-[linear-gradient(180deg,var(--color-edge-hi),var(--color-edge-lo))]",
    ),
    (
        "Tile.rarity.uncommon",
        "@Surface.rim.uncommon bg-radial from-uncommon/12 to-transparent",
    ),
    (
        "Tile.rarity.rare",
        "@Surface.rim.rare bg-radial from-rare/15 to-transparent",
    ),
    (
        "Tile.rarity.epic",
        "@Surface.rim.epic bg-radial from-epic/18 to-transparent",
    ),
    (
        "Tile.rarity.legendary",
        "@Surface.rim.legendary surface-filigree bg-radial from-legendary/22 to-transparent shadow-glow-sm shadow-legendary/35",
    ),
    (
        "Tile.rarity.mythic",
        "@Surface.rim.mythic surface-filigree bg-radial from-mythic/25 to-transparent shadow-glow-sm shadow-mythic/50",
    ),
    (
        "Tile.badge",
        "@Surface.tag px-1.25 py-0 bg-well text-2xs font-bold tabular-nums",
    ),
    ("Tile.cooldown", "nine-tile bg-scrim opacity-sweep"),
    (
        "Tile.count",
        "text-lg leading-none font-bold tabular-nums text-fg text-shadow-tag",
    ),
    (
        "Avatar.frame",
        "@Surface.ring @Frame.ring overflow-hidden text-fg-muted",
    ),
    ("Avatar.frame.circle", "rounded-full"),
    (
        "Field.frame",
        "@Surface.well min-h-control-lg px-4 py-2 text-lg placeholder:text-fg-subtle data-readonly:bg-transparent data-readonly:shadow-none data-readonly:inset-ring-hairline data-readonly:inset-ring-border-muted aria-invalid:inset-ring-regular aria-invalid:inset-ring-danger focus:inset-ring-regular focus:inset-ring-accent focus-within:inset-ring-regular focus-within:inset-ring-accent focus-visible:inset-ring-thick focus-visible:inset-ring-focus disabled:opacity-50",
    ),
    (
        "Field.area",
        "@Surface.well min-h-control-lg px-4 py-2 text-lg placeholder:text-fg-subtle data-readonly:bg-transparent data-readonly:shadow-none data-readonly:inset-ring-hairline data-readonly:inset-ring-border-muted aria-invalid:inset-ring-regular aria-invalid:inset-ring-danger focus:inset-ring-regular focus:inset-ring-accent focus-visible:inset-ring-thick focus-visible:inset-ring-focus disabled:opacity-50",
    ),
    ("Field.label", "@Type.label text-sm text-fg-muted"),
    ("Field.hint", "text-sm text-fg-muted"),
    ("Field.error", "text-sm font-bold text-danger"),
    (
        "Badge.frame",
        "@Surface.tag @Type.label min-w-6 h-6 px-2 text-xs whitespace-nowrap",
    ),
    ("Badge.frame.neutral", ""),
    (
        "Badge.frame.accent",
        "text-accent-ink inset-ring-accent-border",
    ),
    (
        "Badge.frame.success",
        "text-success inset-ring-success-border",
    ),
    ("Badge.frame.warn", "text-warn inset-ring-warn-border"),
    ("Badge.frame.danger", "text-danger inset-ring-danger-border"),
    ("Badge.frame.info", "text-info inset-ring-info-border"),
    ("Badge.frame.gold", "text-gold inset-ring-gold-border"),
    ("Badge.frame.silver", "text-silver inset-ring-silver-border"),
    ("Badge.frame.bronze", "text-bronze inset-ring-bronze-border"),
    ("Badge.frame.epic", "text-epic inset-ring-epic/45"),
    (
        "Badge.frame.legendary",
        "text-legendary inset-ring-legendary/45",
    ),
    ("Badge.frame.mythic", "text-mythic inset-ring-mythic/45"),
    (
        "Badge.frame.muted",
        "bg-layer-2 text-fg-muted inset-ring-border-muted",
    ),
    ("Badge.dot", "size-2.5 @Surface.mark bg-fg-muted"),
    ("Badge.dot.neutral", "bg-fg-muted"),
    ("Badge.dot.accent", "bg-accent"),
    ("Badge.dot.success", "bg-success"),
    ("Badge.dot.warn", "bg-warn"),
    ("Badge.dot.danger", "bg-danger"),
    ("Badge.dot.info", "bg-info"),
    ("Badge.dot.gold", "bg-gold"),
    ("Badge.dot.silver", "bg-silver"),
    ("Badge.dot.bronze", "bg-bronze"),
    ("Badge.dot.epic", "bg-epic"),
    ("Badge.dot.legendary", "bg-legendary"),
    ("Badge.dot.mythic", "bg-mythic"),
    ("Badge.dot.muted", "bg-fg-subtle"),
    ("Divider.line", "@Surface.hairline h-auto"),
    ("Divider.label", "@Type.label text-sm text-fg-muted"),
    ("IconButton.frame", "rounded-button"),
    (
        "RichText.keyword",
        "rounded-control underline decoration-dotted underline-offset-2 transition duration-instant hover:bg-layer-3 focus-visible:bg-layer-3 focus-visible:inset-ring-regular focus-visible:inset-ring-accent",
    ),
    (
        "RichText.gloss",
        "@Surface.plate flex-col gap-0.5 py-2 px-3 text-sm shadow-float",
    ),
    (
        "Row.frame",
        "@Surface.row text-fg border-b border-border-muted",
    ),
    ("Row.frame.selected", "@Surface.row.selected"),
    ("Row.frame.muted", "text-fg-muted"),
    (
        "Checkbox.root",
        "@Surface.row hover:@Surface.row.selected focus-visible:@Surface.row.selected disabled:text-fg-subtle",
    ),
    (
        "Switch.root",
        "@Surface.row hover:@Surface.row.selected focus-visible:@Surface.row.selected disabled:text-fg-subtle",
    ),
    ("SegmentedControl.root", "flex-row items-stretch gap-1"),
    (
        "SegmentedControl.item",
        "relative flex-row items-center justify-center px-3 @Type.label text-base text-fg-subtle transition duration-instant hover:text-fg checked:text-fg checked:text-shadow-accent-surface checked:inset-shadow-underline disabled:text-fg-subtle disabled:opacity-60",
    ),
    ("Slider.center", "rounded-capsule bg-fg shadow-edge"),
    ("Select.mark", "size-2 @Surface.mark"),
    (
        "Tab.gem",
        "absolute start-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-2 @Surface.mark",
    ),
    ("Progress.ghost", "rounded-capsule bg-danger-hi/65"),
    ("Progress.notch", "w-line bg-bg/55"),
    (
        "Progress.fill.critical",
        "bg-none bg-danger-hi animate-pulse",
    ),
    (
        "KeybindCapture.conflict",
        "@Surface.well flex-row flex-wrap items-center gap-sm px-sm py-xs inset-ring-hairline inset-ring-warn-border",
    ),
    (
        "InputGlyph.glyph",
        "text-fg transition duration-instant group-data-pressed/glyph:translate-y-xxs group-data-pressed/glyph:text-accent-ink group-data-disabled/glyph:grayscale group-data-disabled/glyph:brightness-75",
    ),
    (
        "Tab.mark.vertical",
        "inset-x-auto start-0 top-2 bottom-2 w-0.75 h-auto bg-linear-to-b",
    ),
    (
        "Badge.soft",
        "bg-none bg-transparent shadow-none inset-ring-0 px-0 min-w-0",
    ),
    ("Badge.outline", "bg-none bg-transparent"),
    (
        "TargetingArrow.origin",
        "size-3 @Surface.mark shadow-glow-sm",
    ),
    (
        "TargetingArrow.label",
        "@Surface.plate @Type.label px-sm py-xxs rounded-control text-base tabular-nums shadow-float",
    ),
    ("Viewport3D.frame", "@Surface.well rounded-card bg-stage"),
    (
        "Viewport3D.hint",
        "@Surface.tag px-sm py-xxs bg-stage/85 text-stage-fg",
    ),
];
