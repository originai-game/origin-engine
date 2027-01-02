//! Authored model inputs. Declaration order is retained for named materials and
//! parent-first pivots; geometry and Transform are the existing shared schemas.
use super::{
    super::{
        ContentRef,
        desc::{Cooked, Desc},
        reflected::Reflected,
    },
    geometry::{Geometry, Transform},
    materials::Material,
};
use og_core::reflect::source::{InputSchema, schemars::JsonSchema};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

// Source descriptors are closed and camelCase throughout this domain. The
// macro adds only those invariants; constraints/docs stay on their Rust fields.
macro_rules! input {
    ($(#[$doc:meta])* $name:ident { $($(#[$attr:meta])* $field:ident: $ty:ty),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Deserialize, JsonSchema)]
        #[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-order" = [$(stringify!($field)),*]))]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct $name { $($(#[$attr])* pub $field: $ty,)* }
    };
}

pub mod outfit;
pub mod plant;
pub mod process;
pub mod wear;

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(
    tag = "kind",
    content = "desc",
    rename_all = "camelCase",
    deny_unknown_fields
)]
#[schemars(extend("x-og-aliases" = "generated model, procedural model, mesh asset"))]
/// A model the cook makes from numbers: a list of items, each of one kind. A `prop` is a finished piece of
/// furniture or street furniture from its kind and a few numbers. A `plant`, a `human` or a
/// `creature` is grown whole, with its bark and leaves, or its skeleton and skin; a `part` is a
/// shape in a `material`, many of which make a thing. The page of a kind has its fields and an
/// example: `og api show file:model/plant`. A model file under assets/ is brought in with `file.import`.
pub enum ModelInput {
    Geometry(Box<GeometryModel>),
}

input!(GeometryModel {
    /// What it is made of, in order: a material or a pivot stands before the items that name it.
    items: Vec<Item>,
    conform: Option<Conform>,
    process: Option<process::Process>,
    fracture: Option<process::Fracture>,
    options: Option<ModelOptions>,
});

input!(ModelOptions {
    /// What it collides with: `convex` hull, hulls of its parts (`vhacd`, `coacd`) or its triangles (true).
    collider: Option<super::import::Collider>,
    /// At most eight strictly decreasing fractions beginning at one.
    #[schemars(length(min = 1, max = 8), extend("items" = {"type":"number","format":"float","exclusiveMinimum":0,"maximum":1}))]
    lods: Option<Vec<f32>>,
    #[schemars(range(max = 1), extend("exclusiveMinimum" = 0))]
    lod_error: Option<f32>,
    raycast: Option<bool>,
    impostor: Option<bool>,
    #[schemars(range(min = 2, max = 32))]
    impostor_grid: Option<u32>,
    /// Atlas width (grid × frame size) must not exceed 4096 pixels.
    #[schemars(range(min = 16, max = 512), extend("x-og-unit" = "px"))]
    impostor_size: Option<u32>,
    impostor_below: Option<bool>,
    stream_textures: Option<bool>,
    animation: Option<super::import::animation::Animation>,
    /// Rebuild area-weighted normals across UV seams within each primitive and LOD before applying the look. Use for faceted organic surfaces, not deliberate hard edges or maps baked to custom normals. Keeps UVs, skin weights and triangle counts.
    smooth_normals: Option<bool>,
    /// Opt-in local skin weight repair using stress poses, embedded clips and the clips `animation` declares. Clips loaded only at runtime are unknown to the cook. Export the cooked model and check `og inspect model FILE --clip NAME`.
    relax_skin: Option<bool>,
});

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "lowercase")]
pub enum Conform {
    Off,
    Character,
    Effect,
}

