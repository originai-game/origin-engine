//! The class vocabulary the engine has beside Tailwind's own: each theme
//! scale's names with the utilities that take them, and the utilities and
//! variants only this engine has. `og api` lists it (kind `class`); a test
//! resolves every class it names, so it cannot name one the resolver lacks.

use crate::pack::Pack;

/// One family of classes: the names one scale gives a set of utilities, or
/// the utilities of one engine mechanism.
#[derive(Clone, Debug, PartialEq)]
pub struct Family {
    /// What `og api show` takes (`class:color`).
    pub name: &'static str,
    /// The classes as an author writes them (`bg-<colour>`).
    pub pattern: &'static str,
    /// What the family is and how its classes are used.
    pub about: &'static str,
    /// The utilities that take each name (`bg-`, `text-`); empty when every
    /// row is a whole class.
    pub prefixes: &'static [&'static str],
    /// Each name (or whole class) and its value or what it does.
    pub rows: Vec<(String, String)>,
}

impl Family {
    /// Every class the family names, as the resolver is given it.
    pub fn classes(&self) -> Vec<String> {
        let whole = |row: &str| {
            // A variant is shown with its colon and resolves before a utility.
            if row.ends_with(':') {
                format!("{row}flex")
            } else {
                row.to_string()
            }
        };
        if self.prefixes.is_empty() {
            return self.rows.iter().map(|(row, _)| whole(row)).collect();
        }
        self.prefixes
            .iter()
            .flat_map(|prefix| {
                self.rows
                    .iter()
                    .map(move |(row, _)| format!("{prefix}{row}"))
            })
            .collect()
    }
}

/// A theme scale and the utilities its names go after.
struct Scale {
    name: &'static str,
    key: &'static str,
    pattern: &'static str,
    about: &'static str,
    prefixes: &'static [&'static str],
}

