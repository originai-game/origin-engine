//! A piece of a game's interface built from solids and materials at cook,
//! for a skin's `art` and `frame` pictures.
use super::*;

/// One piece of a game's interface, built like the object it is: solids laid
/// one over the other, each with a material, a height and an edge, lit from
/// one side and cooked to a picture with a transparent ground. A skin takes it
/// where it takes a painted one: `art: { src, size, open }` or `frame: { src,
/// slice }`, `size` and the cut rectangles being this file's own numbers.
/// Lengths and places are in the picture's pixels from its top left.
/// Spread one declaration into another for a state: the same solids with a
/// `glow` or another colour.
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-output-kind" = "texture", "x-og-aliases" = "procedural ui, ui frame, panel texture, button texture, nine-slice, health bar frame, bevel, rivets, metal frame, wooden sign, parchment, ui texture generator"))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct UiPartInput {
    /// The picture's width and height: twice the largest it is drawn, for a sharp screen.
    #[schemars(extend("items" = {"type": "integer", "minimum": 8, "maximum": 2048}, "x-og-unit" = "px"))]
    pub size: [u32; 2],
    /// Its solids from the back to the front; one covers what it lies over.
    #[schemars(length(min = 1, max = 256))]
    pub solids: Vec<UiSolid>,
    /// Where the light falls from, clockwise from the top (-35 when absent: over the left shoulder). One for a whole set.
    #[schemars(range(min = -180, max = 180), extend("x-og-unit" = "degrees"))]
    pub light: Option<f32>,
    /// A line round the whole silhouette and its holes.
    pub outline: Option<UiOutline>,
    /// The grain, wear and chips it gets: another seed is another piece of the same make.
    pub seed: Option<u32>,
}

impl UiPartInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<UiPartInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("ui-part input schema"))
    }
}

input! {
    UiOutline {
        #[schemars(range(min = 0, max = 32), extend("x-og-unit" = "px"))]
        width: f32,
        color: Hex,
    }
}

input! {
    /// A plate, a rail, a rivet, a channel cut through.
    UiSolid {
        shape: UiShape,
        /// Keep only a band this wide along the shape's edge: a frame.
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "px"))]
        rim: Option<f32>,
        /// Cut the shape this deep into every solid before it instead of laying
        /// one, and give it no material: a carving, or a hole where it is as
        /// deep as the solid is high. A solid's own bevel runs round its holes.
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "px"))]
        cut: Option<f32>,
        material: Option<UiMatter>,
        /// How high it stands over what it lies on (6); its shadow is as long.
        #[schemars(range(min = 0, max = 256), extend("x-og-unit" = "px"))]
        height: Option<f32>,
        /// How far in from its edge it reaches its height, or a cut its depth (as far as that is high or deep).
        #[schemars(range(min = 0, max = 512), extend("x-og-unit" = "px"))]
        bevel: Option<f32>,
        /// How it rises over the bevel (`round`).
        profile: Option<UiProfile>,
        /// Lines cut along its edges.
        #[schemars(length(max = 8))]
        grooves: Option<Vec<UiGroove>>,
        /// Lay it again across the picture's middle: `x` left to right, `y` top to bottom, `xy` in all four corners.
        mirror: Option<UiMirror>,
        /// Light of its own, for a state: a lit order, a full charge.
        glow: Option<UiGlow>,
    }
}

input! {
    UiGroove {
        /// How far in from the edge it runs.
        #[schemars(range(min = 0), extend("x-og-unit" = "px"))]
        inset: f32,
        #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "px"))]
        width: f32,
        /// How deep it is cut (its width); below 0 it is a bead that stands up.
        #[schemars(extend("x-og-unit" = "px"))]
        depth: Option<f32>,
    }
}

input! {
    UiGlow {
        color: Hex,
        /// 1 is as bright as paper in full light.
        #[schemars(range(min = 0, max = 4))]
        strength: f32,
    }
}

/// `#rrggbb`.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(transparent)]
pub struct Hex(#[schemars(regex(pattern = r"^#[0-9a-fA-F]{6}$"))] pub String);

#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum UiShape {
    /// A rectangle: left, top, right, bottom.
    Box {
        rect: [f32; 4],
        corner: Option<UiCorner>,
    },
    Disc {
        at: [f32; 2],
        #[schemars(extend("exclusiveMinimum" = 0))]
        radius: f32,
    },
    /// A closed outline through its points, straight between them or a smooth curve.
    Outline {
        #[schemars(length(min = 3, max = 256))]
        points: Vec<[f32; 2]>,
        smooth: Option<bool>,
    },
    /// A stroke through its points, its ends round: a vine, a rune, a crack.
    Stroke {
        #[schemars(length(min = 2, max = 256))]
        points: Vec<[f32; 2]>,
        #[schemars(extend("exclusiveMinimum" = 0))]
        width: f32,
        /// Its width at the last point (`width`).
        #[schemars(range(min = 0))]
        end: Option<f32>,
        smooth: Option<bool>,
    },
}

input! {
    /// `round`, `cut` (a chamfer), `scoop` (bitten round) or `step` (a square notch).
    UiCorner {
        kind: UiCornerKind,
        #[schemars(range(min = 0), extend("x-og-unit" = "px"))]
        size: f32,
    }
}

input! {
    /// What a solid is made of.
    UiMatter {
        kind: UiMatterKind,
        color: Hex,
        /// How used it is: bright rubbed edges, dark hollows, scratches and chips; cloth is torn along its edge (0.35).
        #[schemars(range(min = 0, max = 1))]
        wear: Option<f32>,
        /// The size of its grain against the kind's own (1).
        #[schemars(range(min = 0.1, max = 10))]
        grain: Option<f32>,
        /// How shiny it is, over the kind's own.
        #[schemars(range(min = 0, max = 1))]
        gloss: Option<f32>,
        /// Which way wood, brushed metal and the folds of cloth run, clockwise from level (0).
        #[schemars(range(min = -180, max = 180), extend("x-og-unit" = "degrees"))]
        angle: Option<f32>,
    }
}

words!(UiProfile {
    Round,
    Chamfer,
    Cove
});
words!(UiMirror { X, Y, Xy });
words!(UiCornerKind {
    Round,
    Cut,
    Scoop,
    Step
});
words!(UiMatterKind {
    Metal,
    Wood,
    Stone,
    Paper,
    Leather,
    Cloth,
    Glass,
    Enamel
});