input!(Item {
    name: String,
    input: ItemInput,
});

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(
    tag = "kind",
    content = "desc",
    rename_all = "camelCase",
    deny_unknown_fields
)]
pub enum ItemInput {
    /// What the items after it are made of: colour, maps, wear and grime, leaves that let light through, skin.
    #[schemars(extend("x-og-aliases" = "model material, pbr material of a generated model, grime, stains"))]
    Material(Box<Material>),
    /// A named frame parts turn about: a door's hinge, a crane's arm.
    Pivot(Pivot),
    /// A shape in a material, once or at many `placements`: a crate, a bollard, a lamp post, a hull of several.
    #[schemars(extend("x-og-aliases" = "box model, primitive shapes, hard surface model"))]
    Part(Box<Part>),
    #[schemars(extend("x-og-aliases" = "furniture, table, chair, stool, bench, bed, sofa, cabinet, wardrobe, shelf, bookcase, bar counter, chest, crate, barrel, sack, jar, bottle, tableware, lamp, candle, chandelier, lantern, stove, fireplace, rug, street lamp, park bench, shop sign, signpost, notice board, market stall, fence, gate, well, cart, trash can, mailbox, planter, hydrant, ladder, tavern, shop, warehouse, household, car, car body, sedan, hatchback, van, bus, truck, lorry, pickup, vehicle, wheel, weapon, sword, dagger, axe, mace, spear, staff, bow, crossbow, arrow, shield, pistol, revolver, rifle, shotgun, cannon, boat, rowboat, motorboat, yacht, sailing ship, galleon, longship, cargo ship, hull, shop front, fascia, awning, canopy, window box, flower box, shutters, downpipe, drainpipe, gutter, rain gutter, letter box, wall lamp, porch light, clothesline, washing line"))]
    /// A piece of furniture, a household thing, street furniture, a road vehicle, a weapon or a boat: og.procgen.prop's PropDesc, cooked in the textures of what it is made of, with levels of detail and the lights it gives. `{ kind: "chair" }` is enough; another `seed` is another chair, `make`, `size`, `wear`, `finishes`, `legs`, `back`, `bays`, `weapon` and `hull` shape it. Its colliders, where one sits, holds and puts things, what opens and the footprint og.procgen.building's furnishing wants are og.procgen.prop's answer to the same desc.
    Prop(Box<Desc<og_api::wire::PropDesc, PropLook>>),
    /// A tree, a shrub, a fern, a reed or a flower, grown from its kind and a seed with its bark and leaves.
    #[schemars(extend("x-og-aliases" = "procedural tree, tree, plant, foliage, vegetation, pine, fir, oak, birch, willow, palm, bamboo, shrub, bush, fern, reed, flower, dead tree, old tree, snag"))]
    Plant(Box<plant::Plant>),
    #[schemars(extend("x-og-aliases" = "animal, monster, beast, quadruped, bird, fish, insect, fur"))]
    /// og.procgen.creature's body plan, grown, skinned and bound to its skeleton: og.load.animation reads its joints by their bone names.
    Creature(Box<Desc<og_api::wire::CreatureDesc, CreatureLook>>),
    #[schemars(extend("x-og-aliases" = "person, people, character, npc, villager, worker, soldier, clothes, clothed character, human body, face"))]
    /// A person shaped from measurements, with a face, a close-fitting suit, a skeleton on the humanoid bone names (og.load.animation, og.anim.retarget) and all 68 GNM OpenXR expressions plus lips_part. Look up each name with og.anim.morphIndex and mix weights on og.Blendshapes (w0...w7, then influences[index - 8]). lip_corner_puller_l and _r smile with closed lips; lips_part with them bares the upper teeth, jaw_drop opens the mouth. eyes_look_* move the lids; og.LookAt with eyes turns the eyeballs. Its shoulders, elbows, hips and knees keep their fullness as they bend, by shapes of its own that follow the pose drawn. An arm raised level or higher turns its collarbone by a third of its own turn from rest, where the clip turns it less: the arm keeps its direction, and the hand goes up with the shoulder unless an og.IkChain holds it. og.CrowdAnimation draws the collarbones, not the shapes.
    Human(Box<Human>),
}

