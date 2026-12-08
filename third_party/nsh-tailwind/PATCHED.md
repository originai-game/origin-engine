# nsh-tailwind

From NSH (https://github.com/longbridge/nsh), commit
`6fa6368f46e3b204100b37beefce5985886515db`, Apache-2.0 (`LICENSE-APACHE`).
`src/` holds nsh-core's `tailwind/`, `css.rs`, `css_named.rs`, `grid.rs`,
`color.rs`, `effects.rs`, `geometry/`, `transform.rs`, `style.rs`,
`element/tokens.rs` and `animation/ops.rs`: the class resolver and the value
types it writes. The first commit adding this directory has them unchanged;
the changes after it are only these:

- `src/lib.rs` (new): declares the modules at nsh-core's paths and
  re-exports at the crate root what nsh-core's `lib.rs` does for them.
- `src/shim.rs` (new): nsh-core definitions the modules name from outside
  this set, copied unchanged with their source paths: `Spring` (with its
  impls and the `SETTLE`/`CRITICAL` constants), `ResizeMode`,
  `AnimationValue`, `Reactive`, `IntoReactive` and `PointerEvents`.
- `#[derive(PropEnum)]` and its `#[prop(...)]` attributes are removed
  (`effects.rs`, `geometry/shapes.rs`, `style.rs`, `shim.rs`): the derive is
  nsh-macros' JavaScript binding, which nothing here calls.
- `geometry/unit_scan.rs` and `geometry/unit_types.rs` are left out with
  their `mod` lines: NSH's lint over its own source tree (it needs `syn`).
- `style.rs`'s font-family test drops its `CanvasFont` round trip (canvas is
  not part of this set).

- `tailwind/mod.rs` adds Origin Engine's variants, each marked in place:
  `short:` (under 500 tall), the device breakpoint variants (`phone:`,
  `phone-portrait:`, `phone-landscape:`, `tablet:`, `desktop:`, `ultrawide:`),
  container markers and queries (`@container`, `@container/<name>`, `@<size>:`,
  `@max-<size>:`, `@[<len>]:`, named `/name` variants, `deps::CONTAINER`,
  `ClassList::apply_data_responsive`, `containers()`, `width_breakpoints()`,
  `container_breakpoints()`, `uses_ultrawide()`), and the states
  `starting:` and `exit:` (bits `STARTING` and `EXIT`) that the motion
  system sets.
- Motion (`effects.rs`, `tailwind/utilities.rs`, each marked in place):
  `TransitionProps::LAYOUT` and the class `transition-layout`, which adds
  to the group named before or after it and is not in `ALL`; the keyframes
  `Pop`, `Stamp`, `Beat`, `Float` and `Shimmer` with their classes
  `animate-pop` … `animate-shimmer` and their timings in `preset`.

- `style.rs` and `tailwind/utilities.rs` add the `env()` variables
  `hud-inset-top|right|bottom|left` (the HUD's safe area, which og-ui-next
  adds at layout), `Style::env_padding`, `Style::env_margin`, and
  `Style::env_inset`, plus shorthand utilities `{p,px,py,pt,pr,pb,pl,m,mx,my,mt,mr,mb,ml,inset,inset-x,inset-y,top,right,bottom,left}-{safe,hud}[-<step>]`
  and `top|right|bottom|left-[env(...)]`.

- `style.rs` and `tailwind/utilities.rs` add the text outline:
  `TextStyle::stroke_width` and `stroke_color`, the properties
  `webkitTextStrokeWidth` and `webkitTextStrokeColor` (CSS's
  `-webkit-text-stroke-width` and `-color`), and the classes
  `text-stroke-<number>`, `text-stroke-[<length>]` and
  `text-stroke-<color>`.

- `tailwind/mod.rs` adds `ClassList::apply_data`, `apply` with the
  node's `data-*` attributes (the `Data` predicate `apply_with` takes), so
  og-ui-next's tree resolves `data-<name>:` and `group-data-<name>:`.