const SCALES: &[Scale] = &[
    Scale {
        name: "class:color",
        key: "colors",
        pattern: "bg-<colour>, text-<colour>, border-<colour>",
        about: "The theme's colours, named for what they colour (`fg`, `layer-1`, `accent`, `danger`). A name goes after any colour utility, with `/<0..100>` for its alpha (`bg-layer-1/80`).",
        prefixes: &[
            "bg-",
            "text-",
            "border-",
            "ring-",
            "outline-",
            "fill-",
            "stroke-",
            "from-",
            "via-",
            "to-",
            "shadow-",
            "inset-shadow-",
            "drop-shadow-",
            "text-shadow-",
            "decoration-",
            "caret-",
            "accent-",
        ],
    },
    Scale {
        name: "class:radius",
        key: "radius",
        pattern: "rounded-<radius>",
        about: "The theme's corner radii, by what they round. Each also goes after a side or corner (`rounded-t-panel`, `rounded-ss-card`).",
        prefixes: &[
            "rounded-",
            "rounded-t-",
            "rounded-s-",
            "rounded-tl-",
            "rounded-ss-",
        ],
    },
    Scale {
        name: "class:shadow",
        key: "shadow",
        pattern: "shadow-<shadow>",
        about: "The theme's box shadows, by what casts them.",
        prefixes: &["shadow-"],
    },
    Scale {
        name: "class:inset-shadow",
        key: "insetShadow",
        pattern: "inset-shadow-<shadow>",
        about: "The theme's inner shadows: the lit and sunk edges drawn inside a box.",
        prefixes: &["inset-shadow-"],
    },
    Scale {
        name: "class:text-shadow",
        key: "textShadow",
        pattern: "text-shadow-<shadow>",
        about: "The theme's text shadows. Text on the `hud` layer has `text-shadow-tag` (a halo that keeps it readable over the scene) unless it or an ancestor says otherwise; `text-shadow-none` takes it off. `text-shadow-[<css>]` gives one of its own.",
        prefixes: &["text-shadow-"],
    },
    Scale {
        name: "class:font-size",
        key: "fontSize",
        pattern: "text-<size>",
        about: "The theme's type sizes: each is its size in px and its line height as a multiple of it.",
        prefixes: &["text-"],
    },
    Scale {
        name: "class:tracking",
        key: "tracking",
        pattern: "tracking-<tracking>",
        about: "The theme's letter spacings, in em.",
        prefixes: &["tracking-"],
    },
    Scale {
        name: "class:leading",
        key: "leading",
        pattern: "leading-<leading>",
        about: "The theme's line heights, as multiples of the type size.",
        prefixes: &["leading-"],
    },
    Scale {
        name: "class:font-weight",
        key: "fontWeight",
        pattern: "font-<weight>",
        about: "The theme's font weights.",
        prefixes: &["font-"],
    },
    Scale {
        name: "class:font-family",
        key: "fontFamily",
        pattern: "font-<family>",
        about: "The theme's font roles.",
        prefixes: &["font-"],
    },
    Scale {
        name: "class:blur",
        key: "blur",
        pattern: "blur-<blur>, backdrop-blur-<blur>",
        about: "The theme's blur radii, by the glass they make.",
        prefixes: &["blur-", "backdrop-blur-"],
    },
    Scale {
        name: "class:size",
        key: "size",
        pattern: "w-<size>, h-<size>, size-<size>",
        about: "The theme's named lengths for a box's size: a control's height, a pane's width, a HUD piece's size. One name is one length under every utility.",
        prefixes: &[
            "w-", "h-", "size-", "min-w-", "max-w-", "min-h-", "max-h-", "basis-",
        ],
    },
    Scale {
        name: "class:space",
        key: "space",
        pattern: "p-<space>, gap-<space>, top-<space>",
        about: "The theme's named lengths for the room between and inside boxes: padding, margin, gap, inset and translate, on any side (`px-`, `mt-`, `start-`).",
        prefixes: &[
            "p-",
            "px-",
            "m-",
            "gap-",
            "top-",
            "inset-",
            "start-",
            "translate-x-",
        ],
    },
    Scale {
        name: "class:container",
        key: "container",
        pattern: "max-w-<container>, @<container>:",
        about: "The theme's container widths: a measure for `w-` and `max-w-`, and the breakpoints of a container query (`@md:flex-row` holds when the nearest `@container` ancestor is at least that wide; `@max-md:` when it is narrower).",
        prefixes: &["w-", "max-w-"],
    },
    Scale {
        name: "class:stroke",
        key: "stroke",
        pattern: "border-<stroke>, stroke-<stroke>",
        about: "The theme's line widths, for a border, a ring, an outline and a `<Line>` or `<Path>` stroke.",
        prefixes: &["border-", "ring-", "outline-", "stroke-"],
    },
    Scale {
        name: "class:opacity",
        key: "opacity",
        pattern: "opacity-<opacity>",
        about: "The theme's named opacities.",
        prefixes: &["opacity-"],
    },
    Scale {
        name: "class:scale",
        key: "scale",
        pattern: "scale-<scale>",
        about: "The theme's named scales: how far a press sinks, a hover lifts and a pop swells.",
        prefixes: &["scale-", "scale-x-", "scale-y-"],
    },
    Scale {
        name: "class:duration",
        key: "duration",
        pattern: "duration-<duration>, delay-<duration>",
        about: "The theme's named times, in milliseconds, for a transition's length and its delay.",
        prefixes: &["duration-", "delay-"],
    },
    Scale {
        name: "class:ease",
        key: "ease",
        pattern: "ease-<curve>",
        about: "The theme's easing curves.",
        prefixes: &["ease-"],
    },
    Scale {
        name: "class:spring",
        key: "spring",
        pattern: "ease-<spring>",
        about: "The theme's springs (stiffness, damping, mass), taken by `ease-` like a curve: the transition runs on the spring. `ease-spring-[260,14]` gives one of its own.",
        prefixes: &["ease-"],
    },
];

/// One engine mechanism's utilities or variants, each row a whole class.
struct Mechanism {
    name: &'static str,
    pattern: &'static str,
    about: &'static str,
    rows: &'static [(&'static str, &'static str)],
}

