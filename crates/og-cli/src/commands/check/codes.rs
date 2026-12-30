//! The codes `og check` gives what it finds itself, each with the page
//! `og api show OG9101` prints. TypeScript's own errors keep TypeScript's codes.

/// Declares each code with its page, so none can be told without one.
macro_rules! codes {
    ($($name:ident = $code:literal: $page:literal;)*) => {
        $(pub(crate) const $name: u32 = $code;)*
        /// Every code and its page, whose first line says what is wrong.
        pub(crate) const PAGES: &[(u32, &str)] = &[$(($name, $page)),*];
    };
}

codes! {
    MODULE_STATE = 9101: r#"The game keeps state in a variable of a module or of a closure, outside the world.

A save, a restore, a rollback and a replay carry the world only, so the variable keeps the value of the run before. Found are a module's `let` written in a function, a module's `const` array, object, map or set changed in one, a variable a system's closure keeps from tick to tick, and an imported object written through a member.

Keep it in a component or a resource, and name that in the system's `writes`:

```ts
// refused
let score = 0;
defineSystem("Count", { reads: [Coin] }, (_q, _time, world) => { score += world.events(Coin).length; });
// instead
const Score = defineResource("Score", { value: u32(0) });
defineSystem("Count", { reads: [Coin], writes: [Score] }, (_q, _time, world) => {
  const score = world.resource(Score);
  if (score.ok) score.value.value += world.events(Coin).length;
});
```

State of the interface alone goes in `og.ui.scope(world, name).writable(key, first)`. A constant no function writes is fine."#;

    STR_CAPACITY = 9104: r#"A record's `str(n)` field has a capacity no string can have.

`n` is the longest text in UTF-8 bytes, written as a whole number: a Latin letter takes one, a Chinese character three. The message gives the range. For longer text keep a key of `content/strings` in the field and show it with `t(key)`."#;

    UNKNOWN_CLASS = 9105: r#"A `class` in the interface has a name nothing answers to, so it would draw nothing.

The message names the nearest class there is. `og api list --kind class` lists the engine's own families and `og api show class:color` one of them; Tailwind's utilities and variants work beside them."#;

    MISSING_STRINGS = 9106: r#"A file imports a `*.strings.ts` table that does not exist beside it.

The path is relative to the importing file. Correct it, or declare the table under `content/` with `file.strings` (`og api show file:strings`)."#;

    UNKNOWN_ICON = 9107: r#"An `Icon`, or a control's `icon`, names a picture the icon atlas does not have.

Use a name of the engine's atlas (`shared/icons/game-names.ts`), or give the game an atlas of its own with `og.ui.configure`."#;

    NO_PART = 9108: r#"A control's `part` names a part the game's skin does not have.

Add it to `parts` of the skin given to `setSkin`, or name one that is there:

```tsx
setSkin(world, { parts: { order: { class: "rounded-md bg-layer-2" } } });
<Button part="order" label="Serve" />
```

A control with no `part` takes the one of its own name. `og api show Skin` says what a part holds."#;

    NO_OPENING = 9109: r#"An `Opening` in a `Plate` has a name the picture of its part has no place for, so its content is not drawn.

Add the place to the part's `art.open` or `art.face`, or use a name that is there. `og inspect openings piece.png --at x,y` measures one in a picture."#;

    NO_BEAT = 9110: r#"A `Timeline` the skin does not have, or a `Beat` its timeline does not have, so its content shows at once.

Add the name to `timelines` of the skin given to `setSkin`:

```ts
setSkin(world, { parts, timelines: { won: { title: { at: 0 }, score: { at: 0.4, lasts: 1 } } } });
```"#;

    LOOK_OUTSIDE_SKIN = 9111: r#"A `class` outside the skin paints: a colour, a border, a radius, a shadow or a finish.

The skin is the one place looks are written. Move the class to a part of the skin given to `setSkin` and name the part where it is used. Classes that place and size (`flex`, `gap-2`, `w-40`) stay where they are.

```tsx
// refused
<View class="flex gap-2 rounded-md bg-layer-2" />
// instead, with `tray: { class: "rounded-md bg-layer-2" }` in the skin's parts
<View class="flex gap-2" part="tray" />
```"#;

    NO_DESIGN = 9112: r#"The skin's `designs` names a file that is no PNG of the project.

Write the picture's path from the project's root, `playing: "design/hud.png"`. `og preview ui` lays it over the screen as it is now; the game does not ship it."#;

    DATA_OF_ANCESTOR = 9113: r#"A class reads `data-…` on its own element, and only an element around it has that attribute.

A `data-lit:` variant looks at the element it is written on. To read one around it, name that one a group:

```tsx
<View data-lit={on()} class="group/key"><Text class="group-data-lit/key:scale-105">A</Text></View>
```"#;

    STYLE_NOT_DRAWN = 9114: r#"An inline `style` sets a property the interface does not draw, so nothing would show.

The message names the class that draws what it meant, such as `bg-<color>` for `background`."#;

    BAD_PREFAB = 9115: r#"A scene or a prefab cannot be put together.

A prefab it names is missing, a component or a field does not exist, or an override is for a node that is no longer there. The message has the file and the line. `og inspect prefab <id>` prints the tree with where each value comes from; `og api show file:scene` has an example."#;

    BAD_STRINGS = 9117: r#"The game's texts and its string tables do not agree.

A key the code uses has no text in a language, a text takes an argument no use gives it, or a table or its message does not parse. `og apply` with `syncStrings` writes the missing keys into the tables; `og inspect i18n` lists them by language."#;

    BAD_FLOW_CUT = 9118: r#"A cut between two pieces of footage in a story's flow could not be measured.

The video on one side of it is missing or cannot be decoded. The message names the two nodes; correct the file their video declares as its `source`."#;

    UNDECLARED_ACCESS = 9120: r#"A system reads or writes something its description does not list.

The engine orders systems by these lists and refuses the access when the game runs. Add the name the message gives:

```ts
defineSystem("Heal", { reads: [Potion], writes: [Health] }, (_q, _time, world) => { /* … */ });
```

What the system's helpers touch counts too, in its own file or another. What is written may be read, so it is listed once. Some calls need records of the engine's; `og api show <call>` lists them. `og.Time` is the engine's to write: change speed through `og.TimeScale` or `og.time.hitStop`."#;

    NOT_DETERMINISTIC = 9121: r#"A system asks the machine for a random number or the time.

The same inputs must give the same game, or a replay, a rollback and a second player's machine drift apart. Draw from the `og.Rng` resource (listed in `writes`) instead of `Math.random()`, and read the `og.Time` resource instead of `Date.now()`, `new Date()` and `performance.now()`."#;

    BAD_TABLE = 9122: r#"A `file.table` holds rows that do not fit.

A row's id is empty or used twice, a `TableRow` field names a row its table does not have, the table's `record` is not among the project's `schemas`, or a value does not fit its field. `og api show file:table` has an example."#;

    NO_SUCH_NAME = 9123: r#"A name written in the code that nothing answers to: an input binding's control, or the content id given to a loader.

Controls are listed by `og api show InputBinding`. A loader takes the id of a declaration under `content/`, not a file under `assets/`: `content/audio/night.ts` is `base/audio/night`."#;

    UNREADABLE_CONTENT = 9124: r#"A file under `content/` cannot be read, so what the project holds is not known.

The message says why at the file and the line: a file it names is not there, it imports what content may not, or a value is refused.

For a missing file, put it at the path the message gives, from the project's root, or correct the path. When the project has an `og-assets.json` that lists the file, it is kept outside Git and has to be installed first. In a checkout of the engine:

```sh
bun scripts/assets.ts ensure <project>
```"#;

    BAD_WGSL = 9125: r#"WGSL that a file under `content/` declares does not compile.

It is a shader's, a post pass's, a UI material's or that of a model's `sdfGeometry`. The message names the line, `hooks:12` being line 12 of the code, and what was wrong with it. The page of the file lists the functions the code may call, with what each takes and gives: `og api show file:shader`, `og api show SdfGeometry`.

Some plain words are reserved in WGSL, `from`, `target` and `mod` among them: when a name is refused as a keyword, take another."#;
}

/// The code and what it says, for the reference: its entry's name and body.
pub(crate) fn entries() -> impl Iterator<Item = (String, &'static str)> {
    PAGES
        .iter()
        .map(|(code, page)| (format!("OG{code}"), *page))
}
