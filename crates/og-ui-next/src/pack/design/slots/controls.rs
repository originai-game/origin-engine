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
        "a button's body: neutral raised glass plate with top specular rim and tactile states (hover, pressed, aria-pressed, selected, disabled, aria-busy)",
        "rounded-button text-fg bg-linear-to-b from-raised-hi to-raised-lo surface-rim shadow-raise inset-ring-hairline inset-ring-border-strong transition duration-instant hover:from-raised-hover-hi hover:to-raised-hover-lo hover:shadow-raise-hover hover:inset-ring-well-rim active:bg-none active:bg-raised-pressed active:shadow-held aria-pressed:bg-none aria-pressed:bg-accent-surface aria-pressed:inset-ring-regular aria-pressed:inset-ring-accent selected:bg-none selected:bg-accent-surface selected:inset-ring-regular selected:inset-ring-accent disabled:text-fg-subtle disabled:bg-none disabled:bg-fill disabled:shadow-none disabled:inset-ring-hairline disabled:inset-ring-border aria-busy:cursor-wait",
    ),
    (
        "Button.plate.primary",
        "the main action: the primary fill (pearl over a dark page, obsidian over a light one, or the game's primary seed) with its paired ink, top specular rim and a hover bloom",
        "text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-accent/40 active:brightness-95 active:translate-y-0 active:shadow-held aria-pressed:brightness-95 selected:brightness-95 selected:bg-linear-to-b aria-pressed:bg-linear-to-b",
    ),
    (
        "Button.plate.danger",
        "a destructive action: serious crimson gradient with crisp paired ink and hover bloom",
        "text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 hover:-translate-y-px hover:shadow-glow-sm hover:shadow-danger/40 active:brightness-95 active:translate-y-0 active:shadow-held aria-pressed:brightness-95 selected:brightness-95 selected:bg-linear-to-b aria-pressed:bg-linear-to-b",
    ),
    (
        "Button.plate.warning",
        "an action with a cost or a risk",
        "text-warn-fg bg-linear-to-b from-warn-hi to-warn-lo surface-rim shadow-raise inset-ring-hairline inset-ring-lit hover:brightness-110 hover:shadow-raise-hover active:brightness-95 active:shadow-held aria-pressed:brightness-95 selected:brightness-95 selected:bg-linear-to-b aria-pressed:bg-linear-to-b",
    ),
    (
        "Button.plate.contrast",
        "the inverse of the page: a light button on a dark page",
        "text-fg-inverse bg-none bg-fg shadow-raise inset-shadow-none inset-ring-0 hover:bg-none hover:bg-fg-muted active:bg-none active:bg-fg-subtle",
    ),
    (
        "Button.plate.outline",
        "a rim on the page, no fill",
        "text-fg bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-hover hover:shadow-none active:bg-none active:bg-pressed disabled:bg-none disabled:bg-transparent disabled:inset-ring-0 inset-ring-hairline inset-ring-border-strong hover:inset-ring-border-strong",
    ),
    (
        "Button.plate.ghost",
        "no plate until hovered or pressed",
        "text-fg bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-hover hover:shadow-none active:bg-none active:bg-pressed disabled:bg-none disabled:bg-transparent disabled:inset-ring-0",
    ),
    (
        "Button.plate.ghost-muted",
        "a ghost in the muted ink: a secondary action beside others",
        "text-fg-muted hover:text-fg bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-hover hover:shadow-none active:bg-none active:bg-pressed disabled:bg-none disabled:bg-transparent disabled:inset-ring-0",
    ),
    (
        "Button.plate.ghost-faint",
        "a ghost in the faint ink: the least of a set (Skip)",
        "text-fg-subtle hover:text-fg-muted bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-hover hover:shadow-none active:bg-none active:bg-pressed disabled:bg-none disabled:bg-transparent disabled:inset-ring-0",
    ),
    (
        "Button.plate.menu",
        "a front-end menu entry (MenuEntry: the main menu's, the pause menu's): type, not a box, dim until it is the current one, then in the ink of the MenuList.indicator gliding under it",
        "relative w-full justify-start py-2 px-4 rounded-button text-fg-muted bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-transparent hover:shadow-none hover:inset-ring-0 active:bg-none active:bg-transparent data-current:text-fg focus-visible:text-fg focus-visible:outline-hairline focus-visible:outline-transparent disabled:bg-none disabled:bg-transparent disabled:text-fg-subtle disabled:inset-ring-0",
    ),
    (
        "Button.plate.menu-danger",
        "a menu entry that ends something (Quit game): in the danger's ink while current",
        "relative w-full justify-start py-2 px-4 rounded-button text-fg-muted bg-none bg-transparent shadow-none inset-shadow-none inset-ring-0 hover:bg-none hover:bg-transparent hover:shadow-none hover:inset-ring-0 active:bg-none active:bg-transparent data-current:text-danger-fg focus-visible:text-danger-fg focus-visible:outline-hairline focus-visible:outline-transparent disabled:bg-none disabled:bg-transparent disabled:text-fg-subtle disabled:inset-ring-0",
    ),
    (
        "Button.spinner",
        "what a busy button shows before its label",
        "size-4 shrink-0 rounded-capsule border-regular border-current border-t-transparent animate-spin",
    ),
    (
        "Checkbox.indicator",
        "a checkbox's box; checked: and indeterminate: follow the checkbox",
        "flex items-center justify-center size-5 shrink-0 rounded-control bg-fill-strong inset-ring-regular inset-ring-rim-strong text-accent-fg transition duration-instant group-hover/checkbox:inset-ring-accent group-active/checkbox:scale-press checked:bg-accent checked:inset-ring-0 checked:shadow-glow-sm checked:shadow-accent/35 indeterminate:bg-accent indeterminate:inset-ring-0 aria-invalid:inset-ring-danger disabled:opacity-50",
    ),
    (
        "Radio.indicator",
        "a radio's circle; checked: follows the radio",
        "flex items-center justify-center size-5 shrink-0 rounded-capsule bg-fill-strong inset-ring-regular inset-ring-rim-strong transition duration-instant group-hover/radio:inset-ring-accent group-active/radio:scale-press checked:inset-ring-accent checked:shadow-glow-sm checked:shadow-accent/30 disabled:opacity-50",
    ),
    (
        "Radio.dot",
        "the dot inside a checked radio",
        "size-2.5 rounded-capsule bg-accent scale-0 transition-transform ease-spring-[620,28] group-checked/radio:scale-100",
    ),
    (
        "Switch.track",
        "a switch's track, retaining its edge around the checked fill; checked: follows the switch",
        "relative h-6 w-11 shrink-0 rounded-capsule bg-fill-strong shadow-sunk inset-ring-hairline inset-ring-rim-strong transition duration-200 group-hover/switch:inset-ring-accent group-active/switch:scale-press checked:inset-ring-accent checked:shadow-glow-sm checked:shadow-accent/35 disabled:opacity-50",
    ),
    (
        "Switch.range",
        "the checked fill inside a switch's track, behind its thumb; checked: follows the switch",
        "absolute inset-0.5 rounded-capsule bg-accent opacity-0 checked:opacity-100 transition-opacity duration-200",
    ),
    (
        "Switch.thumb",
        "the crisp white thumb that moves along a switch's track (never darkens into a black hole)",
        "absolute top-0.5 start-0.5 size-5 rounded-capsule bg-knob shadow-raise inset-ring-hairline inset-ring-lit transition-transform ease-spring-[520,32] group-active/switch:scale-95 checked:translate-x-5 rtl:checked:-translate-x-5",
    ),
    (
        "Tab.item",
        "a tab of a tab list",
        "flex-row items-center justify-center gap-2 min-h-control px-3 shrink-0 whitespace-nowrap text-sm font-semibold text-fg-muted transition duration-instant hover:text-fg active:bg-pressed selected:text-fg disabled:text-fg-subtle",
    ),
    (
        "Tab.item.pills",
        "a pill-styled tab item with opaque high-contrast selected state",
        "rounded-capsule px-3.5 selected:bg-accent selected:text-accent-fg selected:shadow-raise",
    ),
    (
        "Tab.item.enclosed",
        "an enclosed tab item sitting inside a tab well",
        "rounded-control px-3.5 selected:bg-surface-raised selected:text-fg selected:shadow-raise",
    ),
    (
        "Checkbox.mark",
        "the check inside a checked checkbox",
        "size-3.5 text-accent-fg",
    ),
    (
        "Checkbox.dash",
        "the dash inside an indeterminate checkbox",
        "w-2.5 h-0.5 rounded-capsule bg-accent-fg",
    ),
    (
        "Tab.count",
        "a count beside a tab's label, on its own ground (the selected tab's is lit)",
        "min-w-5 px-1 rounded-capsule bg-layer-3 text-xs font-bold leading-snug tabular-nums text-center text-fg-muted group-selected/tab:bg-accent group-selected/tab:text-accent-fg",
    ),
    (
        "Tab.list",
        "a tab list's row",
        "flex-row items-stretch border-b border-border-muted",
    ),
    (
        "Tab.list.pills",
        "a pill-styled tab list on a crisp opaque tray",
        "flex-row items-center gap-1 p-1 rounded-capsule bg-layer-2 border-b-0 inset-ring-hairline inset-ring-border",
    ),
    (
        "Tab.list.enclosed",
        "an enclosed tab list well",
        "flex-row items-stretch gap-0.5 p-0.5 rounded-field bg-layer-2 border-b-0 inset-ring-hairline inset-ring-border",
    ),
    (
        "Tab.mark",
        "the selected tab's mark: an underline (Tab.indicator is how it slides)",
        "inset-x-2 bottom-0 h-0.75 rounded-capsule bg-accent",
    ),
    (
        "Toggle.item",
        "a toggle button, alone or in a toggle group, and a segmented control's segment; aria-pressed: is a toggle that is on, checked: the chosen segment",
        "flex-row items-center justify-center gap-2 min-h-control min-w-control px-3 rounded-control text-sm font-semibold text-fg-muted transition duration-instant hover:bg-hover hover:text-fg active:bg-pressed aria-pressed:bg-layer-4 aria-pressed:text-fg aria-pressed:shadow-raise checked:bg-layer-4 checked:text-fg checked:shadow-raise disabled:text-fg-subtle",
    ),
    (
        "ToggleGroup.frame",
        "a toggle group's and a segmented control's box: the well their items sit in",
        "flex-row items-stretch gap-0.5 p-0.5 rounded-field bg-layer-2 inset-ring-hairline inset-ring-border",
    ),
    (
        "Toolbar.frame",
        "a toolbar's bar",
        "flex-row items-center gap-1 p-1 rounded-field bg-layer-2 inset-ring-hairline inset-ring-border",
    ),
    (
        "Toolbar.separator",
        "the line between runs of a toolbar's items",
        "self-stretch w-px my-1.5 bg-border",
    ),
    (
        "Slider.track",
        "a slider's track",
        "relative grow h-1.5 rounded-capsule bg-track disabled:opacity-50",
    ),
    (
        "Slider.range",
        "the filled part of a slider's track, from its start to the thumb",
        "absolute left-0 top-0 h-full rounded-capsule bg-accent",
    ),
    (
        "Slider.thumb",
        "a slider's thumb",
        "absolute top-1/2 size-5 -translate-x-1/2 -translate-y-1/2 rounded-capsule bg-knob shadow-raise inset-ring-regular inset-ring-accent transition-transform duration-instant group-hover/slider:scale-105 group-active/slider:scale-110 disabled:opacity-50",
    ),
    (
        "Slider.bubble",
        "a floating drag readout bubble above a slider thumb",
        "px-2 py-0.5 rounded-control bg-surface-raised text-xs font-bold tabular-nums text-fg shadow-float inset-ring-hairline inset-ring-border",
    ),
    (
        "OptionCycle.frame",
        "an option cycle (OptionCycle, a console game's `‹ High ›`): the stop around its arrows and value; disabled: greyed",
        "gap-1 min-h-control px-0.5 rounded-control text-fg transition duration-instant hover:bg-hover disabled:text-fg-subtle disabled:opacity-50",
    ),
    (
        "OptionCycle.arrow",
        "an option cycle's previous or next arrow, which a pointer presses: muted until hovered, lit while the cycle has the focus",
        "flex items-center justify-center size-control shrink-0 rounded-control text-fg-muted transition duration-instant hover:text-fg hover:bg-hover active:bg-pressed active:scale-press group-focus-visible/cycle:text-accent-ink disabled:text-fg-subtle disabled:opacity-40",
    ),
    (
        "OptionCycle.value",
        "an option cycle's chosen option, between its arrows",
        "text-base font-semibold text-center leading-tight",
    ),
    (
        "OptionCycle.pips",
        "the row of pips under an option cycle's value, one per option (eight or fewer)",
        "flex-row items-center justify-center gap-1",
    ),
    (
        "OptionCycle.pip",
        "one option's pip under an option cycle's value",
        "size-dot rounded-capsule bg-fg-subtle/45 transition duration-instant",
    ),
    ("OptionCycle.pip.on", "the chosen option's pip", "bg-accent"),
    (
        "NumberInput.frame",
        "a number input's box, around its field and steppers",
        "flex-row items-center rounded-field bg-well inset-ring-hairline inset-ring-well-rim focus-within:inset-ring-regular focus-within:inset-ring-accent disabled:opacity-50",
    ),
    (
        "NumberInput.field",
        "a number input's figure; the frame's rim is the one focus ring, and the part the keys are on (the figure, a stepper) takes the hover wash",
        "grow min-w-0 px-2 text-center text-base font-semibold tabular-nums text-fg focus-visible:bg-hover",
    ),
    (
        "NumberInput.step",
        "a number input's decrement and increment buttons",
        "flex items-center justify-center size-control shrink-0 rounded-control text-lg font-bold text-fg-muted transition duration-instant hover:bg-hover hover:text-fg focus-visible:bg-hover focus-visible:text-fg active:bg-pressed disabled:text-fg-subtle disabled:opacity-40",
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
        "a select's button, showing its value",
        "flex-row items-center justify-between gap-2 min-h-control px-3 rounded-field bg-well inset-ring-hairline inset-ring-well-rim text-fg transition duration-instant hover:inset-ring-rim-strong active:bg-pressed aria-expanded:inset-ring-accent aria-invalid:inset-ring-regular aria-invalid:inset-ring-danger disabled:text-fg-subtle disabled:opacity-50",
    ),
    (
        "Select.list",
        "a select's open list of options on an opaque elevated surface so scene imagery never muddies rows",
        "flex-col p-1 rounded-card bg-linear-to-b from-surface-raised to-surface surface-rim text-fg shadow-float inset-ring-hairline inset-ring-border transition duration-instant ease-out starting:opacity-0 starting:-translate-y-1 exit:opacity-0",
    ),
    (
        "Select.option",
        "an option of a select's list",
        "flex-row items-center gap-2 min-h-control px-3 rounded-control text-fg hover:bg-hover focus:bg-hover active:bg-pressed selected:bg-layer-3 selected:text-fg selected:font-semibold disabled:text-fg-subtle",
    ),
    (
        "Collapsible.trigger",
        "what a collapsible's or accordion item's header presses",
        "flex-row items-center justify-between gap-2 min-h-control px-3 rounded-control text-fg font-semibold hover:bg-hover active:bg-pressed disabled:text-fg-subtle disabled:opacity-50",
    ),
    (
        "Collapsible.chevron",
        "the chevron that turns as it opens",
        "size-4 text-fg-muted transition-transform duration-200 group-aria-expanded/collapsible:rotate-180",
    ),
    (
        "Collapsible.panel",
        "what a collapsible shows while open",
        "flex-col gap-2 px-3 pb-3 text-fg-muted transition ease-out duration-200 starting:opacity-0 starting:-translate-y-1 exit:opacity-0 exit:duration-instant",
    ),
    (
        "Accordion.item",
        "a section of an accordion",
        "flex-col border-b border-border-muted",
    ),
    (
        "Title.wordmark",
        "a game's name set in type where it has no logo (a title or main menu's wordmark): the pack's display face, size and treatment",
        "font-display text-display-3xl leading-tight font-bold tracking-tight text-fg bg-linear-to-b from-fg via-fg to-fg-muted bg-clip-text text-shadow-soft text-shadow-bg",
    ),
    (
        "InputGlyph.key",
        "a keyboard keycap or gamepad glyph cap themed with the active pack",
        "px-1.5 py-0.5 rounded-control bg-linear-to-b from-key-hi to-key-lo surface-rim text-key-fg shadow-key inset-ring-hairline inset-ring-border font-mono font-bold",
    ),
    (
        "Card.frame",
        "a playing card or item card outer frame on an opaque elevated surface so scene art never muddies card text",
        "flex-col overflow-hidden rounded-card bg-linear-to-b from-surface-raised to-surface surface-rim text-fg shadow-float inset-ring-hairline inset-ring-border",
    ),
    (
        "Card.header",
        "a card's title header strip with generous clearance from outer borders",
        "px-3 py-1.5 bg-layer-3/85 border-b border-border-muted font-display font-bold text-sm text-fg",
    ),
    (
        "Card.art",
        "a card's illustration window",
        "overflow-hidden bg-tile",
    ),
    (
        "Card.rules",
        "a card's rules and effect description well",
        "px-3 py-2 text-xs leading-snug text-fg-muted",
    ),
    (
        "Card.cost",
        "a card's resource cost medallion",
        "px-1.5 py-0.5 rounded-capsule bg-accent text-accent-fg font-bold tabular-nums shadow-raise",
    ),
    (
        "Card.rarity",
        "a card's frame by the rarity of what it shows (RpgItemCard): common's, over Panel.frame",
        "",
    ),
    (
        "Card.rarity.common",
        "a common card's subtle frame",
        "inset-ring-hairline inset-ring-border",
    ),
    (
        "Card.rarity.uncommon",
        "an uncommon card's frame: a rim in the rarity's colour",
        "inset-ring-regular inset-ring-uncommon shadow-glow shadow-uncommon/40",
    ),
    (
        "Card.rarity.rare",
        "a rare card's frame: a rim in the rarity's colour",
        "inset-ring-regular inset-ring-rare shadow-glow shadow-rare/40",
    ),
    (
        "Card.rarity.epic",
        "an epic card's frame: a metallic gradient rim and glow in the rarity's colour",
        "border-regular border-gradient-[linear-gradient(135deg,#e5a6ff,#af52de,#6d28d9)] shadow-glow shadow-epic/70",
    ),
    (
        "Card.rarity.legendary",
        "a legendary card's frame: a burnished gold metallic gradient rim and glow",
        "border-regular border-gradient-[linear-gradient(135deg,#ffe680,#f5b800,#9e6c00)] shadow-glow shadow-legendary/70",
    ),
    (
        "Card.rarity.mythic",
        "a mythic card's frame: a prismatic crimson metallic gradient rim and glow",
        "border-regular border-gradient-[linear-gradient(135deg,#ff80a8,#ff3b73,#b31240)] shadow-glow shadow-mythic/70",
    ),
    (
        "Plate.frame",
        "a plate over the scene or inside a panel (the second translucent glass layer), including the room inside its art",
        "px-plate-x py-plate-y rounded-card bg-linear-to-b from-plate-hi to-plate-lo surface-rim text-fg shadow-plate inset-ring-hairline inset-ring-border",
    ),
    (
        "Plate.frame.tight",
        "a small counter or compact plate body",
        "px-plate-tight-x py-plate-tight-y",
    ),
    (
        "Plate.frame.tag",
        "a caption strip or a short text label on its own plate",
        "px-plate-tag-x py-plate-tag-y",
    ),
    (
        "Plate.frame.flush",
        "an image or map whose content reaches its plate's inner edge",
        "p-0",
    ),
    (
        "Tile.frame",
        "a unified game tile container (inventory slot, ability tile, booster, equipment)",
        "rounded-card bg-tile text-fg shadow-sunk inset-ring-hairline inset-ring-border transition duration-control hover:inset-ring-rim-strong hover:brightness-105 active:bg-tile-pressed selected:inset-ring-regular selected:inset-ring-accent selected:shadow-slot-selected",
    ),
    (
        "Tile.face",
        "the inner artwork well of a game tile",
        "rounded-control overflow-hidden bg-surface/60",
    ),
    (
        "Tile.rarity",
        "default common rarity treatment for a game tile",
        "",
    ),
    (
        "Tile.rarity.common",
        "common rarity rim on a game tile",
        "inset-ring-hairline inset-ring-border",
    ),
    (
        "Tile.rarity.uncommon",
        "uncommon rarity rim and subtle glow on a game tile",
        "inset-ring-regular inset-ring-uncommon shadow-glow-sm shadow-uncommon/35",
    ),
    (
        "Tile.rarity.rare",
        "rare rarity rim and subtle glow on a game tile",
        "inset-ring-regular inset-ring-rare shadow-glow-sm shadow-rare/40",
    ),
    (
        "Tile.rarity.epic",
        "epic rarity rim and glow on a game tile",
        "inset-ring-regular inset-ring-epic shadow-glow shadow-epic/50",
    ),
    (
        "Tile.rarity.legendary",
        "legendary rarity rim and glow on a game tile",
        "inset-ring-regular inset-ring-legendary shadow-glow shadow-legendary/55",
    ),
    (
        "Tile.rarity.mythic",
        "mythic rarity rim and glow on a game tile",
        "inset-ring-regular inset-ring-mythic shadow-glow shadow-mythic/60",
    ),
    (
        "Tile.badge",
        "corner hotkey, count or cost pill on a game tile",
        "px-1.25 py-0 rounded-control bg-well text-2xs font-bold tabular-nums text-fg inset-ring-hairline inset-ring-border",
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
        "Well.frame",
        "a recessed description, details or preview well inside a panel",
        "p-md rounded-card bg-well text-fg shadow-sunk inset-ring-hairline inset-ring-border-muted",
    ),
    (
        "Avatar.frame",
        "a player or character portrait frame",
        "overflow-hidden rounded-card bg-tile text-fg-muted shadow-sunk inset-ring-hairline inset-ring-border",
    ),
    (
        "Avatar.frame.circle",
        "a circular portrait frame",
        "rounded-full",
    ),
    (
        "Avatar.frame.square",
        "a rounded-square portrait frame",
        "rounded-card",
    ),
    (
        "EmptyState.frame",
        "a centered empty-state container plate",
        "flex-col items-center justify-center gap-2 p-xl rounded-panel bg-layer-2/70 text-fg-muted inset-ring-hairline inset-ring-border-muted",
    ),
    (
        "Spinner.ring",
        "a density-scaled spinning progress indicator",
        "size-icon shrink-0 rounded-capsule border-regular border-current border-t-transparent animate-spin",
    ),
    (
        "Spinner.ring.xs",
        "extra-small spinner ring",
        "size-icon-xs",
    ),
    ("Spinner.ring.sm", "small spinner ring", "size-icon-sm"),
    ("Spinner.ring.md", "medium spinner ring", "size-icon"),
    ("Spinner.ring.lg", "large spinner ring", "size-icon-lg"),
    (
        "State.locked",
        "visual filter treatment for locked or unearned content (--filter-locked)",
        "grayscale brightness-70",
    ),
    (
        "State.spent",
        "visual filter treatment for spent or defeated content (--filter-spent)",
        "saturate-0 brightness-55",
    ),
    (
        "Counter.value",
        "a counter's number: tabular so a count does not jitter",
        "tabular-nums",
    ),
    (
        "Chip.frame",
        "a tag, badge or chip, and the room inside it: what stands on it takes no pad of its own",
        "px-2 py-0.5 rounded-control bg-layer-3 text-fg inset-ring-hairline inset-ring-border",
    ),
    (
        "Chip.frame.tight",
        "a count badge on a corner of a tile: a closer room inside the same chip",
        "px-1 py-0",
    ),
    (
        "Chip.frame.neutral",
        "a neutral semantic chip",
        "nine-none bg-layer-3 text-fg inset-ring-hairline inset-ring-border",
    ),
    (
        "Chip.frame.accent",
        "an accent semantic chip with guaranteed paired ink",
        "nine-none bg-accent text-accent-fg inset-ring-0",
    ),
    (
        "Chip.frame.success",
        "a success semantic chip with guaranteed paired ink",
        "nine-none bg-success text-success-fg inset-ring-0",
    ),
    (
        "Chip.frame.warn",
        "a warning semantic chip with guaranteed paired ink",
        "nine-none bg-warn text-warn-fg inset-ring-0",
    ),
    (
        "Chip.frame.danger",
        "a danger semantic chip with guaranteed paired ink",
        "nine-none bg-danger text-danger-fg inset-ring-0",
    ),
    (
        "Chip.frame.info",
        "an info semantic chip with guaranteed paired ink",
        "nine-none bg-info text-info-fg inset-ring-0",
    ),
    (
        "Chip.frame.gold",
        "a gold highlight/best chip with guaranteed paired ink",
        "nine-none bg-gold-fill text-gold-fill-fg inset-ring-0",
    ),
    (
        "Chip.frame.silver",
        "a silver award chip with guaranteed paired ink",
        "nine-none bg-silver text-silver-fg inset-ring-0",
    ),
    (
        "Chip.frame.bronze",
        "a bronze award chip with guaranteed paired ink",
        "nine-none bg-bronze text-bronze-fg inset-ring-0",
    ),
    (
        "Chip.frame.epic",
        "an epic rarity chip with guaranteed paired ink",
        "nine-none bg-epic text-epic-fg inset-ring-0",
    ),
    (
        "Chip.frame.legendary",
        "a legendary rarity chip with guaranteed paired ink",
        "nine-none bg-legendary text-legendary-fg inset-ring-0",
    ),
    (
        "Chip.frame.mythic",
        "a mythic rarity chip with guaranteed paired ink",
        "nine-none bg-mythic text-mythic-fg inset-ring-0",
    ),
    (
        "Chip.frame.muted",
        "a subdued muted chip",
        "nine-none bg-layer-2 text-fg-muted inset-ring-hairline inset-ring-border-muted",
    ),
    (
        "Field.frame",
        "a text field or input's box (an Input's own, by default): its focus, invalid value, read-only and disabled states",
        "min-h-control px-3 py-2 rounded-field bg-well text-base text-fg inset-ring-hairline inset-ring-well-rim placeholder:text-fg-subtle data-readonly:bg-transparent data-readonly:inset-ring-border aria-invalid:inset-ring-regular aria-invalid:inset-ring-danger focus:inset-ring-regular focus:inset-ring-accent focus-visible:inset-ring-thick focus-visible:inset-ring-focus disabled:opacity-50 disabled:inset-ring-well-rim",
    ),
    (
        "Field.area",
        "a multi-line text field's box (an Input with multiline or rows, by default), in the same states",
        "min-h-control px-3 py-2 rounded-field bg-well text-base text-fg inset-ring-hairline inset-ring-well-rim placeholder:text-fg-subtle data-readonly:bg-transparent data-readonly:inset-ring-border aria-invalid:inset-ring-regular aria-invalid:inset-ring-danger focus:inset-ring-regular focus:inset-ring-accent focus-visible:inset-ring-thick focus-visible:inset-ring-focus disabled:opacity-50 disabled:inset-ring-well-rim",
    ),
    (
        "Field.label",
        "a labelled field's label (TextField, TextArea)",
        "text-sm font-semibold text-fg",
    ),
    (
        "Field.hint",
        "the description or character count under a field",
        "text-xs text-fg-muted",
    ),
    (
        "Field.error",
        "what is wrong with a field's value, under it",
        "text-xs font-semibold text-danger",
    ),
    (
        "Badge.frame",
        "a status tag: words or a count (Badge)",
        "min-w-5 h-5 px-1.5 rounded-capsule text-2xs font-bold uppercase tracking-label whitespace-nowrap bg-layer-3 text-fg inset-ring-hairline inset-ring-border",
    ),
    (
        "Badge.frame.neutral",
        "a neutral badge",
        "nine-none bg-layer-3 text-fg inset-ring-hairline inset-ring-border",
    ),
    (
        "Badge.frame.accent",
        "an accent badge",
        "nine-none bg-accent surface-rim text-accent-fg inset-ring-0",
    ),
    (
        "Badge.frame.success",
        "a success badge",
        "nine-none bg-success surface-rim text-success-fg inset-ring-0",
    ),
    (
        "Badge.frame.warn",
        "a warning badge",
        "nine-none bg-warn surface-rim text-warn-fg inset-ring-0",
    ),
    (
        "Badge.frame.danger",
        "a danger badge (unread, alert)",
        "nine-none bg-danger surface-rim text-danger-fg inset-ring-0",
    ),
    (
        "Badge.frame.info",
        "an informational badge",
        "nine-none bg-info surface-rim text-info-fg inset-ring-0",
    ),
    (
        "Badge.frame.gold",
        "a gold badge (1st place, best, premium)",
        "nine-none bg-gold-fill surface-rim text-gold-fill-fg inset-ring-0",
    ),
    (
        "Badge.frame.silver",
        "a silver badge (2nd place, medal)",
        "nine-none bg-silver surface-rim text-silver-fg inset-ring-0",
    ),
    (
        "Badge.frame.bronze",
        "a bronze badge (3rd place, medal)",
        "nine-none bg-bronze surface-rim text-bronze-fg inset-ring-0",
    ),
    (
        "Badge.frame.epic",
        "an epic rarity badge",
        "nine-none bg-epic surface-rim text-epic-fg inset-ring-0",
    ),
    (
        "Badge.frame.legendary",
        "a legendary rarity badge",
        "nine-none bg-legendary-fill surface-rim text-legendary-fill-fg inset-ring-0",
    ),
    (
        "Badge.frame.mythic",
        "a mythic rarity badge",
        "nine-none bg-mythic surface-rim text-mythic-fg inset-ring-0",
    ),
    (
        "Badge.frame.muted",
        "a muted secondary badge",
        "nine-none bg-layer-2 text-fg-muted inset-ring-hairline inset-ring-border-muted",
    ),
    (
        "Badge.frame.soft",
        "soft translucent tinted badge modifier",
        "nine-none bg-none bg-layer-2/85 text-fg inset-ring-hairline inset-ring-border",
    ),
    (
        "Badge.frame.outline",
        "transparent outlined badge modifier",
        "nine-none bg-none bg-transparent text-fg inset-ring-hairline inset-ring-border-strong",
    ),
    (
        "Badge.dot",
        "a badge that is only a dot",
        "size-2.5 rounded-capsule bg-fg-muted ring-regular ring-bg",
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
    ("Divider.line", "a divider's hairline", "bg-border"),
    (
        "Divider.label",
        "the words centred on a divider",
        "text-xs font-semibold uppercase tracking-label text-fg-muted",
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
        "flex-col gap-0.5 py-2 px-3 rounded-block bg-surface-overlay text-sm text-fg shadow-overlay inset-ring-hairline inset-ring-border",
    ),
    (
        "Row.frame",
        "a row of a list, table or feed",
        "rounded-control bg-layer-3 text-fg",
    ),
    (
        "Row.frame.selected",
        "the chosen row, or the local player's, found at a glance among its neighbours: a plate in the accent, strongest at its leading edge, and the accent's glow; a fill and a glow rather than an edge, since themes frame rows with nine-slice art",
        "rounded-control bg-linear-to-r from-accent/18 to-accent/5 text-fg shadow-glow shadow-accent/50",
    ),
    (
        "Row.frame.muted",
        "a row out of play (disconnected, locked, spent)",
        "rounded-control bg-layer-3 text-fg-muted",
    ),
    (
        "Head.frame",
        "a table or list's head row",
        "rounded-control bg-surface text-fg-muted",
    ),
    (
        "DataRows.row",
        "DataRows.row",
        "@Layout.grid gap-md items-start @max-md/data-rows:grid-cols-[minmax(0,1fr)_auto] @max-md/data-rows:gap-sm",
    ),
    (
        "DataRows.item",
        "DataRows.item",
        "p-md justify-start hover:bg-surface-hover",
    ),
];