/// The utilities and variants only this engine has.
const ENGINE: &[Mechanism] = &[
    Mechanism {
        name: "class:transform",
        pattern: "skew-x-<degrees>, rotate-<degrees>, scale-<percent>, translate-x-<step>",
        about: "Turn, lean, size or move a box as it is drawn, with what is in it; what stands round it keeps its place, and a press follows the shape as drawn. `-` before one turns it the other way, `[…]` takes any value, and `transition` moves between two. A leaning plate with upright lettering: `-skew-x-12` on the plate, `skew-x-12` on the text in it.",
        rows: &[
            (
                "skew-x-12",
                "leans 12° sideways, its level edges level (`skew-x-[8deg]`); `skew-y-` climbs or falls",
            ),
            (
                "rotate-3",
                "turned 3° clockwise; `rotate-x-` and `rotate-y-` tip it in depth",
            ),
            (
                "scale-110",
                "drawn at 110 %; `scale-x-`, `scale-y-` along one side, `-scale-x-100` mirrors it",
            ),
            (
                "translate-x-2",
                "moved by 2 steps; `translate-y-` down, `translate-x-1/2` by half its own width",
            ),
            (
                "origin-left",
                "the point it turns and grows about (its middle without one)",
            ),
            (
                "perspective-midrange",
                "how near a box tipped in depth is seen from",
            ),
        ],
    },
    Mechanism {
        name: "class:surface",
        pattern: "surface-<finish>",
        about: "Procedural finishes shaded over a box's fill on the GPU, following its corner shape. They add up: `surface-rim surface-grain`. No texture is loaded.",
        rows: &[
            ("surface-rim", "a glass specular rim along the edge"),
            (
                "surface-bevel",
                "a sculpted inner bevel, lit from the top left",
            ),
            (
                "surface-lip",
                "a button's lip: a shelf below and a gloss band across the top",
            ),
            ("surface-grain", "fine film grain that moves with the box"),
            ("surface-brushed", "brushed-metal streaks and sheen"),
            ("surface-wood", "wood grain"),
            ("surface-scanlines", "horizontal CRT scanlines, 2 px apart"),
            (
                "surface-halftone",
                "a comic halftone dot screen toward the bottom",
            ),
            (
                "surface-brackets",
                "four L-shaped corner brackets on the edge",
            ),
            (
                "surface-filigree",
                "a hairline inner rule with diamond studs at its midpoints",
            ),
            (
                "surface-ticks",
                "faint ticks along the bottom edge, every fourth longer",
            ),
            ("surface-none", "no finish"),
        ],
    },
    Mechanism {
        name: "class:corner",
        pattern: "corner-<shape>, clip-<shape>",
        about: "The shape of a box's corners (sized by its `rounded-*`) or of the whole box. Fill, border, shadow, clip and hit area all follow it.",
        rows: &[
            ("corner-round", "circular corners (the default)"),
            ("corner-squircle", "continuous-curvature corners"),
            ("corner-bevel", "all four corners cut at 45°"),
            (
                "corner-cut",
                "the top-left and bottom-right corners cut at 45°",
            ),
            (
                "corner-cut-alt",
                "the top-right and bottom-left corners cut at 45°",
            ),
            ("corner-notch", "a square notch cut out of each corner"),
            (
                "corner-scoop",
                "a quarter-circle scoop cut out of each corner",
            ),
            ("corner-pixel", "pixel-art staircase corners"),
            ("clip-hex", "a pointy-top hexagon"),
            ("clip-hex-flat", "a flat-top hexagon"),
            ("clip-octagon", "an octagon"),
            ("clip-diamond", "a diamond"),
            ("clip-slant", "a parallelogram leaning right"),
            ("clip-slant-left", "a parallelogram leaning left"),
        ],
    },
    Mechanism {
        name: "class:glow",
        pattern: "glow-<gain>",
        about: "HDR emissive gain: how far past white the box's colours are sent, for bloom to spread.",
        rows: &[
            ("glow-sm", "gain 0.45"),
            ("glow-md", "gain 0.85"),
            ("glow-lg", "gain 1.35"),
            ("glow-xl", "gain 2.0"),
            ("glow-2xl", "gain 2.8"),
            ("glow-[2.5]", "a gain of its own"),
            ("glow-none", "none"),
        ],
    },
    Mechanism {
        name: "class:material",
        pattern: "material-<effect>",
        about: "Built-in GPU materials drawn as a box's fill. Each takes up to eight numbers in brackets in place of its defaults (`material-dissolve-[0.35,0.1,16]`); a game's own material is `og.load.uiMaterial` with the `material` prop.",
        rows: &[
            ("material-dissolve", "dissolves it into noise"),
            ("material-shine", "a band of sheen across it"),
            ("material-hologram", "a hologram"),
            ("material-glitch", "a glitch"),
            ("material-ripple", "ripples from its centre"),
            ("material-pixelate", "blocks of 4 px"),
            ("material-color-adjust", "its colours adjusted"),
            ("material-outline", "a 2 px outline"),
        ],
    },
    Mechanism {
        name: "class:text-fit",
        pattern: "text-trim, text-fit",
        about: "Text metrics. `text-trim` cuts a line box to its cap height and baseline, so text centres optically in a plate and `gap-*` measures from the letters; `text-fit` shrinks one line of text to its box.",
        rows: &[
            ("text-trim", "trim the line box to cap height and baseline"),
            ("text-trim-none", "the font's whole line box"),
            (
                "text-fit",
                "shrink the text to fit its box's width, down to 9 px",
            ),
            ("text-fit-[11px]", "shrink it down to this size at least"),
            (
                "tabular-nums",
                "digits of one width, so a counter does not shift",
            ),
        ],
    },
    Mechanism {
        name: "class:inset",
        pattern: "p-safe, top-hud-<n>",
        about: "Padding and insets measured from the screen's safe area or from the HUD band. `safe` is the area clear of notches and system bars; `hud` is the safe area held to 16:9 at most, so a HUD stays near the action on an ultrawide. A step adds spacing: `top-hud-6` is 24 px inside the band's top. They go after every padding, margin and inset utility.",
        rows: &[
            ("p-safe", "padding of the safe area's insets on all sides"),
            ("pt-safe-4", "the safe area's top inset plus 16 px"),
            ("inset-safe", "inset to the safe area"),
            ("p-hud", "padding of the HUD band's insets"),
            ("top-hud-6", "24 px below the HUD band's top"),
            ("start-hud-4", "16 px inside the HUD band's start side"),
            (
                "pb-hud-gutter-hud",
                "the band's bottom inset plus a named space",
            ),
        ],
    },
    Mechanism {
        name: "class:motion",
        pattern: "starting:, exit:, stagger-<ms>",
        about: "Enter and exit motion without keyframes. `starting:` classes are the state a node appears from and `exit:` the one it leaves to, each animated by its `transition-*`; a parent's `stagger-*` spreads its children's entrances.",
        rows: &[
            (
                "starting:",
                "holds on the frame the node appears (`starting:opacity-0 starting:translate-y-2`)",
            ),
            (
                "exit:",
                "holds while a removed node leaves; it is dropped when the transition ends",
            ),
            ("stagger-40", "each child enters 40 ms after the one before"),
            ("stagger-40/320", "the same, spread over 320 ms at most"),
            (
                "stagger-from-center",
                "the order: `start`, `end`, `center`, `edges` or `random`",
            ),
            (
                "stagger-grid-4",
                "children are a grid of this many columns, staggered by distance",
            ),
            (
                "stagger-ease-out",
                "the spread's curve: `linear`, `in`, `out` or `in-out`",
            ),
            (
                "tilt",
                "tilts toward the pointer, 12°; `tilt-sm` 6°, `tilt-lg` 18°, `tilt-[<deg>]`",
            ),
            (
                "magnet",
                "leans toward a near pointer, 8 px; `magnet-sm` 4, `magnet-lg` 14, `magnet-[<px>]`",
            ),
            (
                "motion-reduce:",
                "holds when the player asked for less motion",
            ),
        ],
    },
    Mechanism {
        name: "class:device",
        pattern: "phone:, desktop:, pointer-coarse:",
        about: "Variants for what the UI is shown on. Sizes are the UI's box in CSS px.",
        rows: &[
            ("phone:", "the shorter side is under 600"),
            ("phone-portrait:", "a phone held upright"),
            ("phone-landscape:", "a phone on its side"),
            (
                "tablet:",
                "the shorter side is 600 or more and the width under 1024",
            ),
            (
                "desktop:",
                "the shorter side is 600 or more and the width 1024 or more",
            ),
            ("ultrawide:", "21:9 or wider, not a phone"),
            ("short:", "under 500 tall"),
            ("portrait:", "taller than wide"),
            ("landscape:", "wider than tall"),
            ("pointer-coarse:", "the player touches the screen"),
            ("pointer-fine:", "the player has a mouse"),
            ("ios:", "running on iOS"),
            ("android:", "running on Android"),
            ("web:", "running in a browser"),
            ("rtl:", "the locale reads right to left"),
            ("ltr:", "the locale reads left to right"),
        ],
    },
    Mechanism {
        name: "class:state",
        pattern: "hover:, focus-visible:, aria-selected:",
        about: "Variants for a node's state. `group-hover:` and the other `group-` forms read the state of the nearest ancestor with the class `group`.",
        rows: &[
            ("hover:", "a pointer is over it"),
            ("active:", "it is pressed"),
            ("focus:", "it has the focus"),
            (
                "focus-visible:",
                "it has the focus and the player navigates by keys or pad",
            ),
            ("focus-within:", "it or a descendant has the focus"),
            ("disabled:", "it is disabled"),
            ("enabled:", "it is not"),
            (
                "aria-selected:",
                "it is the selected one (a tab, a menu row)",
            ),
            ("aria-checked:", "it is checked (a switch, a checkbox)"),
            ("aria-pressed:", "it is a toggle that is on"),
            ("aria-expanded:", "what it opens is open"),
            ("aria-invalid:", "its value is refused"),
            ("aria-busy:", "it is working"),
        ],
    },
];