input!(Human {
    /// Barefoot.
    #[schemars(range(min = 1.4, max = 2.1), extend("x-og-unit" = "m"))]
    height: f64,
    /// The build, and the face unless `face` names one: -1 a man's, 1 a woman's, 0 between them.
    #[schemars(range(min = -1, max = 1))]
    sex: Option<f64>,
    /// -1 thin, 0 average, 1 heavy: a body mass index of about 19, 25 and 34 for a woman, 18, 24 and 31 for a man, shaped as soldiers are, whose waists are narrower than most people's. Waist, seat, thighs, shoulders and arms go with it.
    #[schemars(range(min = -1, max = 1))]
    weight: Option<f64>,
    /// Width of the frame at the collarbones. -1 and 1 approximate the 2nd and 98th percentiles for this sex, height and weight in ANSUR II. Above 1 exaggerates breadth. Default 0.
    #[schemars(range(min = -1, max = 2))]
    shoulders: Option<f64>,
    /// -1 slight, 0 ordinary, 1 trained: definition and fullness of the chest, back, arms and legs at the same weight.
    #[schemars(range(min = -1, max = 1))]
    muscle: Option<f64>,
    /// Adult build from 0 young to 1 old. Soft tissue settles, the upper back rounds and the head moves forward. An artistic control, not measured years. Default 0.2. Also sets skin age unless overridden there.
    #[schemars(range(min = 0, max = 1))]
    age: Option<f64>,
    /// What a tape reads, met as closely as possible over the build controls. The collarbones keep their requested span.
    girths: Option<Girths>,
    /// A face the engine's model names, laid over the build's own head. Absent, the head is as average as the build. A wrong name lists them.
    face: Option<String>,
    /// A face of this person's own: eyes, nose, mouth, jaw and ears, never the body. With `face`, a variation on that one.
    features: Option<Features>,
    /// Skin painted for this person alone, over `materials.skin`, which carries no maps. It grows the brows too. Hands, and brows, without a material of their own are painted too, brows in its hair's colour.
    skin: Option<Skin>,
    /// Hair combed over this head from its own hairline, drawn with the model and turning with its head. It is short: it keeps its shape and nothing swings. Absent, the scalp is the skin's clipped hair alone.
    hair: Option<Hair>,
    /// How far down the suit reaches; the skin past it is drawn.
    suit: Option<Suit>,
    /// What they have on, the innermost first; shoes go under trousers wherever they are named. Each garment is a mesh of its own, fitted to this body, and bends with it; what it covers is not drawn.
    #[serde(default)]
    wear: Vec<wear::Garment>,
    /// Materials declared above it, by part: skin, eyes, teeth, gums, tongue, lashes and, with `skin`, brows on the head, suit and hands on the body, and `hair`, in the skin's hair colour without one. `hands` is all skin the suit leaves bare below the neck. Skin, teeth, gums and tongue share one uv layout, hands have their own, an eye's map has its pupil in the middle, and the others take colours alone. Without one of their own, eyes have an iris and a pupil, of a colour that varies from person to person and is brown on deep skin; lashes, teeth, gums and tongue have a person's colours, and a suit that of the first top worn over it, where that names its cloth.
    #[serde(default)]
    materials: BTreeMap<String, String>,
});

input!(Suit {
    /// Its sleeves, as a share of the arm: 1 at the wrist, 0.3 a T-shirt's. Default 1.
    #[schemars(range(min = 0.2, max = 1))]
    sleeves: Option<f64>,
    /// Its legs, as a share of the leg: 1 covers the feet, less ends above them and leaves them bare, 0.4 a pair of shorts'. Default 1.
    #[schemars(range(min = 0.2, max = 1))]
    legs: Option<f64>,
});

