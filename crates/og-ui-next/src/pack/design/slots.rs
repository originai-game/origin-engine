//! Default pack slot class definitions (`Component.slot[.variant]`).

/// The slots a pack dresses (`variants` keys), each with what it is and
/// the default pack's own dressing. The default pack declares each, so a
/// component's `packClass` on one resolves under every pack; a slot no
/// layer names stays an unknown class. A HUD plate's default is a nearly
/// opaque ground with its ink, so its text reads over any scene: a
/// component's translucent or cleared fill under it is overruled. A row
/// and a table head are opaque grounds with their inks for the same
/// reason: the lists, tables and feeds that sit over the scene.
pub const SLOTS: &[(&str, &str, &str)] = &[
    (
        "Flourish.glow",
        "emitted light, independent of the scheme's ink",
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
        "rounded-panel bg-raised-pressed text-fg",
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
        "scheme-dark emitter-confetti",
    ),
    (
        "Celebrate.embers",
        "the rising level-up embers resource",
        "scheme-dark emitter-embers",
    ),
    (
        "Celebrate.firework",
        "each firework shell's resource",
        "scheme-dark emitter-firework",
    ),
    (
        "Celebrate.sparks",
        "the radial burst's resource",
        "scheme-dark emitter-sparks",
    ),
    (
        "Press.feedback",
        "the squash a control that answers a press shows under it, unless its own classes move it under active (its default is the motion tokens': Timing::press)",
        "",
    ),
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
        "Reward.pop",
        "a reward or a reveal arriving: how it pops in (in its turn under List.cascade)",
        "animate-pop",
    ),
    (
        "Tab.indicator",
        "the mark under a selected tab or segment, sliding from the one it replaces (Timing::indicator)",
        "",
    ),
    (
        "Bar.fill",
        "a bar's or meter's fill: how it eases to a new value (Timing::bar)",
        "",
    ),
    (
        "Bar.trail",
        "the trail behind a bar's fill: what was just lost, draining after the fill (Timing::trail)",
        "",
    ),
    (
        "Attention.cue",
        "what a control plays once when it turns from disabled to enabled",
        "animate-nudge",
    ),
    (
        "Count.roll",
        "a number that rolls to a new value: on the Text that holds it, it counts up or down on the count row (Timing::count)",
        "",
    ),
    (
        "Modal.scrim",
        "the scrim behind a dialog: what dims the screen and how it fades in and out, apart from the dialog's pop (Timing::scrim)",
        "",
    ),
    (
        "Focus.ring",
        "the ring a control shows while a keyboard or pad focuses it, unless its own classes style focus-visible: outside the part, a gap off it, so it reads on a filled button and never crosses a label (a drawn part's ring is its silhouette, grown); in the focus colour of the ground it lies on: the scheme of the surface under it (an ancestor's or a backdrop's), and the dark scheme's bare over the scene",
        "outline-thick outline-focus outline-offset-2",
    ),
    (
        "Button.plate",
        "a button's body: rune-kit's neutral variant, and the states every variant shares (hover, pressed, a toggle's aria-pressed, selected, disabled, aria-busy)",
        "rounded-button text-fg bg-raised-lo shadow-raise inset-shadow-sunk inset-ring-hairline inset-ring-border-strong transition duration-control hover:bg-none hover:bg-raised-hover-lo hover:shadow-plate hover:inset-ring-well-rim active:bg-none active:bg-raised-pressed aria-pressed:bg-none aria-pressed:bg-border-strong aria-pressed:inset-ring-regular aria-pressed:inset-ring-accent selected:bg-none selected:bg-border-strong selected:inset-ring-regular selected:inset-ring-accent disabled:text-fg-subtle disabled:bg-none disabled:bg-fill disabled:shadow-none disabled:inset-ring-hairline disabled:inset-ring-border aria-busy:opacity-80",
    ),
    (
        "Button.plate.primary",
        "the main action (rune-kit's submit)",
        "text-accent-fg bg-linear-to-b from-sheen to-transparent to-48% bg-accent inset-shadow-none inset-ring-0 hover:bg-linear-to-b hover:from-sheen hover:to-lit hover:to-60% hover:bg-accent active:bg-linear-to-b active:from-shade active:to-transparent active:to-60% active:bg-accent aria-pressed:bg-linear-to-b aria-pressed:from-shade aria-pressed:to-transparent aria-pressed:to-60% aria-pressed:bg-accent selected:bg-linear-to-b selected:from-shade selected:to-transparent selected:to-60% selected:bg-accent",
    ),
    (
        "Button.plate.danger",
        "a destructive action",
        "text-danger-fg bg-linear-to-b from-sheen to-transparent to-48% bg-danger inset-shadow-none inset-ring-0 hover:bg-linear-to-b hover:from-sheen hover:to-lit hover:to-60% hover:bg-danger active:bg-linear-to-b active:from-shade active:to-transparent active:to-60% active:bg-danger aria-pressed:bg-linear-to-b aria-pressed:from-shade aria-pressed:to-transparent aria-pressed:to-60% aria-pressed:bg-danger selected:bg-linear-to-b selected:from-shade selected:to-transparent selected:to-60% selected:bg-danger",
    ),
    (
        "Button.plate.warning",
        "an action with a cost or a risk",
        "text-warn-fg bg-linear-to-b from-sheen to-transparent to-48% bg-warn inset-shadow-none inset-ring-0 hover:bg-linear-to-b hover:from-sheen hover:to-lit hover:to-60% hover:bg-warn active:bg-linear-to-b active:from-shade active:to-transparent active:to-60% active:bg-warn aria-pressed:bg-linear-to-b aria-pressed:from-shade aria-pressed:to-transparent aria-pressed:to-60% aria-pressed:bg-warn selected:bg-linear-to-b selected:from-shade selected:to-transparent selected:to-60% selected:bg-warn",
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
        "Button.spinner",
        "what a busy button shows before its label",
        "size-4 shrink-0 rounded-capsule border-regular border-current border-t-transparent animate-spin",
    ),
    (
        "Checkbox.indicator",
        "a checkbox's box; checked: and indeterminate: follow the checkbox",
        "flex items-center justify-center size-5 shrink-0 rounded-control bg-fill-strong inset-ring-regular inset-ring-rim-strong text-accent-fg transition duration-instant group-hover/checkbox:inset-ring-accent group-active/checkbox:scale-press checked:bg-accent checked:inset-ring-0 indeterminate:bg-accent indeterminate:inset-ring-0 aria-invalid:inset-ring-danger disabled:opacity-50",
    ),
    (
        "Radio.indicator",
        "a radio's circle; checked: follows the radio",
        "flex items-center justify-center size-5 shrink-0 rounded-capsule bg-fill-strong inset-ring-regular inset-ring-rim-strong transition duration-instant group-hover/radio:inset-ring-accent group-active/radio:scale-press checked:inset-ring-accent disabled:opacity-50",
    ),
    (
        "Radio.dot",
        "the dot inside a checked radio",
        "size-2.5 rounded-capsule bg-accent scale-0 transition-transform duration-instant group-checked/radio:scale-100",
    ),
    (
        "Switch.track",
        "a switch's track, retaining its edge around the checked fill; checked: follows the switch",
        "relative h-6 w-11 shrink-0 rounded-capsule bg-fill-strong inset-ring-hairline inset-ring-rim-strong transition duration-200 group-hover/switch:inset-ring-accent group-active/switch:scale-press disabled:opacity-50",
    ),
    (
        "Switch.range",
        "the checked fill inside a switch's track, behind its thumb; checked: follows the switch",
        "absolute inset-0.5 rounded-capsule bg-accent opacity-0 checked:opacity-100 transition-opacity duration-200",
    ),
    (
        "Switch.thumb",
        "the thumb that moves along a switch's track",
        "absolute top-0.5 start-0.5 size-5 rounded-capsule bg-knob shadow-raise transition-transform duration-200 ease-out group-active/switch:scale-95 checked:translate-x-5 rtl:checked:-translate-x-5 checked:bg-accent-fg",
    ),
    (
        "Tab.item",
        "a tab of a tab list",
        "flex-row items-center justify-center gap-2 min-h-control px-3 text-sm font-semibold text-fg-muted transition duration-instant hover:text-fg active:bg-pressed selected:text-fg disabled:text-fg-subtle",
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
        "Dialog.frame",
        "a dialog's panel, over Modal.scrim (Modal.frame is how it pops in)",
        "@Layout.pane flex-col gap-3 w-pane-sm max-w-full max-h-full overflow-hidden m-auto p-xl rounded-panel bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular text-fg shadow-overlay inset-ring-hairline inset-ring-border",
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
        "@Layout.pane flex-col gap-md w-full max-w-pane-lg max-h-full mx-auto mt-auto px-safe-gutter pt-sm pb-safe-gutter overflow-hidden rounded-t-sheet bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular text-fg shadow-overlay inset-ring-hairline inset-ring-border transition ease-out duration-base starting:translate-y-12 starting:opacity-0 exit:translate-y-12 exit:opacity-0 exit:duration-fast exit:ease-exit",
    ),
    (
        "Sheet.grabber",
        "the handle at the top of a sheet",
        "self-center w-10 h-1.5 my-xs rounded-capsule bg-current",
    ),
    (
        "Scrollbar.track",
        "a scroll view's own bar over its edge; its thumb hides while nothing runs over",
        "absolute z-10 top-1 bottom-1 end-0.5 w-2.5 flex-col items-center pointer-coarse:w-1.5",
    ),
    (
        "Scrollbar.thumb",
        "the thumb of a scroll view's bar: as long as the share shown, dragged to scroll",
        "w-1 rounded-capsule bg-fg-subtle opacity-muted transition duration-instant hover:scale-x-150 hover:opacity-90 active:scale-x-150 active:opacity-100",
    ),
    (
        "Popover.frame",
        "a popover's panel by its trigger",
        "@Layout.pane flex-col gap-2 w-pane-xs overflow-hidden p-3 rounded-card bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin text-fg shadow-float inset-ring-hairline inset-ring-border transition duration-instant ease-out starting:opacity-0 starting:scale-95 exit:opacity-0",
    ),
    (
        "Menu.frame",
        "a menu's popup by its trigger, around its items",
        "@Layout.pane flex-col w-pane-xs overflow-hidden p-1 rounded-card bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin text-fg shadow-float inset-ring-hairline inset-ring-border transition duration-instant ease-out starting:opacity-0 starting:scale-95 exit:opacity-0 exit:duration-90",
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
        "Command.frame",
        "a command palette's panel, around its search field and its list",
        "@Layout.pane flex-col gap-2 w-full max-w-pane-sm max-h-full overflow-hidden p-2 rounded-card bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin text-fg shadow-float inset-ring-hairline inset-ring-border",
    ),
    (
        "Command.item",
        "an item of a command palette; data-highlighted: is the one Enter chooses",
        "flex-row items-center gap-2.5 min-h-control px-3 rounded-control text-sm font-semibold text-fg transition duration-90 data-highlighted:bg-hover active:bg-pressed disabled:text-fg-subtle",
    ),
    (
        "Command.label",
        "a group's heading in a command palette",
        "px-3 pt-2 pb-1 text-xs font-bold uppercase tracking-label text-fg-muted",
    ),
    (
        "Command.empty",
        "what a command palette says when nothing matches",
        "px-3 py-4 text-sm text-fg-muted text-center",
    ),
    (
        "Tooltip.frame",
        "a tooltip's bubble",
        "max-w-64 px-2.5 py-1.5 rounded-control bg-fg text-fg-inverse text-xs font-semibold shadow-float",
    ),
    (
        "Toast.stack",
        "the column toasts stack in",
        "absolute inset-0 @Layout.pane flex-col p-safe-gutter pointer-events-none",
    ),
    (
        "Select.trigger",
        "a select's button, showing its value",
        "flex-row items-center justify-between gap-2 min-h-control px-3 rounded-field bg-well inset-ring-hairline inset-ring-well-rim text-fg transition duration-instant hover:inset-ring-rim-strong active:bg-pressed aria-expanded:inset-ring-accent aria-invalid:inset-ring-regular aria-invalid:inset-ring-danger disabled:text-fg-subtle disabled:opacity-50",
    ),
    (
        "Select.list",
        "a select's open list of options",
        "flex-col p-1 rounded-card bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin text-fg shadow-float inset-ring-hairline inset-ring-border transition duration-instant ease-out starting:opacity-0 starting:-translate-y-1 exit:opacity-0",
    ),
    (
        "Select.option",
        "an option of a select's list",
        "flex-row items-center gap-2 min-h-control px-3 rounded-control text-fg hover:bg-hover active:bg-pressed selected:bg-layer-4 selected:font-semibold disabled:text-fg-subtle",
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
        "Progress.track",
        "a progress bar's track; its indicator is Progress.fill",
        "w-full h-2 overflow-hidden rounded-capsule bg-track shadow-sunk",
    ),
    (
        "Progress.fill",
        "a progress bar's indicator: how much is done, drawn inside Progress.track (its easing is Bar.fill)",
        "rounded-capsule bg-accent inset-shadow-lit",
    ),
    (
        "Progress.indeterminate",
        "a progress bar's indicator while its extent is unknown",
        "w-1/3 animate-pulse",
    ),
    (
        "Panel.frame",
        "a window or panel's frame (the first glass layer) and the room inside it, which a pack measures from its art's rim: what stands on it takes no pad of its own",
        "p-panel rounded-panel bg-linear-to-b from-glass-hi to-glass-lo backdrop-blur-regular text-fg shadow-panel inset-ring-hairline inset-ring-border",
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
        "StrategyMinimap.viewport",
        "the camera rectangle's paired opaque edges, readable over light and dark map content without filling the map",
        "rounded-control ring-regular ring-fg inset-ring-regular inset-ring-fg-inverse",
    ),
    (
        "StrategyMinimap.marker",
        "unit and resource markers' paired opaque halo outside their coloured fill, separating them from light and dark map details",
        "ring-hairline ring-fg-inverse outline-hairline outline-fg outline-offset-1",
    ),
    (
        "NodeGraph.caption",
        "readable node captions, including locked nodes, on their own opaque well",
        "bg-well text-fg rounded-control px-1 py-0.5",
    ),
    (
        "FlowChart.heading",
        "the chart heading in the screen ground's ink, not accent hover ink",
        "text-fg",
    ),
    (
        "Flow.hotspot",
        "a choice hotspot over interactive film footage",
        "ring-regular ring-gold bg-material-thin hover:bg-material-regular disabled:opacity-dim disabled:ring-rim",
    ),
    (
        "Flow.hotspot.inspect",
        "a non-cutting inspect hotspot over interactive film footage",
        "ring-regular ring-accent bg-material-thin hover:bg-material-regular",
    ),
    (
        "Flow.hotspot.inspected",
        "an already-inspected hotspot over interactive film footage",
        "ring-regular ring-fg-muted bg-material-thin opacity-dim hover:bg-material-regular",
    ),
    (
        "Flow.timing-track",
        "the timing QTE bar track in interactive film choices",
        "rounded-capsule bg-material-regular",
    ),
    (
        "Flow.timing-zone",
        "the target hit zone inside a timing QTE bar",
        "bg-gold",
    ),
    (
        "Flow.timing-cursor",
        "the moving cursor inside a timing QTE bar",
        "bg-fg",
    ),
    (
        "Title.wordmark",
        "a game's name set in type where it has no logo (a title or main menu's wordmark): the pack's display face, size and treatment",
        "font-display text-display-3xl leading-none font-bold tracking-tight text-fg text-shadow-soft text-shadow-bg",
    ),
    (
        "Screen.veil",
        "the shade over the game or the key art behind a full-screen built-in's words, under each of its variants (full, side, foot): what every shade shares; a fill here lies under the side and foot gradients too",
        "",
    ),
    (
        "Screen.veil.full",
        "the even shade over the whole picture (a pause menu over the running game): how much of it shows through",
        "bg-scrim",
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
        "Hint.bar",
        "the footer of input hints a full-screen built-in shows (A Select · B Back): its type and spacing, on the well a tag stands in, so the words read over any picture",
        "flex-row flex-wrap items-center gap-x-5 gap-y-1 w-fit max-w-full px-3.5 py-1 rounded-capsule bg-well text-base font-semibold text-fg",
    ),
    (
        "Hint.item",
        "one input hint in the footer: the binding's glyph and its words",
        "flex-row items-center gap-x-2",
    ),
    (
        "Card.rarity",
        "a card's frame by the rarity of what it shows (RpgItemCard): common's, over Panel.frame",
        "",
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
        "an epic card's frame: a rim and a glow in the rarity's colour",
        "inset-ring-2 inset-ring-epic shadow-glow shadow-epic/70",
    ),
    (
        "Card.rarity.legendary",
        "a legendary card's frame: a rim and a glow in the rarity's colour",
        "inset-ring-2 inset-ring-legendary shadow-glow shadow-legendary/70",
    ),
    (
        "Card.rarity.mythic",
        "a mythic card's frame: a rim and a glow in the rarity's colour",
        "inset-ring-2 inset-ring-mythic shadow-glow shadow-mythic/70",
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
        "Plate.frame",
        "a plate over the scene or inside a panel (the second glass layer), including the room inside its art",
        "px-plate-x py-plate-y rounded-card bg-linear-to-b from-plate-hi to-plate-lo backdrop-blur-thin text-fg shadow-plate inset-ring-hairline inset-ring-border",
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
        "Slot.frame",
        "an ability or item slot",
        "rounded-card bg-well text-fg shadow-sunk inset-ring-hairline inset-ring-border",
    ),
    (
        "Slot.frame.ultimate",
        "an ultimate's slot under its charge ring; a pack whose slot is drawn drops the art here",
        "",
    ),
    (
        "Slot.face",
        "the ground a slot's icon sits on, inside its frame; a pack whose drawn slot is that ground clears it",
        "bg-tile",
    ),
    (
        "Slot.face.ultimate",
        "an ultimate's face inside its charge ring",
        "",
    ),
    (
        "Slot.face.ready",
        "a ready slot's face: lit",
        "bg-linear-to-b from-hud-accent-hi to-hud-accent",
    ),
    (
        "Slot.glyph",
        "the ground under a slot's glyph when it has no picture",
        "bg-linear-to-b from-raised-lo to-surface",
    ),
    (
        "Ability.box",
        "an ability's side on a HUD's ability bar (combat HUD design §4.1)",
        "size-ability",
    ),
    (
        "Ability.box.ultimate",
        "an ultimate's side",
        "size-ultimate",
    ),
    (
        "Ability.frame",
        "an ability's slot: its shape and rim",
        "rounded-card bg-linear-to-b from-rim-strong via-rim to-rim-soft transition duration-control",
    ),
    (
        "Ability.frame.ultimate",
        "an ultimate's slot, in place of Ability.frame: its rim is the charge ring",
        "rounded-full transition duration-control",
    ),
    (
        "Ability.frame.ready",
        "a slot ready to use: lit, and breathing while it waits",
        "from-hud-accent-hi to-hud-accent shadow-glow animate-breathe",
    ),
    (
        "Ability.frame.disabled",
        "a slot that cannot be used now: its art greyed (its figures keep their ink)",
        "grayscale",
    ),
    (
        "Ability.face",
        "the ground an ability's art sits on, inside its rim",
        "inset-0.5 rounded-block overflow-hidden bg-plate-hi",
    ),
    (
        "Ability.face.ultimate",
        "an ultimate's face: its inset is the charge ring's width",
        "inset-1/8 rounded-full",
    ),
    (
        "Ability.ring",
        "the track an ultimate's charge fills round",
        "nine-disc bg-track rounded-full",
    ),
    (
        "Ability.ring.ready",
        "an ultimate fully charged: its ring lit, and breathing while it waits",
        "shadow-glow animate-breathe",
    ),
    (
        "Ability.ring.fill",
        "the charge filling round an ultimate, clockwise from the top",
        "nine-disc bg-hud-accent",
    ),
    (
        "Ability.sweep",
        "the dark sweep over an ability's art while it cools down",
        "nine-tile bg-scrim opacity-sweep",
    ),
    (
        "Ability.sweep.ultimate",
        "an ultimate's cooldown sweep, on its round face",
        "nine-disc",
    ),
    (
        "Ability.count",
        "the seconds left over a cooldown's sweep",
        "text-title leading-none font-bold tabular-nums text-fg text-shadow-tag text-stroke-3 text-stroke-bg phone:text-base",
    ),
    (
        "Ability.chip.ult",
        "an ultimate's charge in figures while it charges (42%): its type and place",
        "text-caption leading-none font-bold tabular-nums text-fg bg-raised-pressed inset-ring-hairline inset-ring-border px-1.5 py-0.5 rounded-capsule",
    ),
    (
        "Ability.chip.ready",
        "the word an ultimate shows when it is full (Ready): its type, ground and place",
        "text-caption leading-none font-bold uppercase tracking-label text-hud-accent-fg bg-hud-accent px-1.5 py-0.5 rounded-capsule",
    ),
    (
        "Ability.chip.key",
        "the key cap under an ability",
        "py-0 px-1 text-xs leading-normal font-bold text-center text-key-fg bg-linear-to-b from-key-hi to-key-lo rounded-control shadow-key",
    ),
    (
        "Ability.icon",
        "an ability's glyph on its face",
        "size-1/2 text-fg text-shadow-tag",
    ),
    (
        "Ability.icon.disabled",
        "the glyph of a slot that cannot be used, locked or out of reach",
        "opacity-dim",
    ),
    (
        "Ability.icon.cooling",
        "an ability's icon while its cooldown's count stands over it",
        "opacity-faint",
    ),
    (
        "Ability.tint",
        "the wash over an ability's art when it costs more than the player has or its target is out of range",
        "bg-linear-to-t from-danger to-transparent",
    ),
    (
        "Ability.slash",
        "the bar struck across a slot that cannot be used now",
        "w-11/10 h-1.25 bg-danger rounded-capsule -rotate-45",
    ),
    (
        "Ability.pip",
        "one rank of an ability under it, unlearnt",
        "w-2 h-1 rounded-capsule bg-track",
    ),
    ("Ability.pip.on", "a rank learnt", "bg-gold"),
    (
        "Ability.chip.cost",
        "an ability's cost at its foot while it is ready",
        "text-caption tabular-nums bg-surface-raised inset-ring-hairline inset-ring-border text-mana text-shadow-tag px-2 rounded-capsule",
    ),
    (
        "Ability.chip.short",
        "a cost the player cannot pay",
        "text-danger",
    ),
    (
        "Ability.chip.count",
        "how many of a quick item are left, at the slot's foot",
        "tabular-nums text-fg text-shadow-tag text-reading",
    ),
    (
        "Bar.frame",
        "a HUD bar's well: its height, track and rim (HudBar, a boss's health, StatBar)",
        "h-meter overflow-hidden rounded-capsule bg-track shadow-plate ring ring-border",
    ),
    (
        "Bar.frame.thick",
        "a bar thick enough to hold its figure (a boss's health, StatBar)",
        "h-meter-thick data-compact:h-meter",
    ),
    (
        "Bar.frame.low",
        "a bar the game called low or critical: its rim lit in danger, pulsing",
        "shadow-glow shadow-critical ring-critical animate-pulse",
    ),
    (
        "Bar.tone",
        "a bar's fill colour: health, unless a kind names another",
        "bg-linear-to-b from-sheen to-transparent to-42% bg-health shadow-glow shadow-health",
    ),
    ("Bar.tone.mana", "a mana bar's fill", "bg-mana shadow-mana"),
    (
        "Bar.tone.stamina",
        "a stamina bar's fill",
        "bg-gold shadow-gold",
    ),
    (
        "Bar.tone.shield",
        "a shield bar's fill",
        "bg-ally shadow-ally",
    ),
    (
        "Bar.tone.xp",
        "an experience bar's fill",
        "bg-linear-to-r from-xp to-xp shadow-xp",
    ),
    (
        "Bar.tone.boss",
        "a boss's health",
        "bg-linear-to-r from-legendary to-legendary shadow-late",
    ),
    (
        "Bar.tone.low",
        "a low bar's fill",
        "bg-critical shadow-critical",
    ),
    (
        "Bar.tone.invulnerable",
        "a fill that takes no damage now (an invulnerable boss)",
        "bg-none bg-fg-subtle shadow-none",
    ),
    (
        "Bar.ghost",
        "what was just lost, behind the fill",
        "bg-gold",
    ),
    (
        "Bar.tick",
        "the notch between a bar's cells",
        "w-0.75 bg-glass",
    ),
    (
        "Bar.value",
        "a bar's figure, over or beside it",
        "text-caption tabular-nums text-fg text-shadow-tag",
    ),
    ("Ring.box", "a progress ring's side", "size-14"),
    (
        "Ring.track",
        "the ground a progress ring fills round",
        "rounded-full bg-glass",
    ),
    (
        "Ring.rest",
        "the share of a progress ring still to fill, a ring of its own so it parts from the middle",
        "nine-ring bg-fg-subtle opacity-muted",
    ),
    (
        "Ring.fill",
        "a progress ring's fill, clockwise from the top",
        "nine-ring bg-accent transition-layout duration-slow ease-out",
    ),
    ("Ring.fill.success", "a ring done well", "bg-success"),
    ("Ring.fill.warn", "a ring in warning", "bg-warn"),
    ("Ring.fill.danger", "a ring in danger", "bg-danger"),
    ("Ring.fill.info", "an informing ring", "bg-info"),
    (
        "Ring.spin",
        "a ring turning with no known value",
        "rounded-full border-thick border-rim animate-spin",
    ),
    (
        "Ring.label",
        "the percent or words in a ring",
        "text-caption font-bold tabular-nums text-fg bg-raised-pressed px-1 rounded-capsule",
    ),
    ("Orb.box", "a resource orb's side", "size-28"),
    (
        "Orb.rim",
        "the orb's outer rim",
        "rounded-full bg-rim-strong shadow-plate ring ring-key-fg",
    ),
    (
        "Orb.well",
        "the glass the liquid fills",
        "inset-2.25 rounded-full overflow-hidden bg-boon-fg inset-shadow-sunk",
    ),
    ("Orb.well.mana", "a mana orb's glass", "bg-raised-pressed"),
    (
        "Orb.fill",
        "the liquid: health",
        "border-t border-t-boon bg-health",
    ),
    (
        "Orb.fill.mana",
        "a mana orb's liquid",
        "border-t-mana bg-mana",
    ),
    (
        "Orb.glass",
        "the highlight riding the liquid's surface",
        "rounded-full bg-sheen",
    ),
    (
        "Orb.value",
        "the orb's figure, on its own ground so it reads on any liquid",
        "text-display-sm font-bold tabular-nums text-fg bg-raised-pressed inset-ring-hairline inset-ring-border px-2 rounded-capsule",
    ),
    (
        "Orb.label",
        "the orb's name under it, on its own ground so it reads over the scene",
        "text-xs font-semibold tracking-label uppercase text-fg bg-raised-pressed px-2 rounded-capsule",
    ),
    ("Radial.box", "a radial meter's side", "size-12"),
    (
        "Radial.track",
        "a radial meter wheel's track",
        "rounded-full border border-rim ring ring-shade-deep bg-track",
    ),
    (
        "Radial.fill",
        "a radial meter wheel's fill",
        "nine-ring bg-success transition-layout duration-fast ease-out",
    ),
    ("Radial.fill.exhausted", "a spent radial meter", "bg-foe"),
    (
        "Radial.sheen",
        "the light over a radial meter wheel",
        "rounded-full bg-linear-to-b from-sheen to-transparent to-42%",
    ),
    (
        "Boss.phase",
        "a phase's mark on a boss's health: dark on any fill, its rim light",
        "bg-shade-deep ring-regular ring-fg",
    ),
    (
        "Boss.status",
        "an invulnerable or defeated boss's word, on its own ground",
        "text-xs font-semibold tracking-label uppercase text-fg bg-raised-pressed px-1.5 rounded-capsule",
    ),
    (
        "Boss.figure",
        "a boss's health in percent",
        "text-base leading-none font-bold tabular-nums text-fg bg-raised-pressed px-1.5 py-0.5 rounded-capsule phone:text-caption",
    ),
    (
        "Damage.number",
        "a damage number rising from a hit",
        "text-lg font-bold tabular-nums text-fg text-shadow-tag animate-float",
    ),
    (
        "Damage.number.crit",
        "a critical hit's number: larger, in gold",
        "text-3xl text-gold",
    ),
    ("Damage.number.heal", "a heal's number", "text-success"),
    (
        "Damage.number.shield",
        "damage the shield took",
        "text-info",
    ),
    ("Damage.number.weak", "a hit on a weakness", "text-warn"),
    (
        "Damage.number.miss",
        "a miss or an immune hit",
        "text-base text-fg-muted",
    ),
    (
        "Hit.ring",
        "the ring the hit direction arcs sit on, round the view's centre",
        "size-48 phone:size-36",
    ),
    (
        "Hit.arc",
        "one hit's direction arc, fading as its hit goes",
        "stroke-foe stroke-arc transition duration-arc exit:opacity-0",
    ),
    (
        "Hit.arc.shield",
        "an arc for a hit the shield took",
        "stroke-ally",
    ),
    ("Hit.arc.critical", "a critical hit's arc", "stroke-arc-lg"),
    (
        "Hit.vignette",
        "the screen's edges flashing as a hit lands (HitFeedback)",
        "inset-shadow-vignette opacity-0 transition-opacity duration-hit ease-out starting:opacity-flash",
    ),
    (
        "Hit.vignette.critical",
        "the edges pulsing while the game says the player is critical",
        "opacity-muted animate-pulse",
    ),
    (
        "Combo.plate",
        "the combo readout's room and rhythm on its plate (Plate.frame): the room a quest tracker takes, so a pack's drawn frame clears its lines",
        "gap-y-1",
    ),
    (
        "Combo.count",
        "the combo count, popping as it rises; muted while the combo idles",
        "text-2xl font-bold tabular-nums text-fg text-shadow-tag group-data-idle/combo:text-fg-muted",
    ),
    (
        "Combo.multiplier",
        "the combo's multiplier; muted while the combo idles",
        "text-lg font-bold tabular-nums text-gold text-shadow-tag group-data-idle/combo:text-fg-muted",
    ),
    (
        "Feed.row",
        "a row of a killfeed over the scene, on the pack's plate (Plate.frame): its gap, its tighter corner and how it comes and goes",
        "gap-x-1.5 rounded-control transition duration-base ease-out starting:opacity-0 starting:translate-x-4 exit:opacity-0",
    ),
    (
        "Feed.row.self",
        "a row the player took part in",
        "inset-shadow-bar inset-shadow-hud-accent",
    ),
    (
        "Feed.name",
        "a name in a feed row",
        "text-sm font-semibold text-shadow-tag",
    ),
    (
        "Feed.weapon",
        "the weapon between a feed row's names; it gives way before the names do",
        "shrink-[4] text-xs font-semibold tracking-label uppercase text-fg-muted text-shadow-tag",
    ),
    (
        "Feed.plate",
        "a pickup feed's room and rhythm on its plate (Plate.frame): the room a quest tracker takes, so a pack's drawn frame clears its lines",
        "gap-y-1",
    ),
    (
        "Celebrate.heading",
        "the heading's optional plate and entrance after the level badge",
        "scheme-dark animate-[zoom_320ms_280ms]",
    ),
    (
        "Celebrate.title",
        "the reward heading, clearing before the crest's exit",
        "scheme-dark text-display-3xl phone:text-display-xl font-display font-bold uppercase leading-flat text-gold-hi text-stroke-2 text-stroke-raised-lo text-shadow-tag animate-[fade-out_100ms_1300ms]",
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
        "scheme-dark text-gold-hi emitter-celebrate-ring",
    ),
    (
        "Celebrate.flash",
        "the brief light at the badge's impact",
        "scheme-dark text-gold-hi emitter-celebrate-flash",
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
        "scheme-dark font-display text-display-4xl phone:text-display-3xl font-bold leading-flat text-gold-hi text-shadow-tag animate-[fade-out_100ms_1300ms]",
    ),
    (
        "Celebrate.crest",
        "the pack's shaped opaque reward artwork behind the protected number",
        "nine-celebrate-crest",
    ),
    (
        "Touch.zone",
        "the floating stick's side of the screen, where a thumb landing brings the stick: its share of the controls' box",
        "w-1/2 h-4/5",
    ),
    (
        "Touch.rest",
        "where the stick's ring rests in its zone until a thumb lands",
        "left-xl bottom-lg phone-portrait:left-md phone-portrait:bottom-xxl",
    ),
    (
        "Touch.ring",
        "a touch stick's ring: its size and art; dim at rest, lit while held (`group-active/stick:`)",
        "size-touch-stick phone-portrait:size-touch-stick-sm rounded-full bg-shade-deep inset-ring-thin inset-ring-fg/40 opacity-quiet transition duration-fast group-active/stick:opacity-100 group-active/stick:inset-ring-fg/80 group-disabled/stick:opacity-faint",
    ),
    (
        "Touch.ring.look",
        "a look stick's ring, shown only while a thumb holds it",
        "opacity-0 group-active/stick:opacity-100",
    ),
    (
        "Touch.dead",
        "the stick's dead zone, a faint circle its knob leaves before it moves",
        "rounded-full inset-ring-hairline inset-ring-fg/25",
    ),
    (
        "Touch.knob",
        "a touch stick's knob, following the thumb inside its ring",
        "size-touch-knob phone-portrait:size-touch-knob-sm rounded-full bg-fg/70 inset-ring-regular inset-ring-fg/40 shadow-float transition duration-fast group-active/stick:bg-fg/95 group-active/stick:scale-lift",
    ),
    (
        "Touch.pad",
        "a touch d-pad's cross, the d-pad zone's box",
        "size-touch-stick phone-portrait:size-touch-stick-sm bg-fg/30 opacity-quiet active:opacity-100 active:scale-press disabled:opacity-faint",
    ),
    (
        "Touch.look",
        "the look pad, the camera drag over the controls' other side",
        "w-1/2 h-full",
    ),
    (
        "Touch.cluster",
        "the action cluster's corner: how far the main button stands from it",
        "right-0 bottom-0 pr-xl pb-lg phone-portrait:pr-md phone-portrait:pb-xxl",
    ),
    (
        "Touch.cluster.left-handed",
        "the action cluster in a left-handed layout",
        "right-auto left-0 pr-0 pl-xl phone-portrait:pl-md",
    ),
    (
        "Touch.hub",
        "the main button's seat, the centre the skills ring round",
        "size-touch-primary phone-portrait:size-touch-primary-sm",
    ),
    (
        "Touch.arc",
        "where the skills sit round the main button: `orbit-[from,step]`, degrees from the right counter-clockwise, and its gap past the main button",
        "orbit-[180,-40] gap-touch-arc phone-portrait:gap-touch-arc-sm",
    ),
    (
        "Touch.arc.left-handed",
        "the skills' arc mirrored",
        "orbit-[0,40]",
    ),
    (
        "Touch.arc-quick",
        "where the quick moves (jump, dodge, sprint) sit: an outer arc past the skills",
        "orbit-[160,-42] gap-touch-arc-quick phone-portrait:gap-touch-arc-quick-sm",
    ),
    (
        "Touch.arc-quick.left-handed",
        "the quick moves' arc mirrored",
        "orbit-[20,42]",
    ),
    (
        "Touch.arc-cancel",
        "where the cancel target sits while a skill aims, above the cluster",
        "orbit-[90,0] gap-touch-arc-cancel phone-portrait:gap-touch-arc-cancel-sm",
    ),
    (
        "Touch.button",
        "a skill button's box",
        "size-touch-skill phone-portrait:size-touch-skill-sm rounded-full",
    ),
    (
        "Touch.button.primary",
        "the main action's box (attack, fire): its seat's, the hub's",
        "size-full phone-portrait:size-full",
    ),
    (
        "Touch.button.quick",
        "a quick move's box (jump, dodge, sprint)",
        "size-touch-quick phone-portrait:size-touch-quick-sm",
    ),
    (
        "Touch.face",
        "a touch button's face: its press (`group-active/disc:`), and faded while off",
        "absolute inset-0 rounded-full transition duration-fast group-active/disc:scale-press group-disabled/disc:opacity-dim",
    ),
    (
        "Touch.art",
        "a touch button's art: translucent at rest, lit under the thumb",
        "bg-shade-deep inset-ring-thin inset-ring-fg/45 shadow-float group-active/disc:bg-scrim group-active/disc:inset-ring-fg/90",
    ),
    (
        "Touch.art.primary",
        "the main action's art: the HUD accent",
        "bg-hud-accent/20 inset-ring-regular inset-ring-hud-accent-hi/70 group-active/disc:bg-hud-accent/45 group-active/disc:inset-ring-hud-accent-hi",
    ),
    (
        "Touch.icon",
        "a touch button's glyph",
        "size-1/2 text-fg text-shadow-tag opacity-quiet group-active/disc:opacity-100",
    ),
    (
        "Touch.icon.cooling",
        "the glyph under a cooldown",
        "opacity-faint",
    ),
    (
        "Touch.sweep",
        "a cooldown's dark share, swept round the face",
        "nine-disc bg-scrim opacity-sweep",
    ),
    (
        "Touch.count",
        "a cooldown's seconds over the face",
        "text-title leading-none font-bold tabular-nums text-fg text-shadow-tag text-stroke-3 text-stroke-bg compact:text-base",
    ),
    (
        "Touch.charges",
        "a button's ready charges, a corner badge",
        "py-0 px-1.25 text-xs font-bold tabular-nums text-fg rounded-control bg-layer-3 inset-ring-hairline inset-ring-border",
    ),
    (
        "Touch.charge",
        "an ultimate's energy, filling round its rim clockwise from the top",
        "nine-ring bg-gold",
    ),
    (
        "Touch.charge.track",
        "the energy ring's empty track",
        "nine-ring bg-fg/20",
    ),
    (
        "Touch.charge.ready",
        "an ultimate whose energy is full: lit and breathing",
        "shadow-glow shadow-gold animate-breathe rounded-full",
    ),
    (
        "Touch.aim",
        "a skill's aim ring round it while its drag aims (`group-data-aiming/disc:`); danger over the cancel target (`group-data-cancel/disc:`)",
        "size-touch-aim phone-portrait:size-touch-aim-sm rounded-full bg-hud-accent/10 inset-ring-thin inset-ring-hud-accent-hi/60 opacity-0 transition-opacity duration-fast group-data-aiming/disc:opacity-100 group-data-cancel/disc:bg-danger/10 group-data-cancel/disc:inset-ring-danger/70",
    ),
    (
        "Touch.aim-knob",
        "the aim's knob, at the thumb inside the aim ring",
        "size-touch-knob-sm rounded-full bg-hud-accent-hi/85 shadow-glow-sm group-data-cancel/disc:bg-danger",
    ),
    (
        "Touch.cancel",
        "the cancel target: shown while a skill aims (`group-data-aiming/cancel:`), lit when the thumb is over it (`group-data-cancel/cancel:`)",
        "size-touch-cancel rounded-full bg-shade-deep inset-ring-thin inset-ring-danger/60 text-danger opacity-0 transition duration-fast group-data-aiming/cancel:opacity-100 group-data-cancel/cancel:bg-danger group-data-cancel/cancel:text-danger-fg group-data-cancel/cancel:scale-lift",
    ),
    (
        "Pips.units",
        "a pips row's units: the gap between them",
        "gap-0.5",
    ),
    (
        "Pips.pip",
        "one pip's box and its empty socket's ink",
        "size-6 text-fg-subtle",
    ),
    (
        "Pips.fill",
        "a pip's filled part: its ink, a life's red unless a tone names another",
        "text-danger transition-layout duration-base",
    ),
    ("Pips.fill.success", "a success-toned pip", "text-success"),
    ("Pips.fill.warn", "a warn-toned pip", "text-warn"),
    ("Pips.fill.info", "an info-toned pip", "text-info"),
    ("Pips.fill.primary", "a primary-toned pip", "text-accent"),
    (
        "Pips.label",
        "a pips row's name",
        "text-caption text-fg-muted",
    ),
    (
        "Counter.value",
        "a counter's number: tabular so a count does not jitter",
        "tabular-nums",
    ),
    (
        "Hero.frame",
        "a hero action's large button (End turn, Ultimate): its face, edge and the lift it stands on",
        "min-h-12 w-full max-w-50 py-3 px-4 gap-x-3 rounded-card bg-linear-to-b from-sheen to-transparent to-48% bg-accent text-accent-fg shadow-key inset-ring-hairline inset-ring-lit transition duration-fast hover:-translate-y-px active:translate-y-0.5 disabled:translate-y-0 disabled:opacity-dim",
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
        "Hold.button",
        "room for a hold-to-confirm label and track, including while a pack's single-line button presses its label down",
        "py-3 active:py-3",
    ),
    (
        "Hold.track",
        "a hold-to-confirm track inside the painted face, below the label",
        "w-full h-3 shrink-0 rounded-capsule bg-track ring-regular ring-accent-fg overflow-hidden pointer-events-none",
    ),
    (
        "Hold.fill",
        "the pack's accent filling a hold-to-confirm track",
        "h-full rounded-capsule bg-accent",
    ),
    (
        "Qte.key",
        "the input cap and countdown's shared stadium, growing with its key label",
        "relative shrink-0 min-w-10 h-10 px-3 items-center justify-center rounded-full bg-key-lo text-key-fg shadow-key",
    ),
    (
        "Qte.key.urgent",
        "an active countdown the game marks urgent, with paired warning ground and ink",
        "bg-warn text-warn-fg",
    ),
    (
        "Qte.key.success",
        "a resolved successful input cap, without a live countdown",
        "bg-success text-success-fg",
    ),
    (
        "Qte.key.failure",
        "a failed input cap, without a live countdown",
        "bg-danger text-danger-fg",
    ),
    (
        "Qte.key.expired",
        "an expired input cap, with a danger outline instead of a filled face or live countdown",
        "bg-none bg-transparent text-danger border-regular border-danger shadow-none",
    ),
    (
        "Qte.key.waiting",
        "an input awaiting the game's result, without a live countdown",
        "bg-info text-info-fg",
    ),
    (
        "Qte.key.disabled",
        "an unavailable input cap, without a live countdown",
        "bg-fill text-fg-muted shadow-none",
    ),
    (
        "Qte.key-track",
        "the countdown's empty stroke around the input cap",
        "absolute inset-0 nine-capsule-ring bg-current opacity-veil pointer-events-none",
    ),
    (
        "Qte.key-fill",
        "the remaining countdown stroke following the input cap's outline",
        "absolute inset-0 nine-capsule-ring bg-current transition-layout duration-fast ease-out pointer-events-none",
    ),
    (
        "Ability.chip.charges",
        "the charges or items an ability holds, on a tag at its corner",
        "py-0 px-1.25 text-xs font-bold tabular-nums text-fg rounded-control bg-layer-3 inset-ring-hairline inset-ring-border",
    ),
    (
        "Chip.frame",
        "a tag, badge or chip, and the room inside it: what stands on it takes no pad of its own",
        "px-1.5 rounded-control bg-layer-3 text-fg inset-ring-hairline inset-ring-border",
    ),
    (
        "Chip.frame.tight",
        "a count badge on a corner of a tile: a closer room inside the same chip",
        "px-0.5",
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
        "Badge.frame.accent",
        "an accent badge",
        "bg-accent text-accent-fg inset-ring-0",
    ),
    (
        "Badge.frame.success",
        "a success badge",
        "bg-success text-success-fg inset-ring-0",
    ),
    (
        "Badge.frame.warn",
        "a warning badge",
        "bg-warn text-warn-fg inset-ring-0",
    ),
    (
        "Badge.frame.danger",
        "a danger badge (unread, alert)",
        "bg-danger text-danger-fg inset-ring-0",
    ),
    (
        "Badge.frame.info",
        "an informational badge",
        "bg-info text-info-fg inset-ring-0",
    ),
    (
        "Badge.frame.gold",
        "a gold badge (a sale, a premium)",
        "bg-gold text-gold-fg inset-ring-0",
    ),
    (
        "Badge.dot",
        "a badge that is only a dot",
        "size-2.5 rounded-capsule bg-fg-muted ring-regular ring-bg",
    ),
    ("Badge.dot.accent", "an accent dot", "bg-accent"),
    ("Badge.dot.success", "a success dot", "bg-success"),
    ("Badge.dot.warn", "a warning dot", "bg-warn"),
    ("Badge.dot.danger", "a danger dot", "bg-danger"),
    ("Badge.dot.info", "an informational dot", "bg-info"),
    ("Badge.dot.gold", "a gold dot", "bg-gold"),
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
        "CastBar.frame",
        "a cast or channel bar's layout and room on its plate (Plate.frame)",
        "flex-col gap-1",
    ),
    (
        "CastBar.track",
        "a cast bar's track",
        "relative h-2 rounded-capsule overflow-hidden bg-track shadow-sunk",
    ),
    (
        "CastBar.fill",
        "a cast bar's fill; data-locked: an uninterruptible cast, data-interrupted: a cast broken off",
        "absolute inset-y-0 left-0 rounded-capsule bg-linear-to-r from-hud-accent to-hud-accent-hi transition-[width] duration-instant data-locked:from-fg-muted data-locked:to-fg data-interrupted:from-danger data-interrupted:to-danger",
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
        "Hud.touch-band",
        "the room a HUD keeps under its bottom zones for the touch controls (`touchClearance: stack` or `inset`)",
        "shrink-0 w-full pointer-coarse:h-touch-clearance",
    ),
    (
        "Hud.stage",
        "Rule-padded HudStage content inside the safe/ultrawide HUD band; stageClass is appended here",
        "",
    ),
    (
        "Hud.zone",
        "one edge or corner docking container inside a HudStage",
        "",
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
        "Screen.body",
        "Measured arrangement row/column between ScreenStage header and footer",
        "",
    ),
    (
        "Hud.frame",
        "Full-viewport HudStage overlay outside safe-band padding",
        "",
    ),
    (
        "Hud.body",
        "Bounded HudStage docking body above stacked touch controls",
        "",
    ),
    (
        "Hud.band",
        "Top, middle or bottom in-flow row of HudStage zones",
        "",
    ),
    (
        "Hud.dock",
        "One HudDock wrapper; owns rule-driven gap, scale, opacity and hidden state",
        "",
    ),
    (
        "Results.grade",
        "The canonical results grade badge; shared by full-screen and embedded results",
        "min-w-art min-h-art px-sm rounded-card bg-plate-hi text-gold",
    ),
    (
        "Results.metric",
        "One result metric, including score, race-player summary and combo; the pack owns its padding",
        "min-h-row rounded-card bg-plate-hi text-fg p-md",
    ),
    (
        "Results.row",
        "A classification or judgement row in the single canonical result board; the pack owns its padding",
        "min-h-row p-sm rounded-card bg-layer-2 text-fg data-player:bg-hud-accent data-player:text-hud-accent-fg data-dnf:text-fg-muted data-dsq:text-fg-muted data-judgement-perfect:text-gold data-judgement-great:text-hud-accent-ink data-judgement-good:text-boon-ink data-judgement-bad:text-warn data-judgement-miss:opacity-quiet",
    ),
    (
        "Results.actions",
        "Spacing of the pinned results action row; controls remain Button primitives",
        "gap-sm",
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
    (
        "CreatorTools.workspace",
        "CreatorTools.workspace",
        "@Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,2fr)_minmax(0,1fr)] grid-rows-[minmax(0,1fr)_minmax(0,1fr)] gap-md phone-portrait:flex phone-portrait:flex-col phone-landscape:flex phone-landscape:flex-col",
    ),
    (
        "Bar.recoverable",
        "Bar.recoverable",
        "bg-fg-muted opacity-muted",
    ),
    ("Bar.heal", "Bar.heal", "bg-success opacity-soft"),
    ("Bar.shield", "Bar.shield", "h-17/50 bg-info"),
    ("Bar.tone.warn", "Bar.tone.warn", "bg-warn shadow-warn"),
    (
        "Bar.tone.objective",
        "Bar.tone.objective",
        "bg-gold shadow-gold",
    ),
    ("StatBar.frame", "StatBar.frame", ""),
    ("StatBar.body", "StatBar.body", ""),
    (
        "StatBar.label",
        "StatBar.label",
        "whitespace-nowrap text-shadow-tag",
    ),
    (
        "StatBar.value",
        "StatBar.value",
        "text-shadow-tag @max-sm/stat-bar:text-caption group-data-compact/stat:text-caption group-data-critical/stat:text-danger",
    ),
    ("Vitals.frame", "Vitals.frame", "w-hud-vitals max-w-full"),
    ("Vitals.frame.rpg", "Vitals.frame.rpg", ""),
    ("Vitals.frame.shooter", "Vitals.frame.shooter", ""),
    (
        "Vitals.portrait",
        "Vitals.portrait",
        "shadow-sunk inset-ring-hairline inset-ring-border",
    ),
    (
        "Vitals.portrait.rpg",
        "Vitals.portrait.rpg",
        "rounded-capsule",
    ),
    (
        "Vitals.portrait.shooter",
        "Vitals.portrait.shooter",
        "rounded-panel",
    ),
    ("Vitals.face", "Vitals.face", ""),
    ("Vitals.face.rpg", "Vitals.face.rpg", "rounded-capsule"),
    (
        "Vitals.face.shooter",
        "Vitals.face.shooter",
        "rounded-panel",
    ),
    (
        "Vitals.bar",
        "Vitals.bar",
        "@max-sm/vitals:h-meter group-data-compact/vitals:h-meter",
    ),
    ("Vitals.bar.rpg", "Vitals.bar.rpg", ""),
    ("Vitals.bar.shooter", "Vitals.bar.shooter", "-skew-x-22"),
    ("Vitals.name", "Vitals.name", "text-shadow-tag"),
    (
        "Vitals.figure",
        "Vitals.figure",
        "@max-sm/vitals:text-base group-data-compact/vitals:text-base",
    ),
    (
        "Objectives.frame",
        "Objectives.frame",
        "w-hud-objectives max-w-full",
    ),
    ("Objectives.frame.quest", "Objectives.frame.quest", ""),
    ("Objectives.frame.shooter", "Objectives.frame.shooter", ""),
    ("Objectives.frame.progress", "Objectives.frame.progress", ""),
    ("Objectives.row", "Objectives.row", ""),
    (
        "Objectives.marker",
        "Objectives.marker",
        "size-objective-marker mx-0.5 inset-ring-regular inset-ring-gold group-data-current/objective:bg-gold group-data-done/objective:bg-gold",
    ),
    ("Objectives.text", "Objectives.text", "text-shadow-tag"),
    ("Objectives.progress", "Objectives.progress", "ms-5 w-auto"),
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
        "Notification.frame.toast",
        "@Plate.frame.flush max-w-96 min-h-control px-4 py-2 pointer-events-auto starting:-translate-y-4",
    ),
    (
        "Notification.frame.notice",
        "Notification.frame.notice",
        "@Plate.frame.flush max-w-90 ps-4 pe-1 py-2 pointer-events-auto",
    ),
    (
        "Notification.frame.compact",
        "Notification.frame.compact",
        "@Plate.frame.flush w-auto max-w-full ps-4 pe-3 py-2 min-h-control pointer-events-auto ease-exit data-leaving:translate-x-8 rtl:data-leaving:-translate-x-8 data-leaving:opacity-0",
    ),
    (
        "Notification.frame.banner",
        "Notification.frame.banner",
        "@Plate.frame pointer-events-none starting:-translate-y-3 data-leaving:opacity-0 data-leaving:-translate-y-3",
    ),
    (
        "Notification.frame.announcement",
        "Notification.frame.announcement",
        "@Plate.frame flex-col max-w-140 gap-1 items-center text-center pointer-events-none duration-slow starting:scale-enter",
    ),
    (
        "Notification.border",
        "Notification.border",
        "inset-ring-border",
    ),
    (
        "Notification.border.success",
        "Notification.border.success",
        "inset-ring-success",
    ),
    (
        "Notification.border.danger",
        "Notification.border.danger",
        "inset-ring-danger",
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
        "Notification.rail",
        "Notification.rail",
        "absolute start-0 inset-y-0 w-1 bg-info",
    ),
    (
        "Notification.rail.success",
        "Notification.rail.success",
        "bg-success",
    ),
    (
        "Notification.rail.warn",
        "Notification.rail.warn",
        "bg-warn",
    ),
    (
        "Notification.rail.danger",
        "Notification.rail.danger",
        "bg-danger",
    ),
    (
        "Notification.socket",
        "Notification.socket",
        "@Layout.content flex-row items-center justify-center",
    ),
    (
        "Notification.socket.notice",
        "Notification.socket.notice",
        "size-12 rounded-card overflow-hidden bg-tile inset-ring-regular inset-ring-current",
    ),
    (
        "Notification.socket.banner",
        "Notification.socket.banner",
        "size-10 rounded-control bg-raised-lo",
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
        "Notification.image",
        "Notification.image",
        "size-10 rounded-control",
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
        "Notification.kicker",
        "@Layout.text text-xs font-semibold uppercase tracking-label truncate",
    ),
    (
        "Notification.title",
        "Notification.title",
        "@Layout.text font-semibold truncate",
    ),
    (
        "Notification.title.notice",
        "Notification.title.notice",
        "text-caption font-bold tracking-label uppercase whitespace-normal",
    ),
    (
        "Notification.title.compact",
        "Notification.title.compact",
        "whitespace-normal",
    ),
    (
        "Notification.title.announcement",
        "Notification.title.announcement",
        "font-display text-7xl @max-reflow/notification:text-display-md font-bold leading-tight text-stroke-3 text-stroke-bg text-shadow-lift text-shadow-bg text-balance whitespace-normal text-center",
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
        "truncate",
    ),
    (
        "Notification.description.announcement",
        "Notification.description.announcement",
        "text-reading font-semibold tracking-label uppercase text-gold text-balance text-center text-stroke-3 text-stroke-bg text-shadow-lift text-shadow-bg",
    ),
    (
        "Notification.rule",
        "Notification.rule",
        "w-32 h-0.75 rounded-capsule bg-linear-to-r from-transparent via-gold to-transparent",
    ),
    (
        "Notification.dismiss",
        "Notification.dismiss",
        "@Layout.content focus-visible:@Focus.ring self-start flex-row items-center justify-center size-control-sm rounded-control text-fg-muted hover:bg-hover hover:text-fg active:bg-pressed",
    ),
    (
        "Notification.press",
        "Notification.press",
        "absolute inset-0 min-h-0 p-0 rounded-card",
    ),
    (
        "Map.root",
        "Optional common root customization; TS owns named preferred width, bounded text and intrinsic content policy. No padding required.",
        "",
    ),
    (
        "Map.frame",
        "Optional map-only frame; no padding by default (bezel is a separate explicit treatment). Do not pad StrategyMinimap's navigable root: callback bounds must equal the map region.",
        "",
    ),
    (
        "Map.marker",
        "Optional shared glyph customization; retain shape/data flags for ally/own/foe/boss/objective/loot/poi/neutral/base/player/ping/alert/car/arrow/start.",
        "",
    ),
    (
        "Map.north",
        "Optional shared north badge customization.",
        "",
    ),
    (
        "Map.caption",
        "Optional caption ink/type on Plate.frame.tag; no additional padding.",
        "",
    ),
    (
        "Map.hit",
        "Transparent overlay Button, min-h-0 p-0, no idle/hover/active opaque fill or scale (must not obscure the map).",
        "absolute inset-0 min-h-0 p-0 nine-none bg-transparent hover:bg-transparent active:bg-transparent active:scale-100",
    ),
    (
        "Prompt.root",
        "Optional common prompt layout. No padding required.",
        "",
    ),
    (
        "Prompt.body",
        "Optional prompt body ink/type on default Plate.frame; do not supply a second padding.",
        "",
    ),
    (
        "Prompt.hit",
        "Transparent overlay Button, min-h-0 p-0, no idle/hover/active opaque fill or scale (must not obscure the prompt).",
        "absolute inset-0 min-h-0 p-0 nine-none bg-transparent hover:bg-transparent active:bg-transparent active:scale-100",
    ),
];