/// A theme value as a table cell shows it.
fn cell(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// The whole vocabulary for `pack`: its theme's scales, its images, then
/// the engine's own utilities and variants.
pub fn families(pack: &Pack) -> Vec<Family> {
    let theme = pack.theme();
    let mut out: Vec<Family> = SCALES
        .iter()
        .filter_map(|scale| {
            let names = theme.get(scale.key)?.as_object()?;
            Some(Family {
                name: scale.name,
                pattern: scale.pattern,
                about: scale.about,
                prefixes: scale.prefixes,
                rows: names.iter().map(|(n, v)| (n.clone(), cell(v))).collect(),
            })
        })
        .collect();
    out.push(Family {
        name: "class:image",
        pattern: "nine-<image>, mask-nine-<image>, bg-tex-<image>",
        about: "The pack's images. `nine-` draws one as the box's nine-sliced frame or picture; `mask-nine-` masks the box by its alpha; `bg-tex-<image>/<0..100>` lays it over the fill as a texture. `nine-none` takes a frame off.",
        prefixes: &["nine-", "mask-nine-"],
        rows: pack
            .images()
            .iter()
            .map(|(name, image)| (name.clone(), image.src.clone()))
            .collect(),
    });
    out.push(Family {
        name: "class:effect",
        pattern: "effect-<name>",
        about: "Small effects the interface plays, never the world: `<Effect class=\"effect-<name>\" />` plays one where the node stands, tinted by the node's text colour. What the game's own hits and abilities look like is a `file.vfx` made for it (`og api show file:vfx`).",
        prefixes: &["effect-"],
        rows: crate::pack::design::EFFECTS
            .iter()
            .map(|(name, _, about)| ((*name).to_string(), (*about).to_string()))
            .collect(),
    });
    out.extend(ENGINE.iter().map(|m| {
        Family {
            name: m.name,
            pattern: m.pattern,
            about: m.about,
            prefixes: &[],
            rows: m
                .rows
                .iter()
                .map(|(class, what)| ((*class).to_string(), (*what).to_string()))
                .collect(),
        }
    }));
    out
}
