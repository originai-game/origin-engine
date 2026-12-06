//! Controls and the plates, cards, rows and chips they stand on.

pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Press.feedback",
        "the squash a control that answers a press shows under it, unless its own classes move it under active (its default is the motion tokens': Timing::press)",
        "",
    ),
    (
        "List.cascade",
        "a list whose rows enter one after another when it shows or gains rows (Timing::cascade)",
        "",
    ),
    (
        "List.item",
        "a row of a list with List.cascade: how it enters in its turn",
        "animate-rise",
    ),
    (
        "Cursor.glide",
        "a selection cursor's travel: the bar behind the current entry of a menu, a settings row or a slot list moves on it from the place it leaves to the one it takes (Timing::glide); a stepped pack leaves it empty and the cursor jumps",
        "",
    ),
    (
        "Tab.indicator",
        "the mark under a selected tab or segment, sliding from the one it replaces (Timing::indicator)",
        "",
    ),
    (
        "Count.roll",
        "a number that rolls to a new value: on the Text that holds it, it counts up or down on the count row (Timing::count)",
        "",
    ),
    (
        "Focus.ring",
        "the ring a control shows while a keyboard or pad focuses it, unless its own classes style focus-visible: outside the part, a gap off it, so it reads on a filled button and never crosses a label (a drawn part's ring is its silhouette, grown); in the theme's focus colour",
        "outline-thick outline-focus outline-offset-2 transition duration-instant",
    ),
    (
        "Button.plate",
        "a button's body: a solid steel plate with a lit top bevel, a dark lip under it and a press that sinks it (hover, pressed, aria-pressed, selected, disabled, aria-busy)",
        "@Surface.face @Type.label transition duration-instant hover:from-raised-hover-hi hover:to-raised-hover-lo hover:shadow-raise-hover active:translate-y-0.5 active:bg-none active:bg-raised-pressed active:shadow-held aria-pressed:bg-none aria-pressed:bg-accent-surface aria-pressed:text-accent-ink selected:bg-none selected:bg-accent-surface selected:text-accent-ink disabled:text-fg-subtle disabled:bg-none disabled:bg-fill disabled:shadow-edge aria-busy:cursor-wait",
    ),
    (
        "Button.plate.primary",
        "the main action: a gold plate with a bright bevel, a deep lip, its dark ink and a glow while hovered",
        "@Surface.face.accent text-shadow-none hover:from-accent-hi hover:via-accent-hover hover:to-accent-lo hover:brightness-105 hover:shadow-raise-hover active:bg-linear-to-b active:from-accent-active active:to-accent-lo aria-pressed:bg-linear-to-b selected:bg-linear-to-b aria-pressed:text-accent-fill-fg selected:text-accent-fill-fg",
    ),
    (
        "Button.plate.danger",
        "a destructive action: a crimson plate with a bevel, a deep lip and a glow while hovered",
        "@Surface.face.danger hover:from-danger-hi hover:to-danger-lo hover:brightness-110 active:bg-linear-to-b active:brightness-90 aria-pressed:bg-linear-to-b selected:bg-linear-to-b aria-pressed:text-danger-fill-fg selected:text-danger-fill-fg",
    ),
    (
        "Button.plate.warning",
        "an action with a cost or a risk: an amber plate with a bevel and a lip",
        "text-warn-fg bg-linear-to-b from-warn-hi to-warn-lo hover:from-warn-hi hover:to-warn-lo hover:brightness-110 active:bg-linear-to-b active:brightness-90 aria-pressed:bg-linear-to-b selected:bg-linear-to-b",
    ),
    (
        "Button.plate.contrast",
        "the inverse of the page: a bright steel plate on a dark page",
        "text-fg-inverse bg-linear-to-b from-fg to-fg-muted hover:from-fg hover:to-fg-muted hover:brightness-110 active:bg-linear-to-b active:brightness-90",
    ),
    (
        "Button.plate.outline",
        "a rim on the page, no fill",
        "text-fg bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-hover hover:shadow-none active:bg-none active:bg-pressed disabled:bg-none disabled:bg-transparent disabled:inset-ring-0 inset-ring-hairline inset-ring-border-strong hover:inset-ring-border-strong",
    ),
    (
        "Button.plate.ghost",
        "no plate until hovered or pressed",
        "text-fg bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-hover hover:shadow-none active:bg-none active:bg-pressed disabled:bg-none disabled:bg-transparent disabled:inset-ring-0 disabled:shadow-none",
    ),
    (
        "Button.plate.ghost-muted",
        "a ghost in the muted ink: a secondary action beside others",
        "text-fg-muted hover:text-fg bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-hover hover:shadow-none active:bg-none active:bg-pressed disabled:bg-none disabled:bg-transparent disabled:inset-ring-0 disabled:shadow-none",
    ),
    (
        "Button.plate.ghost-faint",
        "a ghost in the faint ink: the least of a set (Skip)",
        "text-fg-subtle hover:text-fg-muted bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-hover hover:shadow-none active:bg-none active:bg-pressed disabled:bg-none disabled:bg-transparent disabled:inset-ring-0 disabled:shadow-none",
    ),
    (
        "Button.spinner",
        "what a busy button shows before its label",
        "size-5 shrink-0 rounded-capsule border-thick border-current border-t-transparent animate-spin",
    ),
    (
        "Button.glyph",
        "the binding glyph a button leads with (A Upgrade, E Open): a cap set off from the label",
        "@Layout.content -ms-1",
    ),
    (
        "Button.cost",
        "what a button's action costs, after its label: a recessed inlay socket with the currency's icon and the figure",
        "@Layout.content @Surface.well flex-row items-center gap-1 ms-1 px-2 py-0.5 rounded-control inset-ring-hairline inset-ring-rim @Type.figure font-bold text-sm leading-tight whitespace-nowrap",
    ),
    (
        "Button.cost-icon",
        "the currency icon in a button's cost",
        "size-icon-sm shrink-0 text-accent-ink",
    ),
    (
        "Button.badge",
        "a short tag at a button's trailing edge (NEW, x2): a lit danger tag that pops in",
        "@Layout.content @Surface.face @Surface.face.danger @Type.label ms-1 px-1.5 py-0.5 rounded-control text-xs animate-pop",
    ),
    (
        "Checkbox.indicator",
        "a checkbox's box: a chunky recessed socket that lights into a gold plate while checked; checked: and indeterminate: follow the checkbox",
        "flex items-center justify-center size-8 shrink-0 @Surface.well rounded-control transition duration-instant group-hover/checkbox:inset-ring-regular group-hover/checkbox:inset-ring-accent-border group-active/checkbox:scale-press checked:inset-ring-regular checked:inset-ring-accent-border indeterminate:inset-ring-regular indeterminate:inset-ring-accent-border aria-invalid:inset-ring-regular aria-invalid:inset-ring-danger disabled:opacity-50",
    ),
    (
        "Checkbox.mark",
        "the check stamped into a checked checkbox",
        "size-3.5 @Surface.mark shadow-glow-sm",
    ),
    (
        "Checkbox.dash",
        "the bar inside an indeterminate checkbox",
        "w-3.5 h-1 rounded-capsule bg-accent shadow-edge",
    ),
    (
        "Switch.track",
        "a switch's slot: a wide recessed track with ticks the lever plate slides along; checked: follows the switch",
        "relative flex-row items-center w-28 h-10 shrink-0 @Surface.well rounded-control transition duration-200 group-hover/switch:inset-ring-regular group-hover/switch:inset-ring-accent-border group-active/switch:scale-press disabled:opacity-50",
    ),
    (
        "Switch.range",
        "the glow the track takes while on, behind the lever; checked: follows the switch",
        "absolute top-1/2 -translate-y-1/2 end-5 size-2 @Surface.mark bg-fg-subtle/40 transition duration-200 checked:end-auto checked:start-5 checked:size-2.5 checked:bg-accent checked:shadow-glow-sm",
    ),
    (
        "Switch.thumb",
        "the lever: a bevelled plate half the track wide that names the state (OFF in steel at the start, ON lit gold at the end)",
        "absolute top-1 start-1 flex-row items-center justify-center w-13 h-8 @Surface.face rounded-control transition-transform ease-spring-[520,32] group-active/switch:scale-95 checked:translate-x-13 rtl:checked:-translate-x-13 checked:@Surface.face.accent",
    ),
    (
        "Switch.state",
        "the word on the lever (ON, OFF)",
        "@Type.label text-sm",
    ),
    (
        "Tab.list",
        "a game tab bar: a plate the tabs sit on, the lit plate sliding behind the selected one",
        "flex-row items-stretch gap-1",
    ),
    (
        "Tab.list.underline",
        "a lighter tab row inside a panel: no plate, a rule under it",
        "",
    ),
    (
        "Tab.list.pills",
        "a row of filter chips: no plate of its own",
        "gap-2",
    ),
    (
        "Tab.item",
        "a tab of a tab bar: big display words, dim until selected, then in the lit plate's ink",
        "relative flex-row items-center justify-center gap-2 min-h-control-lg px-4 shrink-0 whitespace-nowrap @Type.label text-lg text-fg-subtle transition duration-instant hover:text-fg active:text-fg selected:text-fg selected:text-shadow-glow disabled:text-fg-subtle disabled:opacity-60",
    ),
    (
        "Tab.item.underline",
        "a tab of a lighter tab row: lit in the foreground ink over the bar under it",
        "min-h-control text-base",
    ),
    (
        "Tab.item.pills",
        "a filter chip: a steel plate, lit gold while selected",
        "@Surface.face min-h-control px-4 text-base text-fg hover:from-raised-hover-hi hover:to-raised-hover-lo selected:bg-linear-to-b selected:from-accent-hi selected:via-accent selected:to-accent-lo selected:text-accent-fill-fg selected:text-shadow-none",
    ),
    (
        "Tab.mark",
        "the selected tab's lit plate, behind its words (Tab.indicator is how it slides)",
        "inset-x-2 top-auto bottom-0 h-0.75 rounded-capsule bg-linear-to-r from-transparent via-accent to-transparent shadow-glow-sm",
    ),
    (
        "Tab.mark.underline",
        "the selected tab's bar under a lighter tab row",
        "",
    ),
    (
        "Tab.count",
        "a count beside a tab's words, on its own inlay (darker on the lit tab)",
        "@Type.figure font-bold text-xs tracking-normal -mt-2 opacity-muted",
    ),
    (
        "Tab.dot",
        "the mark of something new behind a tab",
        "size-2 shrink-0 @Surface.mark bg-danger shadow-glow-sm shadow-danger/60 animate-pulse",
    ),
    (
        "Tab.bumper",
        "the shoulder-button cap at each end of a tab bar (Q / E, LB / RB), which a pointer presses too",
        "@Layout.content flex-row items-center justify-center px-2 min-h-control-lg rounded-control transition duration-instant hover:bg-hover",
    ),
    (
        "Toggle.item",
        "a toggle button, alone or in a toggle group, and a segmented control's segment: a steel plate that lights gold while on; aria-pressed: is a toggle that is on, checked: the chosen segment",
        "flex-row items-center justify-center gap-2 min-h-control min-w-control px-5 @Surface.face @Type.label rounded-control text-base text-fg-muted transition duration-instant hover:text-fg hover:from-raised-hover-hi hover:to-raised-hover-lo active:translate-y-px active:shadow-held aria-pressed:@Surface.face.accent checked:@Surface.face.accent disabled:text-fg-subtle disabled:opacity-60",
    ),
    (
        "ToggleGroup.frame",
        "a toggle group's and a segmented control's box: the recessed slot its plates sit in",
        "flex-row items-stretch gap-2",
    ),
    (
        "Toolbar.frame",
        "a toolbar's bar: a bevelled plate",
        "@Surface.plate flex-row items-center gap-1.5 p-1.5 rounded-field",
    ),
    (
        "Toolbar.separator",
        "the groove between runs of a toolbar's items",
        "self-stretch w-0.5 my-1 bg-linear-to-b from-transparent via-border-strong to-transparent",
    ),
    (
        "Slider.track",
        "a slider's thick recessed track",
        "relative grow h-3 @Surface.track disabled:opacity-50",
    ),
    (
        "Slider.range",
        "the lit part of a slider's track, from its start (or its centre mark) to the thumb",
        "absolute top-0 h-full @Surface.fill",
    ),
    (
        "Slider.segment",
        "a notch cutting a slider's track into segments; data-passed: once the fill reaches it",
        "absolute inset-y-0 w-0.5 -translate-x-1/2 rtl:translate-x-1/2 bg-shade-deep/55 data-passed:bg-shade-deep/35 pointer-events-none",
    ),
    (
        "Slider.thumb",
        "a slider's thumb: an upright bevelled plate with a lit grip line, ringed in the accent while focused",
        "absolute top-1/2 flex items-center justify-center w-4 h-8 -translate-x-1/2 -translate-y-1/2 @Surface.face rounded-control transition-transform duration-instant group-hover/slider:scale-105 group-active/slider:scale-110 group-focus-visible/slider:@Surface.face.accent disabled:opacity-50",
    ),
    (
        "Slider.grip",
        "the grip line on a slider's thumb",
        "w-0.5 h-3.5 rounded-capsule bg-shade-deep/70",
    ),
    (
        "Slider.value",
        "a slider's value beside its track: a big tabular figure",
        "@Layout.content @Type.figure min-w-16 text-end text-2xl",
    ),
    (
        "Slider.bubble",
        "the value readout above a slider's thumb while it is dragged or focused",
        "@Surface.plate @Type.figure px-2.5 py-1 rounded-control text-lg shadow-float",
    ),
    (
        "OptionCycle.frame",
        "an option cycle (OptionCycle, a console game's `‹ High ›`), the game's default value picker: a recessed slot around its arrow plates and value; disabled: greyed",
        "gap-2 min-h-control-lg text-fg transition duration-instant disabled:text-fg-subtle disabled:opacity-50",
    ),
    (
        "OptionCycle.arrow",
        "an option cycle's previous or next arrow: a bevelled steel plate a pointer presses, lit gold while the cycle has the focus",
        "flex items-center justify-center size-control-sm shrink-0 @Surface.face rounded-control transition duration-instant hover:from-raised-hover-hi hover:to-raised-hover-lo active:translate-y-px active:shadow-held group-focus-visible/cycle:@Surface.face.accent disabled:text-fg-subtle disabled:opacity-40",
    ),
    (
        "OptionCycle.value",
        "an option cycle's chosen option, between its arrows: big display words",
        "@Type.label text-2xl text-center",
    ),
    (
        "OptionCycle.detail",
        "the line under an option cycle's value that says what the chosen option does",
        "text-sm text-fg-muted text-center leading-snug",
    ),
    (
        "OptionCycle.pips",
        "the row of position pips under an option cycle's value, one per option (twelve or fewer)",
        "flex-row items-center justify-center gap-2 h-2.5",
    ),
    (
        "OptionCycle.pip",
        "one option's pip: a short bar",
        "size-1.5 rotate-45 bg-fg-subtle/40 transition duration-instant",
    ),
    (
        "OptionCycle.pip.on",
        "the chosen option's pip, lit",
        "size-2 @Surface.mark shadow-glow-sm",
    ),
    (
        "NumberInput.frame",
        "a quantity stepper's slot, around its figure and step plates",
        "flex-row items-center gap-1 p-1 @Surface.well focus-within:inset-ring-regular focus-within:inset-ring-accent-border disabled:opacity-50",
    ),
    (
        "NumberInput.field",
        "a quantity stepper's figure: big and tabular; the slot's rim is the one focus ring",
        "grow min-w-0 px-2 text-center @Type.figure text-2xl focus-visible:bg-hover",
    ),
    (
        "NumberInput.step",
        "a quantity stepper's minus and plus: bevelled steel plates",
        "flex items-center justify-center size-control shrink-0 @Surface.face rounded-control @Type.label text-xl transition duration-instant hover:from-raised-hover-hi hover:to-raised-hover-lo focus-visible:@Surface.face.accent active:translate-y-px active:shadow-held disabled:text-fg-subtle disabled:opacity-40",
    ),
    (
        "Scrollbar.track",
        "a scroll view's vertical bar over its trailing edge; its thumb hides while nothing runs over",
        "absolute z-10 top-1 bottom-1 end-0.5 w-2.5 flex-col items-center pointer-coarse:w-1.5",
    ),
    (
        "Scrollbar.track.horizontal",
        "a scroll view's horizontal bar along its bottom edge",
        "absolute z-10 start-1 end-1 bottom-0.5 h-2.5 flex-row items-center pointer-coarse:h-1.5",
    ),
    (
        "Scrollbar.thumb",
        "the vertical thumb of a scroll view's bar",
        "w-1 rounded-capsule bg-fg-subtle opacity-muted transition duration-instant hover:scale-x-150 hover:opacity-90 active:scale-x-150 active:opacity-100",
    ),
    (
        "Scrollbar.thumb.horizontal",
        "the horizontal thumb of a scroll view's bar",
        "h-1 rounded-capsule bg-fg-subtle opacity-muted transition duration-instant hover:scale-y-150 hover:opacity-90 active:scale-y-150 active:opacity-100",
    ),
    (
        "Select.trigger",
        "a select: a cycler slot showing its value between two arrow plates (Left and Right step it, a press opens its list)",
        "flex-row items-center gap-2 min-h-control-lg text-fg transition duration-instant aria-expanded:text-accent-ink aria-invalid:text-danger disabled:text-fg-subtle disabled:opacity-50 aria-invalid:inset-shadow-underline aria-invalid:inset-shadow-danger",
    ),
    (
        "Select.arrow",
        "a select's previous or next arrow, which a pointer presses to step it without opening the list: a bevelled steel plate, lit while the select has the focus",
        "flex items-center justify-center size-control-sm shrink-0 @Surface.face rounded-control transition duration-instant hover:from-raised-hover-hi hover:to-raised-hover-lo active:translate-y-px active:shadow-held group-focus-visible/select:@Surface.face.accent",
    ),
    (
        "Select.value",
        "a select's chosen option between its arrows",
        "@Type.label text-lg text-center",
    ),
    (
        "Select.list",
        "a select's open list of options: an opaque bevelled plate so scene imagery never muddies rows",
        "@Surface.plate flex-col gap-0.5 p-1.5 shadow-float transition duration-instant ease-out starting:opacity-0 starting:-translate-y-1 exit:opacity-0",
    ),
    (
        "Select.option",
        "an option of a select's list: the chosen one lit from its leading edge",
        "flex-row items-center gap-3 min-h-control px-4 @Surface.row text-base font-semibold hover:@Surface.row.selected focus:@Surface.row.selected active:bg-pressed selected:text-fg selected:font-bold disabled:text-fg-subtle disabled:opacity-60",
    ),
    (
        "Title.wordmark",
        "a game's name set in type where it has no logo (a title or main menu's wordmark): the pack's display face, size and treatment",
        "@Type.title text-stage-fg bg-linear-to-b from-stage-fg via-gold-hi to-hud-accent bg-clip-text text-shadow-soft",
    ),
    (
        "InputGlyph.key",
        "a keyboard keycap or pad button cap: a raised bevelled key with a deep bottom lip, its legend in bold display type",
        "@Surface.key px-2 py-0.5 uppercase transition duration-instant group-data-pressed/glyph:translate-y-xxs group-data-pressed/glyph:bg-none group-data-pressed/glyph:bg-accent group-data-pressed/glyph:text-accent-fg group-data-pressed/glyph:shadow-glow group-data-disabled/glyph:grayscale group-data-disabled/glyph:brightness-75",
    ),
    (
        "InputGlyph.key.badge",
        "a compact recessed hotkey tag on a HUD slot or dialogue choice, subordinate to its icon",
        "rounded-control bg-well/90 text-fg-muted shadow-edge inset-ring-hairline inset-ring-rim font-mono font-bold px-1.5 py-0 uppercase transition duration-instant group-data-pressed/glyph:bg-accent group-data-pressed/glyph:text-accent-fill-fg group-data-disabled/glyph:opacity-muted",
    ),
    (
        "Card.frame",
        "a playing card or item card outer frame on an opaque elevated surface so scene art never muddies card text",
        "@Surface.plate flex-col overflow-hidden",
    ),
    (
        "Card.header",
        "a card's title header strip with generous clearance from outer borders",
        "@Surface.band rounded-control px-3 py-1.5",
    ),
    (
        "Card.art",
        "a card's illustration window",
        "@Surface.well rounded-control overflow-hidden",
    ),
    (
        "Card.rules",
        "a card's rules and effect description well",
        "px-3 py-2 text-xs leading-snug text-fg-muted",
    ),
    (
        "Card.cost",
        "a card's dimensional resource cost medallion",
        "@Type.figure text-sm @Surface.face.accent rounded-full shadow-raise inset-ring-hairline inset-ring-accent-edge-hi",
    ),
    (
        "Card.rarity",
        "a card's frame by the rarity of what it shows (ItemCard): common's",
        "",
    ),
    (
        "Card.rarity.common",
        "a common card's subtle frame",
        "border-regular border-gradient-[linear-gradient(180deg,var(--color-edge-hi),var(--color-edge-lo))]",
    ),
    (
        "Card.rarity.uncommon",
        "an uncommon card's frame: a rim in the rarity's colour",
        "border-regular @Surface.rim.uncommon",
    ),
    (
        "Card.rarity.rare",
        "a rare card's frame: a rim in the rarity's colour",
        "border-regular @Surface.rim.rare",
    ),
    (
        "Card.rarity.epic",
        "an epic card's frame: a metallic gradient rim and glow in the rarity's colour",
        "border-regular @Surface.rim.epic shadow-glow shadow-epic/40",
    ),
    (
        "Card.rarity.legendary",
        "a legendary card's frame: a burnished gold metallic gradient rim, corner filigree and glow",
        "border-regular @Surface.rim.legendary surface-filigree shadow-glow shadow-legendary/45",
    ),
    (
        "Card.rarity.mythic",
        "a mythic card's frame: a prismatic crimson metallic gradient rim, corner filigree and glow",
        "border-regular @Surface.rim.mythic surface-filigree shadow-glow shadow-mythic/50",
    ),
    (
        "Plate.frame",
        "a plate over the scene or inside a panel (the second translucent glass layer), including the room inside its art",
        "@Surface.plate px-plate-x py-plate-y",
    ),
    (
        "Plate.frame.tag",
        "a caption strip or a short text label on its own plate",
        "px-plate-tag-x py-plate-tag-y",
    ),
    (
        "Tile.frame",
        "a unified game tile container (inventory slot, ability tile, booster, equipment)",
        "@Surface.slot transition duration-control hover:brightness-115 active:bg-tile-pressed selected:@Surface.slot.selected",
    ),
    (
        "Tile.face",
        "the inner artwork well of a game tile",
        "@Surface.well rounded-control overflow-hidden bg-surface/60 shadow-none",
    ),
    (
        "Tile.rarity",
        "default common rarity treatment for a game tile",
        "",
    ),
    (
        "Tile.rarity.common",
        "common rarity rim on a game tile",
        "border-gradient-[linear-gradient(180deg,var(--color-edge-hi),var(--color-edge-lo))]",
    ),
    (
        "Tile.rarity.uncommon",
        "uncommon rarity rim and subtle inner glow on a game tile",
        "@Surface.rim.uncommon bg-radial from-uncommon/12 to-transparent",
    ),
    (
        "Tile.rarity.rare",
        "rare rarity rim and subtle inner glow on a game tile",
        "@Surface.rim.rare bg-radial from-rare/15 to-transparent",
    ),
    (
        "Tile.rarity.epic",
        "epic rarity rim and inner glow on a game tile",
        "@Surface.rim.epic bg-radial from-epic/18 to-transparent",
    ),
    (
        "Tile.rarity.legendary",
        "legendary rarity rim, filigree and warm inner glow on a game tile",
        "@Surface.rim.legendary surface-filigree bg-radial from-legendary/22 to-transparent shadow-glow-sm shadow-legendary/35",
    ),
    (
        "Tile.rarity.mythic",
        "mythic rarity rim, filigree and prismatic inner glow on a game tile",
        "@Surface.rim.mythic surface-filigree bg-radial from-mythic/25 to-transparent shadow-glow-sm shadow-mythic/50",
    ),
    (
        "Tile.badge",
        "corner hotkey, count or cost pill on a game tile",
        "@Surface.tag px-1.25 py-0 bg-well text-2xs font-bold tabular-nums",
    ),
    (
        "Tile.cooldown",
        "radial cooldown dark sweep over a game tile",
        "nine-tile bg-scrim opacity-sweep",
    ),
    (
        "Tile.count",
        "cooldown seconds readout centered on a game tile",
        "text-lg leading-none font-bold tabular-nums text-fg text-shadow-tag",
    ),
    (
        "Avatar.frame",
        "a player or character portrait frame",
        "@Surface.slot overflow-hidden text-fg-muted",
    ),
    (
        "Avatar.frame.circle",
        "a circular portrait frame",
        "rounded-full",
    ),
    (
        "Field.frame",
        "a text field or input's box (an Input's own, by default): a deep recessed slot, its focus, invalid value, read-only and disabled states",
        "@Surface.well min-h-control-lg px-4 py-2 text-lg placeholder:text-fg-subtle data-readonly:bg-transparent data-readonly:shadow-none data-readonly:inset-ring-hairline data-readonly:inset-ring-border-muted aria-invalid:inset-ring-regular aria-invalid:inset-ring-danger focus:inset-ring-regular focus:inset-ring-accent focus-within:inset-ring-regular focus-within:inset-ring-accent focus-visible:inset-ring-thick focus-visible:inset-ring-focus disabled:opacity-50",
    ),
    (
        "Field.area",
        "a multi-line text field's box (an Input with multiline or rows, by default), in the same states",
        "@Surface.well min-h-control-lg px-4 py-2 text-lg placeholder:text-fg-subtle data-readonly:bg-transparent data-readonly:shadow-none data-readonly:inset-ring-hairline data-readonly:inset-ring-border-muted aria-invalid:inset-ring-regular aria-invalid:inset-ring-danger focus:inset-ring-regular focus:inset-ring-accent focus-visible:inset-ring-thick focus-visible:inset-ring-focus disabled:opacity-50",
    ),
    (
        "Field.label",
        "a labelled field's label (TextField, TextArea)",
        "@Type.label text-sm text-fg-muted",
    ),
    (
        "Field.hint",
        "the description or character count under a field",
        "text-sm text-fg-muted",
    ),
    (
        "Field.error",
        "what is wrong with a field's value, under it",
        "text-sm font-bold text-danger",
    ),
    (
        "Badge.frame",
        "a status tag: words or a count (Badge): a small cut plate with display type",
        "@Surface.tag @Type.label min-w-6 h-6 px-2 text-xs whitespace-nowrap",
    ),
    ("Badge.frame.neutral", "a neutral badge", ""),
    (
        "Badge.frame.accent",
        "an accent badge",
        "text-accent-ink inset-ring-accent-border",
    ),
    (
        "Badge.frame.success",
        "a success badge",
        "text-success inset-ring-success-border",
    ),
    (
        "Badge.frame.warn",
        "a warning badge",
        "text-warn inset-ring-warn-border",
    ),
    (
        "Badge.frame.danger",
        "a danger badge (unread, alert)",
        "text-danger inset-ring-danger-border",
    ),
    (
        "Badge.frame.info",
        "an informational badge",
        "text-info inset-ring-info-border",
    ),
    (
        "Badge.frame.gold",
        "a gold badge (1st place, best, premium)",
        "text-gold inset-ring-gold-border",
    ),
    (
        "Badge.frame.silver",
        "a silver badge (2nd place, medal)",
        "text-silver inset-ring-silver-border",
    ),
    (
        "Badge.frame.bronze",
        "a bronze badge (3rd place, medal)",
        "text-bronze inset-ring-bronze-border",
    ),
    (
        "Badge.frame.epic",
        "an epic rarity badge",
        "text-epic inset-ring-epic/45",
    ),
    (
        "Badge.frame.legendary",
        "a legendary rarity badge",
        "text-legendary inset-ring-legendary/45",
    ),
    (
        "Badge.frame.mythic",
        "a mythic rarity badge",
        "text-mythic inset-ring-mythic/45",
    ),
    (
        "Badge.frame.muted",
        "a muted secondary badge",
        "bg-layer-2 text-fg-muted inset-ring-border-muted",
    ),
    (
        "Badge.dot",
        "a badge that is only a dot: a lit gem",
        "size-2.5 @Surface.mark bg-fg-muted",
    ),
    ("Badge.dot.neutral", "a neutral dot", "bg-fg-muted"),
    ("Badge.dot.accent", "an accent dot", "bg-accent"),
    ("Badge.dot.success", "a success dot", "bg-success"),
    ("Badge.dot.warn", "a warning dot", "bg-warn"),
    ("Badge.dot.danger", "a danger dot", "bg-danger"),
    ("Badge.dot.info", "an informational dot", "bg-info"),
    ("Badge.dot.gold", "a gold dot", "bg-gold"),
    ("Badge.dot.silver", "a silver dot", "bg-silver"),
    ("Badge.dot.bronze", "a bronze dot", "bg-bronze"),
    ("Badge.dot.epic", "an epic dot", "bg-epic"),
    ("Badge.dot.legendary", "a legendary dot", "bg-legendary"),
    ("Badge.dot.mythic", "a mythic dot", "bg-mythic"),
    ("Badge.dot.muted", "a muted dot", "bg-fg-subtle"),
    (
        "Divider.line",
        "a divider's rule: bright in its middle, fading to its ends",
        "@Surface.rule h-auto",
    ),
    (
        "Divider.label",
        "the words centred on a divider: short display words",
        "@Type.label text-sm text-fg-muted",
    ),
    (
        "IconButton.frame",
        "what an icon-only button adds to its Button plate: the square and its radius",
        "rounded-button",
    ),
    (
        "RichText.keyword",
        "a glossary keyword inside rich text: its underline and focus",
        "rounded-control underline decoration-dotted underline-offset-2 transition duration-instant hover:bg-surface-hover focus-visible:bg-surface-hover focus-visible:inset-ring-regular focus-visible:inset-ring-accent",
    ),
    (
        "RichText.gloss",
        "the tooltip that explains a keyword",
        "@Surface.plate flex-col gap-0.5 py-2 px-3 text-sm shadow-float",
    ),
    (
        "Row.frame",
        "a row of a list, table or feed",
        "@Surface.row text-fg border-b border-border-muted",
    ),
    (
        "Row.frame.selected",
        "the chosen row, or the local player's, found at a glance among its neighbours: a plate in the accent, strongest at its leading edge, and the accent's glow; a fill and a glow rather than an edge, since themes frame rows with nine-slice art",
        "@Surface.row.selected",
    ),
    (
        "Row.frame.muted",
        "a row out of play (disconnected, locked, spent)",
        "text-fg-muted",
    ),
    (
        "Checkbox.root",
        "a checkbox's row: its label at the start, its socket at the end; the selection bar while hovered or focused",
        "@Surface.row hover:@Surface.row.selected focus-visible:@Surface.row.selected disabled:text-fg-subtle",
    ),
    (
        "Switch.root",
        "a switch's row: its label at the start, its socket at the end; the selection bar while hovered or focused",
        "@Surface.row hover:@Surface.row.selected focus-visible:@Surface.row.selected disabled:text-fg-subtle",
    ),
    (
        "SegmentedControl.root",
        "a segmented control: its options as a strip of words",
        "flex-row items-stretch gap-1",
    ),
    (
        "SegmentedControl.item",
        "one option of a segmented control: a word, lit and underlined in gold while chosen",
        "relative flex-row items-center justify-center px-3 @Type.label text-base text-fg-subtle transition duration-instant hover:text-fg checked:text-fg checked:text-shadow-glow checked:inset-shadow-underline disabled:text-fg-subtle disabled:opacity-60",
    ),
    (
        "Slider.center",
        "the notch a centred slider fills from",
        "rounded-capsule bg-fg shadow-edge",
    ),
    (
        "Select.mark",
        "the mark on the chosen option of an open select",
        "size-2 @Surface.mark",
    ),
    (
        "Tab.gem",
        "the diamond on the selected tab's bar",
        "absolute start-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 size-2 @Surface.mark",
    ),
    (
        "Progress.ghost",
        "the damage a progress bar is draining: the trail behind its fill",
        "rounded-capsule bg-danger-hi/65",
    ),
    (
        "Progress.notch",
        "a notch cutting a progress bar into segments",
        "w-line bg-bg/55",
    ),
    (
        "Progress.fill.critical",
        "a progress bar's fill below its critical share: red and pulsing",
        "bg-none bg-danger-hi animate-pulse",
    ),
    (
        "KeybindCapture.conflict",
        "the warning under a key binding that another action already uses, with its choices",
        "@Surface.well flex-row flex-wrap items-center gap-sm px-sm py-xs inset-ring-hairline inset-ring-warn-border",
    ),
    (
        "InputGlyph.glyph",
        "the pack's glyph for an action on the device used last: it sinks and lights while held, greys when the action cannot be taken",
        "text-fg transition duration-instant group-data-pressed/glyph:translate-y-xxs group-data-pressed/glyph:text-accent-ink group-data-disabled/glyph:grayscale group-data-disabled/glyph:brightness-75",
    ),
    (
        "Tab.mark.vertical",
        "the bar beside the selected tab of a vertical list, at its start edge",
        "inset-x-auto start-0 top-2 bottom-2 w-0.75 h-auto bg-linear-to-b",
    ),
    (
        "Badge.soft",
        "a badge as its tone's word alone, without its tag: a status said in colour",
        "bg-none bg-transparent shadow-none inset-ring-0 px-0 min-w-0",
    ),
    (
        "Badge.outline",
        "a badge as its tone's rim alone, on no fill",
        "bg-none bg-transparent",
    ),
    (
        "TargetingArrow.origin",
        "the diamond where a targeting arrow starts, in its tone",
        "size-3 @Surface.mark shadow-glow-sm",
    ),
    (
        "TargetingArrow.label",
        "the words over a targeting arrow's target: what the play does",
        "@Surface.plate @Type.label px-sm py-xxs rounded-control text-base tabular-nums shadow-float",
    ),
    (
        "Viewport3D.frame",
        "a 3D view's frame: a recess the model stands in",
        "@Surface.well rounded-card bg-stage",
    ),
    (
        "Viewport3D.hint",
        "the line under a 3D view saying how to turn it, and its angle",
        "@Surface.tag px-sm py-xxs bg-stage/85 text-stage-fg",
    ),
];