- `tailwind/utilities.rs`, `style.rs` and `css.rs` (each marked in place):
  `flex-1`, `flex: <number>` and a `flex` shorthand without a basis take
  the basis `0%`, as Tailwind's `flex: 1` and browsers' expansion of the
  shorthand do (it was 0 px, React Native's): against a container of no
  definite size it is the item's content. An explicit unitless `0` basis
  after two factors stays 0 px. `style.rs`'s `flex_shorthand` and
  `flex_and_grid_longhands_override_their_shorthands_in_any_order` expect
  the `0%`.

- `tailwind/utilities.rs` adds `grid-cols-fill-<steps>`, `grid-cols-fit-<steps>`
  and the same for `grid-rows` (`grid_template`, marked in place):
  `repeat(auto-fill | auto-fit, minmax(<steps>, 1fr))` with the length on
  the spacing scale.

- `tailwind/theme.rs` adds `Theme::rem_lengths` (and `tailwind/utilities.rs`
  makes its `rem_lengths` crate-visible): a style prop's value with its
  `rem` lengths in px at the theme's rem, which og-ui-next applies before
  `Style::set`, so a style prop and a bracketed class read the same rem.

- `tailwind/theme.rs` accepts named `space`/`size` lengths, fixed or per
  compact/comfortable/touch/pad density. `tailwind/mod.rs` resolves those
  utilities through the existing length parser with density conditions;
  explicit tree density wins over pointer/viewport auto selection. Insets
  use space names, including the existing safe/HUD environment utilities.

- `style.rs` makes `apply_direction` public: og-ui-next has no NSH core to
  place a style's start and end sides (`ps-*`, `me-*`, `rounded-s-*`), so
  it calls it on each record's style with the page's direction.

- `style.rs` makes `Style::node_props` public, for og-ui-next to read what
  a style sets of a node's own props (`line-clamp-*`, `pointer-events-*`,
  `text-ellipsis`, `select-*`) without NSH's core.

- `css.rs` adds `calc()`, which parses `calc()`, `min()`, `max()` and
  `clamp()` over lengths and percentages with `+ - * /`; `style.rs`'s `Len`
  takes it (`Len::Calc`, a `rune_taffy::calc` handle), so an inline
  `left: calc(50% - 2px)` resolves at layout instead of being rejected.

- `tailwind/utilities.rs` and `tailwind/mod.rs` add CSS `overflow-wrap`
  (each marked in place): `break-normal` / `wrap-normal`, `break-words` /
  `wrap-break-word` and `wrap-anywhere` set `ClassProps::overflow_wrap`
  (0, 1, 2), which og-ui-next hands to the text's line breaking.

- `tailwind/utilities.rs` and `tailwind/mod.rs` add CSS `writing-mode`:
  `writing-vertical-rl` and `writing-horizontal-tb` set
  `ClassProps::vertical`, which og-ui-next lays out as columns.

- `Cargo.toml` allows `dead_code` and `unused_imports`: the subset kept
  here leaves items nsh-core's other modules call unused.

- `tailwind/utilities.rs` adds `animate-[name_duration_delay]` for existing
  keyframes, with the delay optional. Animation timing stays separate from
  transition `duration-*` and `delay-*`. `Zoom` enters through an overshoot;
  `FadeOut` exits without moving and holds transparent. `effects.rs` and
  `style.rs` expose these alongside the engine's other native keyframes.

- `tailwind/mod.rs` accepts equality data selectors (`data-[state=open]:`
  and named group equivalents), alongside boolean data attributes.
- `Style::is_sticky` exposes the resolved position flag to the retained
  painter; sticky insets never offset its in-flow layout box.

- Appearance is removed: a token color is one `Hsla` (`Tokens`,
  `tailwind/theme.rs`), a themed utility resolves to one rule, and
  `ClassEnvironment`, `Condition`, `Decl`, `deps` and the variants have no
  light/dark (`dark:` is an unknown variant). Tests that exercised it are
  dropped or rewritten.
- `css.rs` adds `color_rgba` returning float `Rgba` directly so `Rgba::try_from(&str)`
  preserves sub-8-bit channel/alpha precision instead of round-tripping through packed
  `Color`, while `css::color` packs via `Rgba::to_packed`.

Its own tests (`tailwind/tests.rs`, `geometry/tests.rs`, `style.rs`) run
unchanged otherwise.