input!(Skin {
    /// 0 the palest, 1 the deepest. Default 0.2.
    #[schemars(range(min = 0, max = 1))]
    tone: Option<f64>,
    /// Pinkish below 0, yellowish above, at the same depth. Of people measured, one in twenty is pinker than -1 and one yellower than 1; middling tones vary most, deep ones least. Default 0.
    #[schemars(range(min = -1, max = 1))]
    undertone: Option<f64>,
    /// How red the cheeks, nose and ears are. Default 0.35.
    #[schemars(range(min = 0, max = 1))]
    flush: Option<f64>,
    /// How red the lips are. Default 0.3.
    #[schemars(range(min = 0, max = 1))]
    lips: Option<f64>,
    /// Default 0.
    #[schemars(range(min = 0, max = 1))]
    freckles: Option<f64>,
    /// How many on the head, and as many again on the body. Default 2.
    #[schemars(range(min = 0, max = 40))]
    moles: Option<u32>,
    /// 0 young, 1 old: lines, spots and an uneven tone, not the shape. Default 0.2.
    #[schemars(range(min = 0, max = 1))]
    age: Option<f64>,
    /// The linear colour of brows, stubble and clipped hair: a groom's own, so roots do not show. Default a near black.
    #[schemars(inner(range(min = 0, max = 1)))]
    hair: Option<[f64; 3]>,
    /// How full the brows are; 1 is ordinary, 0 none. Default 1.
    #[schemars(range(min = 0, max = 2))]
    brows: Option<f64>,
    /// How dense the clipped hair on the scalp is, 0 bald. Default 0.8.
    #[schemars(range(min = 0, max = 1))]
    scalp: Option<f64>,
    /// Stubble. Default 0.
    #[schemars(range(min = 0, max = 1))]
    beard: Option<f64>,
    /// Another seed places every mark and hair anew. Default 1.
    seed: Option<u32>,
    /// The maps' side: 256 to 4096 by doubling; 4096 for a close-up. Default 2048.
    #[schemars(range(min = 256, max = 4096))]
    texels: Option<u32>,
});

input!(Hair {
    /// Of the hair on top. Below 0.005 only the skin's clipped hair is left. Default 0.06.
    #[schemars(range(min = 0, max = 0.09), extend("x-og-unit" = "m"))]
    length: Option<f64>,
    /// The length at the sides and the nape, as a share of `length`. Default 0.4.
    #[schemars(range(min = 0, max = 1))]
    sides: Option<f64>,
    /// The length at the forehead, as a share of `length`. Default 0.6.
    #[schemars(range(min = 0, max = 1))]
    fringe: Option<f64>,
    /// 0 ends all hair at one height, 1 leaves it all as long. Default 0.5.
    #[schemars(range(min = 0, max = 1))]
    layers: Option<f64>,
    /// Where it parts at the forehead, from the person's right (-1) to their left (1). Absent, it does not part.
    #[schemars(range(min = -1, max = 1))]
    part: Option<f64>,
    /// The way the hair in front goes: -1 forward, 1 back. Default -0.35.
    #[schemars(range(min = -1, max = 1))]
    sweep: Option<f64>,
    /// How far it stands off the scalp. Default 0.3.
    #[schemars(range(min = 0, max = 1))]
    volume: Option<f64>,
    /// A curl's radius. Default 0, straight.
    #[schemars(range(min = 0, max = 0.03), extend("x-og-unit" = "m"))]
    curl: Option<f64>,
    /// How much of a hair one turn of a curl takes. Default 0.08.
    #[schemars(range(min = 0.03, max = 0.3), extend("x-og-unit" = "m"))]
    wave: Option<f64>,
    /// Where it grows, for the clipped hair painted on the scalp too.
    hairline: Option<Hairline>,
    /// Hairs drawn, wider the fewer there are. Default as many as the length asks for, about 28000.
    #[schemars(range(min = 1000, max = 60000))]
    strands: Option<u32>,
    /// Another seed lays every lock anew. Default 1.
    seed: Option<u32>,
});

