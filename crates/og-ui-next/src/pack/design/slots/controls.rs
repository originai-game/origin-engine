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
        "a button's body: a solid steel plate with a lit top bevel, a dark lip under it and a press that sinks it (hover, pressed, aria-pressed, selected, disabled, aria-busy)",
        "font-display uppercase tracking-md corner-cut rounded-button transition duration-instant active:translate-y-px text-fg bg-linear-to-b from-raised-hi to-raised-lo surface-bevel surface-lip shadow-raise inset-ring-regular inset-ring-border-strong hover:from-raised-hover-hi hover:to-raised-hover-lo hover:inset-ring-accent active:bg-none active:bg-raised-pressed active:shadow-held aria-pressed:bg-none aria-pressed:bg-accent-surface aria-pressed:inset-ring-accent selected:bg-none selected:bg-accent-surface selected:inset-ring-accent disabled:text-fg-subtle disabled:bg-none disabled:bg-fill disabled:shadow-none disabled:inset-ring-border aria-busy:cursor-wait",
    ),
    (
        "Button.plate.primary",
        "the main action: a gold plate with a bright bevel, a deep lip, its dark ink and a glow while hovered",
        "text-accent-fill-fg bg-linear-to-b from-accent-hi to-accent-lo surface-bevel surface-lip shadow-raise inset-ring-regular inset-ring-lit hover:brightness-110 hover:shadow-glow-md hover:shadow-accent-lo/50 active:brightness-95 active:shadow-held aria-pressed:brightness-95 selected:brightness-95 selected:bg-linear-to-b aria-pressed:bg-linear-to-b",
    ),
    (
        "Button.plate.danger",
        "a destructive action: a crimson plate with a bevel, a deep lip and a glow while hovered",
        "text-danger-fill-fg bg-linear-to-b from-danger-hi to-danger-lo surface-bevel surface-lip shadow-raise inset-ring-regular inset-ring-lit hover:brightness-110 hover:shadow-glow-md hover:shadow-danger/45 active:brightness-95 active:shadow-held aria-pressed:brightness-95 selected:brightness-95 selected:bg-linear-to-b aria-pressed:bg-linear-to-b",
    ),
    (
        "Button.plate.warning",
        "an action with a cost or a risk: an amber plate with a bevel and a lip",
        "text-warn-fg bg-linear-to-b from-warn-hi to-warn-lo surface-bevel surface-lip shadow-raise inset-ring-regular inset-ring-lit hover:brightness-110 active:brightness-95 active:shadow-held aria-pressed:brightness-95 selected:brightness-95 selected:bg-linear-to-b aria-pressed:bg-linear-to-b",
    ),
    (
        "Button.plate.contrast",
        "the inverse of the page: a bright steel plate on a dark page",
        "text-fg-inverse bg-none bg-linear-to-b from-fg to-fg-muted surface-bevel surface-lip shadow-raise inset-ring-0 hover:brightness-110 active:brightness-95",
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
        "size-5 shrink-0 rounded-capsule border-thick border-current border-t-transparent animate-spin",
    ),
    (
        "Button.glyph",
        "the binding glyph a button leads with (A Upgrade, E Open): a cap set off from the label",
        "@Layout.content -ms-1",
    ),
    (
        "Button.cost",
        "what a button's action costs, after its label: a darker inlay on the plate with the currency's icon and the figure",
        "@Layout.content flex-row items-center gap-1 ms-1 px-2 py-0.5 corner-cut rounded-control bg-shade-deep/30 font-display text-base font-bold tabular-nums leading-tight whitespace-nowrap",
    ),
    (
        "Button.cost-icon",
        "the currency icon in a button's cost",
        "size-icon shrink-0 text-gold",
    ),
    (
        "Button.badge",
        "a short tag at a button's trailing edge (NEW, x2): a lit danger tag that pops in",
        "@Layout.content ms-1 px-1.5 py-0.5 corner-cut rounded-control bg-linear-to-b from-danger-hi to-danger-lo text-danger-fill-fg font-display text-xs font-bold uppercase tracking-md leading-tight whitespace-nowrap shadow-raise animate-pop",
    ),
    (
        "Checkbox.indicator",
        "a checkbox's box: a chunky recessed socket that lights into a gold plate while checked; checked: and indeterminate: follow the checkbox",
        "flex items-center justify-center size-8 shrink-0 corner-cut rounded-control bg-well shadow-sunk inset-ring-regular inset-ring-border-strong text-accent-fill-fg transition duration-instant group-hover/checkbox:inset-ring-accent group-active/checkbox:scale-press checked:bg-linear-to-b checked:from-accent-hi checked:to-accent-lo checked:inset-ring-lit checked:shadow-glow-sm checked:shadow-accent/50 indeterminate:bg-linear-to-b indeterminate:from-accent-hi indeterminate:to-accent-lo indeterminate:inset-ring-lit aria-invalid:inset-ring-danger disabled:opacity-50",
    ),
    (
        "Checkbox.mark",
        "the check stamped into a checked checkbox",
        "size-6 text-accent-fill-fg",
    ),
    (
        "Checkbox.dash",
        "the bar inside an indeterminate checkbox",
        "w-4 h-1 rounded-capsule bg-accent-fill-fg",
    ),
    (
        "Switch.track",
        "a switch's slot: a wide recessed track with ticks the lever plate slides along; checked: follows the switch",
        "relative flex-row items-center w-28 h-10 shrink-0 corner-cut rounded-control bg-well surface-ticks shadow-sunk inset-ring-regular inset-ring-border-strong transition duration-200 group-hover/switch:inset-ring-accent group-active/switch:scale-press checked:inset-ring-accent-lo disabled:opacity-50",
    ),
    (
        "Switch.range",
        "the glow the track takes while on, behind the lever; checked: follows the switch",
        "absolute inset-1 corner-cut rounded-control bg-linear-to-r from-transparent to-accent/40 opacity-0 checked:opacity-100 transition-opacity duration-200",
    ),
    (
        "Switch.thumb",
        "the lever: a bevelled plate half the track wide that names the state (OFF in steel at the start, ON lit gold at the end)",
        "absolute top-1 start-1 flex-row items-center justify-center w-13 h-8 corner-cut rounded-control bg-linear-to-b from-raised-hi to-raised-lo surface-bevel surface-lip shadow-raise inset-ring-regular inset-ring-border-strong text-fg transition-transform ease-spring-[520,32] group-active/switch:scale-95 checked:translate-x-13 rtl:checked:-translate-x-13 checked:from-accent-hi checked:to-accent-lo checked:text-accent-fill-fg checked:inset-ring-lit checked:shadow-glow-sm checked:shadow-accent/50",
    ),
    (
        "Switch.state",
        "the word on the lever (ON, OFF)",
        "font-display text-sm font-bold uppercase tracking-md leading-none",
    ),
    (
        "Tab.list",
        "a game tab bar: a plate the tabs sit on, the lit plate sliding behind the selected one",
        "flex-row items-stretch gap-1 p-1 corner-cut rounded-field bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-regular inset-ring-border",
    ),
    (
        "Tab.list.underline",
        "a lighter tab row inside a panel: no plate, a rule under it",
        "p-0 gap-2 nine-none bg-none bg-transparent shadow-none inset-ring-0 border-b border-border-muted",
    ),
    (
        "Tab.list.pills",
        "a row of filter chips: no plate of its own",
        "p-0 gap-2 nine-none bg-none bg-transparent shadow-none inset-ring-0",
    ),
    (
        "Tab.item",
        "a tab of a tab bar: big display words, dim until selected, then in the lit plate's ink",
        "flex-row items-center justify-center gap-2 min-h-control-lg px-5 shrink-0 whitespace-nowrap corner-cut rounded-control font-display text-lg font-bold uppercase tracking-md text-fg-muted transition duration-instant hover:text-fg hover:bg-hover active:bg-pressed selected:text-accent-fill-fg selected:hover:bg-transparent disabled:text-fg-subtle disabled:opacity-60",
    ),
    (
        "Tab.item.underline",
        "a tab of a lighter tab row: lit in the foreground ink over the bar under it",
        "min-h-control px-4 text-base selected:text-fg",
    ),
    (
        "Tab.item.pills",
        "a filter chip: a steel plate, lit gold while selected",
        "min-h-control px-4 text-base bg-linear-to-b from-raised-hi to-raised-lo surface-bevel shadow-raise inset-ring-regular inset-ring-border-strong hover:inset-ring-accent selected:from-accent-hi selected:to-accent-lo selected:inset-ring-lit selected:shadow-glow-sm selected:shadow-accent/40",
    ),
    (
        "Tab.mark",
        "the selected tab's lit plate, behind its words (Tab.indicator is how it slides)",
        "inset-0 corner-cut rounded-control bg-linear-to-b from-accent-hi to-accent-lo surface-bevel shadow-glow-sm shadow-accent/45 inset-ring-regular inset-ring-lit",
    ),
    (
        "Tab.mark.underline",
        "the selected tab's bar under a lighter tab row",
        "inset-x-2 top-auto bottom-0 h-1 bg-none bg-accent shadow-glow-sm shadow-accent/60 inset-ring-0",
    ),
    (
        "Tab.count",
        "a count beside a tab's words, on its own inlay (darker on the lit tab)",
        "min-w-6 px-1.5 corner-cut rounded-control bg-layer-4 font-display text-sm font-bold leading-snug tabular-nums text-center text-fg tracking-normal group-selected/tab:bg-shade-deep/30 group-selected/tab:text-accent-fill-fg",
    ),
    (
        "Tab.dot",
        "the mark of something new behind a tab",
        "size-2.5 shrink-0 rounded-capsule bg-danger shadow-glow-sm shadow-danger/60 animate-pulse",
    ),
    (
        "Tab.bumper",
        "the shoulder-button cap at each end of a tab bar (Q / E, LB / RB), which a pointer presses too",
        "@Layout.content flex-row items-center justify-center px-2 min-h-control-lg rounded-control transition duration-instant hover:bg-hover active:scale-press",
    ),
    (
        "Toggle.item",
        "a toggle button, alone or in a toggle group, and a segmented control's segment: a steel plate that lights gold while on; aria-pressed: is a toggle that is on, checked: the chosen segment",
        "flex-row items-center justify-center gap-2 min-h-control min-w-control px-5 corner-cut rounded-control font-display text-base font-bold uppercase tracking-md text-fg-muted bg-linear-to-b from-raised-hi to-raised-lo surface-bevel shadow-raise inset-ring-regular inset-ring-border transition duration-instant hover:text-fg hover:inset-ring-border-strong active:translate-y-px active:shadow-held aria-pressed:from-accent-hi aria-pressed:to-accent-lo aria-pressed:text-accent-fill-fg aria-pressed:inset-ring-lit aria-pressed:shadow-glow-sm aria-pressed:shadow-accent/40 checked:from-accent-hi checked:to-accent-lo checked:text-accent-fill-fg checked:inset-ring-lit checked:shadow-glow-sm checked:shadow-accent/40 disabled:text-fg-subtle disabled:opacity-60",
    ),
    (
        "ToggleGroup.frame",
        "a toggle group's and a segmented control's box: the recessed slot its plates sit in",
        "flex-row items-stretch gap-1 p-1 corner-cut rounded-field bg-well shadow-sunk inset-ring-regular inset-ring-border",
    ),
    (
        "Toolbar.frame",
        "a toolbar's bar: a bevelled plate",
        "flex-row items-center gap-1.5 p-1.5 corner-cut rounded-field bg-linear-to-b from-plate-hi to-plate-lo surface-bevel shadow-plate inset-ring-regular inset-ring-border",
    ),
    (
        "Toolbar.separator",
        "the groove between runs of a toolbar's items",
        "self-stretch w-0.5 my-1 bg-linear-to-b from-transparent via-border-strong to-transparent",
    ),
    (
        "Slider.track",
        "a slider's thick recessed track",
        "relative grow h-4 corner-cut rounded-control bg-well shadow-sunk inset-ring-regular inset-ring-border disabled:opacity-50",
    ),
    (
        "Slider.range",
        "the lit part of a slider's track, from its start (or its centre mark) to the thumb",
        "absolute top-0 h-full corner-cut rounded-control bg-linear-to-b from-accent-hi to-accent-lo surface-bevel shadow-glow-sm shadow-accent/40",
    ),
    (
        "Slider.segment",
        "a notch cutting a slider's track into segments; data-passed: once the fill reaches it",
        "absolute inset-y-0 w-0.5 -translate-x-1/2 rtl:translate-x-1/2 bg-shade-deep/55 data-passed:bg-shade-deep/35 pointer-events-none",
    ),
    (
        "Slider.thumb",
        "a slider's thumb: an upright bevelled plate with a lit grip line, ringed in the accent while focused",
        "absolute top-1/2 flex items-center justify-center w-5 h-9 -translate-x-1/2 -translate-y-1/2 corner-cut rounded-control bg-linear-to-b from-raised-hover-hi to-raised-lo surface-bevel surface-lip shadow-raise inset-ring-regular inset-ring-lit transition-transform duration-instant group-hover/slider:scale-105 group-active/slider:scale-110 group-focus-visible/slider:inset-ring-accent group-focus-visible/slider:shadow-glow-sm group-focus-visible/slider:shadow-accent/60 disabled:opacity-50",
    ),
    (
        "Slider.grip",
        "the grip line on a slider's thumb",
        "w-0.5 h-4 rounded-capsule bg-accent-hi",
    ),
    (
        "Slider.value",
        "a slider's value beside its track: a big tabular figure",
        "@Layout.content min-w-16 text-end font-display text-2xl font-bold leading-none tabular-nums text-fg",
    ),
    (
        "Slider.bubble",
        "the value readout above a slider's thumb while it is dragged or focused",
        "px-2.5 py-1 corner-cut rounded-control bg-linear-to-b from-surface-raised to-surface surface-bevel font-display text-lg font-bold tabular-nums text-fg shadow-float inset-ring-regular inset-ring-border-strong",
    ),
    (
        "OptionCycle.frame",
        "an option cycle (OptionCycle, a console game's `‹ High ›`), the game's default value picker: a recessed slot around its arrow plates and value; disabled: greyed",
        "gap-2 min-h-control-lg p-1 corner-cut rounded-field bg-well shadow-sunk inset-ring-regular inset-ring-border text-fg transition duration-instant hover:inset-ring-border-strong disabled:text-fg-subtle disabled:opacity-50",
    ),
    (
        "OptionCycle.arrow",
        "an option cycle's previous or next arrow: a bevelled steel plate a pointer presses, lit gold while the cycle has the focus",
        "flex items-center justify-center size-control shrink-0 corner-cut rounded-control bg-linear-to-b from-raised-hi to-raised-lo surface-bevel surface-lip shadow-raise inset-ring-regular inset-ring-border-strong text-fg transition duration-instant hover:inset-ring-accent hover:text-accent-ink active:translate-y-px active:shadow-held group-focus-visible/cycle:from-accent-hi group-focus-visible/cycle:to-accent-lo group-focus-visible/cycle:text-accent-fill-fg group-focus-visible/cycle:inset-ring-lit disabled:text-fg-subtle disabled:opacity-40",
    ),
    (
        "OptionCycle.value",
        "an option cycle's chosen option, between its arrows: big display words",
        "font-display text-3xl font-bold uppercase tracking-md text-center leading-tight",
    ),
    (
        "OptionCycle.detail",
        "the line under an option cycle's value that says what the chosen option does",
        "text-sm text-fg-muted text-center leading-snug",
    ),
    (
        "OptionCycle.pips",
        "the row of position pips under an option cycle's value, one per option (twelve or fewer)",
        "flex-row items-center justify-center gap-1",
    ),
    (
        "OptionCycle.pip",
        "one option's pip: a short bar",
        "h-1.5 w-5 corner-cut rounded-capsule bg-fg-subtle/35 transition duration-instant",
    ),
    (
        "OptionCycle.pip.on",
        "the chosen option's pip, lit",
        "bg-accent shadow-glow-sm shadow-accent/60",
    ),
    (
        "NumberInput.frame",
        "a quantity stepper's slot, around its figure and step plates",
        "flex-row items-center gap-1 p-1 corner-cut rounded-field bg-well shadow-sunk inset-ring-regular inset-ring-border focus-within:inset-ring-accent disabled:opacity-50",
    ),
    (
        "NumberInput.field",
        "a quantity stepper's figure: big and tabular; the slot's rim is the one focus ring",
        "grow min-w-0 px-2 text-center font-display text-2xl font-bold tabular-nums text-fg focus-visible:bg-hover",
    ),
    (
        "NumberInput.step",
        "a quantity stepper's minus and plus: bevelled steel plates",
        "flex items-center justify-center size-control shrink-0 corner-cut rounded-control bg-linear-to-b from-raised-hi to-raised-lo surface-bevel surface-lip shadow-raise inset-ring-regular inset-ring-border-strong font-display text-xl font-bold text-fg transition duration-instant hover:inset-ring-accent hover:text-accent-ink focus-visible:inset-ring-accent active:translate-y-px active:shadow-held disabled:text-fg-subtle disabled:opacity-40",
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
        "flex-row items-center gap-2 min-h-control-lg p-1 corner-cut rounded-field bg-well shadow-sunk inset-ring-regular inset-ring-border text-fg transition duration-instant hover:inset-ring-border-strong aria-expanded:inset-ring-accent aria-invalid:inset-ring-danger disabled:text-fg-subtle disabled:opacity-50",
    ),
    (
        "Select.arrow",
        "a select's previous or next arrow, which a pointer presses to step it without opening the list: a bevelled steel plate, lit while the select has the focus",
        "flex items-center justify-center size-control-sm shrink-0 corner-cut rounded-control bg-linear-to-b from-raised-hi to-raised-lo surface-bevel shadow-raise inset-ring-regular inset-ring-border-strong text-fg transition duration-instant hover:inset-ring-accent hover:text-accent-ink active:translate-y-px active:shadow-held group-focus-visible/select:from-accent-hi group-focus-visible/select:to-accent-lo group-focus-visible/select:text-accent-fill-fg group-focus-visible/select:inset-ring-lit",
    ),
    (
        "Select.value",
        "a select's chosen option between its arrows",
        "font-display text-lg font-bold uppercase tracking-md text-center leading-tight",
    ),
    (
        "Select.list",
        "a select's open list of options: an opaque bevelled plate so scene imagery never muddies rows",
        "flex-col gap-0.5 p-1.5 corner-cut rounded-card bg-linear-to-b from-surface-raised to-surface surface-bevel text-fg shadow-float inset-ring-regular inset-ring-border-strong transition duration-instant ease-out starting:opacity-0 starting:-translate-y-1 exit:opacity-0",
    ),
    (
        "Select.option",
        "an option of a select's list: the chosen one lit from its leading edge",
        "flex-row items-center gap-3 min-h-control px-4 corner-cut rounded-control text-base font-semibold text-fg-muted hover:bg-hover hover:text-fg focus:bg-hover focus:text-fg active:bg-pressed selected:bg-linear-to-r selected:from-accent/30 selected:to-transparent selected:text-fg selected:font-bold disabled:text-fg-subtle disabled:opacity-60",
    ),
    (
        "Title.wordmark",
        "a game's name set in type where it has no logo (a title or main menu's wordmark): the pack's display face, size and treatment",
        "font-display text-display-3xl leading-tight font-bold tracking-tight text-fg bg-linear-to-b from-fg via-fg to-fg-muted bg-clip-text text-shadow-soft text-shadow-bg",
    ),
    (
        "InputGlyph.key",
        "a keyboard keycap or pad button cap: a raised bevelled key with a deep bottom lip, its legend in bold display type",
        "px-2 py-0.5 corner-cut rounded-control bg-linear-to-b from-key-hi to-key-lo surface-bevel surface-lip text-key-fg shadow-key inset-ring-regular inset-ring-border-strong font-display font-bold uppercase",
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
        "a counter's number: bold display figures, tabular so a count does not jitter",
        "font-display font-bold tabular-nums",
    ),
    (
        "Chip.frame",
        "a tag, badge or chip, and the room inside it: a small cut plate; what stands on it takes no pad of its own",
        "px-2.5 py-0.5 corner-cut rounded-control bg-layer-3 surface-bevel text-sm font-semibold text-fg inset-ring-regular inset-ring-border",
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
        "a text field or input's box (an Input's own, by default): a deep recessed slot, its focus, invalid value, read-only and disabled states",
        "min-h-control-lg px-4 py-2 corner-cut rounded-field bg-well shadow-sunk text-lg text-fg inset-ring-regular inset-ring-border placeholder:text-fg-subtle data-readonly:bg-transparent data-readonly:shadow-none data-readonly:inset-ring-border-muted aria-invalid:inset-ring-danger focus:inset-ring-accent focus-visible:inset-ring-thick focus-visible:inset-ring-focus disabled:opacity-50",
    ),
    (
        "Field.area",
        "a multi-line text field's box (an Input with multiline or rows, by default), in the same states",
        "min-h-control-lg px-4 py-2 corner-cut rounded-field bg-well shadow-sunk text-lg text-fg inset-ring-regular inset-ring-border placeholder:text-fg-subtle data-readonly:bg-transparent data-readonly:shadow-none data-readonly:inset-ring-border-muted aria-invalid:inset-ring-danger focus:inset-ring-accent focus-visible:inset-ring-thick focus-visible:inset-ring-focus disabled:opacity-50",
    ),
    (
        "Field.label",
        "a labelled field's label (TextField, TextArea)",
        "text-base font-bold text-fg",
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
        "min-w-6 h-6 px-2 corner-cut rounded-control font-display text-xs font-bold uppercase tracking-md whitespace-nowrap bg-layer-3 surface-bevel text-fg inset-ring-regular inset-ring-border",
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
        "a badge that is only a dot: a lit gem",
        "size-3 rounded-capsule bg-fg-muted ring-regular ring-bg shadow-glow-sm",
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
        "bg-linear-to-r from-transparent via-border-strong to-transparent",
    ),
    (
        "Divider.label",
        "the words centred on a divider: short display words",
        "font-display text-sm font-bold uppercase tracking-md text-fg-muted",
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
];