input!(Hairline {
    /// At the forehead: 1 a finger and a half higher than usual, -1 as far lower. Default 0.
    #[schemars(range(min = -1, max = 1))]
    height: Option<f64>,
    /// How far it draws back at the temples. Default 0.2.
    #[schemars(range(min = 0, max = 1))]
    temples: Option<f64>,
    /// At the nape, as `height`. Default 0.
    #[schemars(range(min = -1, max = 1))]
    nape: Option<f64>,
});

input!(Features {
    /// Another seed is another face.
    seed: u32,
    /// How far it goes from the average, or from `face`: 1 differs as much as people do, less is milder and more even. Default 1.
    #[schemars(range(min = 0, max = 1.5))]
    strength: Option<f64>,
});

input!(Girths {
    #[schemars(range(min = 0.6, max = 1.6), extend("x-og-unit" = "m"))]
    bust: f64,
    #[schemars(range(min = 0.5, max = 1.6), extend("x-og-unit" = "m"))]
    waist: f64,
    #[schemars(range(min = 0.6, max = 1.7), extend("x-og-unit" = "m"))]
    hip: f64,
    #[schemars(range(min = 0.3, max = 1), extend("x-og-unit" = "m"))]
    thigh: f64,
});

input!(PropLook {
    /// Materials declared above it for its slots, in place of its stuffs': `{ face: "inn-sign" }`. A
    /// `surface` lies at its real size; an image repeats every metre, or every `tile` its material
    /// gives, and on the slot `face` once.
    #[serde(default)]
    materials: BTreeMap<String, String>,
    /// One piece alone, for a game that opens it: `still` what does not move, or a name of
    /// og.procgen.prop's `moves` (`door`, `drawer-2`, `lid`), its hinge at the model's origin. Absent:
    /// the whole, opened as far as `open`.
    piece: Option<String>,
    /// Its slots in one material, the main one's, told apart by colour alone, its lamps' glow in
    /// another and their clear glass left out, and what opens held as it is: for a model placed by the
    /// hundred, where each material is a draw. Near by, iron looks painted and cloth has the grain of
    /// what carries it.
    joined: Option<bool>,
    /// Its lamps light what is round them: each world.instantiate spawns a light. Off, they only glow.
    #[schemars(extend("default" = true))]
    lights: Option<bool>,
    /// Where it stands in the model, to put several in one: a table laid with plates.
    transform: Option<Reflected<Transform>>,
});

impl Cooked for PropLook {}

input!(CreatureLook {
    /// The body's material, declared above it. A part the creature paints (its `texels`) wears a copy of its material under its paint, so that one carries no maps.
    material: Option<String>,
    /// Its other parts' (an eye, a hoof), by part name.
    #[serde(default)]
    materials: BTreeMap<String, String>,
});

impl Cooked for CreatureLook {}

input!(Pivot {
    /// Previously declared pivot. Positive scale and nonsingular rotation are
    /// model-domain constraints; reflected Transform is not duplicated here.
    parent: Option<String>,
    transform: Option<Reflected<Transform>>,
});

input!(Part {
    /// The name of a material above it. Absent, a `rockGeometry` is of weathered grey stone, with
    /// its colour, normal and roughness maps; anything else is plain grey.
    material: Option<String>,
    pivot: Option<String>,
    geometry: Geometry,
    /// Omitted: identity placement. Explicit placements must be nonempty; a
    /// single placement also represents the old part's own TRS, with no XOR.
    #[schemars(length(min = 1))]
    placements: Option<Vec<Placement>>,
});

input!(Placement {
    transform: Option<Reflected<Transform>>,
    /// Reflections bake into geometry with corrected triangle winding.
    mirror: Option<Desc<og_api::wire::MirrorAxis>>,
});

impl ModelInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<ModelInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("model input schema"))
    }
}
