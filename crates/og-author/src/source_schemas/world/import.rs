//! Explicit external-file imports, not sidecars or directory match rules.
//! Source bytes/text are captured by the author input boundary at kind cutover.
//! Video and other domain-specific imports already have their own file schemas.
use super::{
    super::ContentRef,
    model::{Conform, process::Process, wear::Fabric},
};
use og_core::reflect::source::{InputSchema, schemars::JsonSchema};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

macro_rules! input {
    ($(#[$doc:meta])* $name:ident { $($(#[$attr:meta])* $field:ident: $ty:ty),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Deserialize, JsonSchema)]
        #[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-order" = [$(stringify!($field)),*]))]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct $name { $($(#[$attr])* pub $field: $ty,)* }
    };
}
macro_rules! vocabulary {
    ($name:ident { $($variant:ident => $value:literal),* $(,)? }) => {
        #[derive(Clone, Copy, PartialEq, Deserialize, JsonSchema)]
        #[schemars(crate = "og_core::reflect::source::schemars")]
        pub enum $name { $(#[serde(rename = $value)] $variant,)* }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(match self { $(Self::$variant => $value,)* })
            }
        }
    };
}

pub mod animation;

/// Brings a file under assets/ into the game by its kind: a model, a texture, a sound, a font or a tilemap. Its asset id is the declaration's own path in content/.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars", extend("x-og-aliases" = "file texture, file sound, import an image, import a png, import a glb, import an mp3, image file, audio file, music file, font file"))]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ImportInput {
    /// A model file: its meshes, materials, skeleton and clips, as one model; a wheel, a lid or a door that game code turns is another import of the file, by its `node`. One without bones gets them with `skeleton: {}`: a person, a four-legged animal, or the bones its author gives.
    #[schemars(extend("x-og-aliases" = "auto rig, autorig, auto rigging, auto skinning, rig a model, rig a mesh without bones, add bones, skin weights, weight painting, bind mesh, unrigged model, static character, quadruped skeleton, generated character, Mixamo, Tripo, Meshy"))]
    Model(Box<Model>),
    Texture(Texture),
    Sound(Sound),
    Font(Font),
    Tilemap(Tilemap),
}

/// Where an outside file came from and what it may be used under. It stays with
/// the declaration, so replacing a generated source by a file records both.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Provenance {
    /// Its licence: an SPDX identifier ("CC0-1.0") or the licence's name.
    #[schemars(length(min = 1))]
    pub licence: String,
    /// Where it was taken from: a URL, or the author and title.
    #[schemars(length(min = 1))]
    pub source: String,
}

input!(Model {
    /// GLB, glTF or VOX input. External buffers and images are discovered by
    /// the importer and must enter the closed input/dependency graph as well.
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    source: String,
    #[serde(flatten)]
    options: super::model::ModelOptions,
    /// Gives a model without bones a skeleton and skin weights. `skeleton: {}` tells a person from a four-legged animal, measures the joints and binds the mesh. A person then plays what any humanoid does: animation.libraries, og.anim.retarget, animation.moves, foot and hand IK. A four-legged animal walks, trots and gallops with og.Gait and an og.GaitLeg `{bone: 'leftFrontToes', bones: 3}` on each leg. The cook's report prints the joints it measured and, for each stress pose and the worst of its clips, the largest edge stretch; what it cannot tell apart it refuses, naming the joints to give. It relaxes the weights too, unless relaxSkin is false. Best from a model that stands straight with its limbs apart.
    skeleton: Option<Skeleton>,
    /// Clothes, hair and armour this body wears: other model imports, each put on its skeleton as a mesh of its own, so they bend with it at no cost in the game. They need no bones or weights. What lies on the body takes its weights and the rest is filled in between, so a sleeve takes nothing from the chest beside it. Each must be on the body in its rest pose: exported from the scene where the body wears it, or placed by its own import. One made on another person's skeleton is laid along this body's bones first, and weights that already name this body's bones are kept. The cook's report says how much of each lies on the body and which mesh it is, for og.Garment's `mesh`; one it finds nowhere on the body is refused. Another outfit is another import of the same file. What is rigid, a helmet or a sword, is an og.BoneAttachment instead.
    #[serde(default)]
    #[schemars(extend("x-og-ref-kinds" = ["model"], "x-og-aliases" = "clothes, clothing, outfit, garment, coat, jacket, shirt, trousers, skirt, dress, cape, put clothes on a character, skin weights for clothes, transfer skin weights, copy weights, bind clothes to skeleton, dress up"))]
    wear: Vec<ContentRef>,
    /// Leave the body under `wear` as its file has it. Otherwise skin that clothes lie close over is drawn in by up to 1.2% of the body's height, so that it does not come through them where a joint folds far. It is drawn in and not cut away: no hole opens, and near a collar, cuff or hem, where it shows, it stays as it is. Set it when the clothes come off in the game.
    #[serde(default)]
    keep_body: bool,
    /// What its clothes are made of: one fabric for all of them, or a fabric per material name. Given on the clothes' own import, before `wear` puts them on a body, or on a character that comes dressed. Cloth that hangs then swings, weighs and rubs as that fabric does; og.Garment's `fabric` and the numbers beside it say otherwise for one entity. Cotton where nothing is said. A mesh is of one fabric.
    fabric: Option<WornFabric>,
    /// What of its clothes is firmer than the cloth, by material, by place or by both. The last that holds a place wins.
    #[serde(default)]
    pieces: Vec<WornPiece>,
    /// Import only the node of this name, with its children: a part that moves by itself (stand it where the node stands in the file), or one of several models a file lays side by side. Its own origin becomes the model's; it keeps the turn and scale it has in the file. front, up, pivot and height then read it alone. Static: a skinned node is refused and the file's clips are left out.
    #[schemars(length(min = 1))]
    node: Option<String>,
    process: Option<Process>,
    fracture: Option<super::model::process::Fracture>,
    /// Source forward axis rotated to +Z; must be perpendicular to up.
    front: Option<Axis>,
    up: Option<Axis>,
    /// Pivot placement after orientation (`bottom` = center XZ on Y=0 floor, `center` = bounds center, `origin` = preserve). A tree whose origin is at its root keeps `origin`: its crown's bounds are not centred on its trunk.
    pivot: Option<ModelPivot>,
    /// Target model height in metres (uniform scale after orientation).
    #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "m"))]
    height: Option<f32>,
    /// Multiplies the source materials' self-illumination: one number for every material, or a number per material name (the rest keep theirs). A model is authored for daylight; a scene exposed for night wants its lamps and windows near 1e-4. 0 removes a material's emission and its map (a non-luminous model with stray glow from a compressed emissive map).
    emissive_scale: Option<EmissiveScale>,
    #[schemars(extend("exclusiveMinimum" = 0, "x-og-unit" = "m/voxel"))]
    vox_scale: Option<f32>,
    vox_origin: Option<VoxOrigin>,
    #[schemars(range(min = 1, max = 120), extend("x-og-unit" = "Hz"))]
    vox_fps: Option<f32>,
    #[serde(default)]
    vox_clips: Vec<VoxClip>,
    conform: Option<Conform>,
    /// Licence and origin of the file; `og inspect assets` lists them for everything cooked from it.
    provenance: Option<Provenance>,
});

input!(
/// A skeleton for a model that has none. Every place is in the model as imported, after front, up, pivot and height: metres, +Y up, facing +Z, its left at +X. A four-legged animal that stands askew is first turned to face +Z.
Skeleton {
    /// What it is. Absent, the limbs that reach the ground say; `custom` takes the whole skeleton from `bones`.
    body: Option<Body>,
    /// Joints put by hand over the measured ones, by bone name; the cook's report lists those measured. A person's are the humanoid names (hips, leftUpperArm, leftHand, ...) without fingers: a hand turns whole, and what it holds with it. An animal's are hips, spine, chest, neck, neck2, head, tail1 to tail3 and, for leftFront, rightFront, leftHind and rightHind, UpperLeg, LowerLeg, Foot and Toes.
    #[serde(default)]
    #[schemars(extend("x-og-unit" = "m"))]
    joints: BTreeMap<String, [f64; 3]>,
    /// Which part the surface in a box belongs to, where the cook tells it wrong. The last that holds a place wins.
    #[serde(default)]
    parts: Vec<SkinPart>,
    /// Bones round the hem of a skirt or long jacket, children of the hips: hem1 in front, then to its left, behind and to its right. The cloth follows the thighs by itself; these take the rest of it, for an og.SpringBone to swing. Default 4 where cloth hangs well below the hips; 0 for none.
    #[schemars(range(max = 8))]
    hem: Option<u32>,
    /// Bones added to it (a tail, a pack, wings), or with `body: 'custom'` all of them, parents first. A bone and its first child, that one's first child and so on are a row, weighted along itself; every other child begins a row of its own. With 'custom' the first row is the torso and the surface goes to the row nearest inside the body.
    #[serde(default)]
    bones: Vec<SkinBone>,
});
vocabulary!(Body { Humanoid => "humanoid", Quadruped => "quadruped", Custom => "custom" });
input!(SkinPart {
    /// `torso`, or a limb by its first bone (leftUpperArm, rightUpperLeg, a bone of `bones`), which shares it out along its bones. Any other bone's name fastens it to that bone alone: a belt to `hips`, a hat to `head`.
    #[schemars(length(min = 1))]
    part: String,
    #[schemars(extend("x-og-unit" = "m"))]
    min: [f64; 3],
    #[schemars(extend("x-og-unit" = "m"))]
    max: [f64; 3],
    /// Only the surface near this sRGB colour (0..1).
    #[schemars(inner(range(min = 0, max = 1)))]
    color: Option<[f64; 3]>,
});
input!(SkinBone {
    #[schemars(length(min = 1, max = 63))]
    name: String,
    /// Absent, the skeleton's root.
    parent: Option<String>,
    #[schemars(extend("x-og-unit" = "m"))]
    head: [f64; 3],
    /// Where it ends. Absent, at its first child.
    #[schemars(extend("x-og-unit" = "m"))]
    tail: Option<[f64; 3]>,
});

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum EmissiveScale {
    All(f32),
    ByMaterial(BTreeMap<String, f32>),
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum WornFabric {
    All(Fabric),
    ByMaterial(BTreeMap<String, Fabric>),
}
vocabulary!(PieceKind { Band => "band", Belt => "belt", Plate => "plate" });
input!(WornPiece {
    /// `band` is two layers made one: a collar, a cuff, a waistband, a hem. `belt` is three, as a strap is. `plate` is armour: each plate goes whole with the one bone it lies on most, and neither bends nor stretches.
    piece: PieceKind,
    /// Only what wears the material of this name.
    #[schemars(length(min = 1))]
    material: Option<String>,
    /// Only what lies in this box, in the model as imported, after front, up, pivot and height.
    #[schemars(extend("x-og-unit" = "m"))]
    min: Option<[f64; 3]>,
    #[schemars(extend("x-og-unit" = "m"))]
    max: Option<[f64; 3]>,
});

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum Collider {
    Enabled(bool),
    Method(ColliderMethod),
}
vocabulary!(ColliderMethod { Convex => "convex", Vhacd => "vhacd", Coacd => "coacd" });
vocabulary!(Axis { X => "+x", NegX => "-x", Y => "+y", NegY => "-y", Z => "+z", NegZ => "-z" });
vocabulary!(ModelPivot { Bottom => "bottom", Center => "center", Origin => "origin" });
vocabulary!(VoxOrigin { Center => "center", Bottom => "bottom" });
input!(VoxClip {
    #[schemars(length(min = 1))]
    name: String,
    /// Inclusive frame indices; first <= last and source bounds are domain checks.
    first: u32,
    last: u32,
});

input!(Texture {
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    source: String,
    /// What its texels hold: a `color` picture (the default), a `cutout` (a colour picture whose alpha cuts leaves, grass or a fence out of it: its small levels keep the share of the picture the first shows, where a plain colour's thin stems and flowers fade away with distance; the sheet of an og.CoverBlades.texture is one), a `normal` map, `linear` data, a `single` channel or `pixel` art.
    usage: Option<TextureUsage>,
    /// Pixel textures have no mip chain and cannot stream (domain validation).
    stream: Option<bool>,
    normal: Option<Normal>,
    sway: Option<Sway>,
    conform: Option<TextureConform>,
    /// Licence and origin of the file; `og inspect assets` lists them for everything cooked from it.
    provenance: Option<Provenance>,
});
vocabulary!(TextureUsage { Color => "color", Cutout => "cutout", Normal => "normal", Linear => "linear", Single => "single", Pixel => "pixel" });

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum TextureConform {
    Off,
    Sprite {
        #[schemars(range(min = 1, max = 4096), extend("x-og-unit" = "px"))]
        size: Option<u32>,
    },
    Ui {
        #[schemars(range(min = 1, max = 4096), extend("x-og-unit" = "px"))]
        size: Option<u32>,
    },
    /// Use the role reported by consumers, with an explicit logical size.
    Auto {
        #[schemars(range(min = 1, max = 4096), extend("x-og-unit" = "px"))]
        size: Option<u32>,
    },
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Normal {
    Auto {},
    Image {
        #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
        source: String,
    },
}
input!(Sway {
    kind: SwayKind,
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    parts: Option<String>,
});
vocabulary!(SwayKind { Clumps => "clumps", Tiers => "tiers" });

input!(Sound {
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    source: String,
    /// QOA only. Absent selects automatic streaming above 1 MiB; Opus streams
    /// its own codec blocks rather than QOA chunks.
    stream: Option<bool>,
    #[schemars(range(min = 1, max = 60), extend("x-og-unit" = "s"))]
    chunk: Option<f32>,
    codec: Option<Codec>,
    /// Rounded to whole kb/s; absent selects the mono/stereo codec default.
    #[schemars(range(min = 16, max = 256), extend("x-og-unit" = "kb/s"))]
    bitrate: Option<f32>,
    /// Licence and origin of the file; `og inspect assets` lists them for everything cooked from it.
    provenance: Option<Provenance>,
});
vocabulary!(Codec { Qoa => "qoa", Opus => "opus" });
input!(Font {
    /// OpenType face. The cook retains glyphs for game strings and reached UI
    /// text, with shaping and variations. Include any extra runtime alphabet
    /// in a game string; an uncovered character produces a runtime warning.
    #[schemars(length(min = 1), extend("x-og-input" = "bytes"))]
    source: String,
    /// Omitted: outline font. Pixel grid changes only this font's raster mode.
    #[schemars(range(min = 4, max = 64), extend("x-og-unit" = "px/em"))]
    pixel: Option<u32>,
    /// Licence and origin of the file; `og inspect assets` lists them for everything cooked from it.
    provenance: Option<Provenance>,
});
input!(Tilemap {
    /// Explicit Tiled/LDtk exchange text; never an engine author DSL.
    #[schemars(length(min = 1), extend("x-og-input" = "text"))]
    source: String,
    /// World units per tile width.
    unit: Option<f32>,
    level: Option<String>,
    #[serde(default)]
    solid: Vec<i64>,
    #[schemars(extend("x-og-ref-kinds" = ["tileset"]))]
    tileset: Option<ContentRef>,
    /// External TSX/TSJ or LDtk image paths as written in the map to tileset refs.
    #[serde(default)]
    #[schemars(extend("x-og-ref-kinds" = ["tileset"]))]
    tilesets: BTreeMap<String, ContentRef>,
    /// Embedded Tiled/LDtk image paths as written in the map to texture refs.
    #[serde(default)]
    #[schemars(extend("x-og-ref-kinds" = ["texture"]))]
    textures: BTreeMap<String, ContentRef>,
    /// Licence and origin of the file; `og inspect assets` lists them for everything cooked from it.
    provenance: Option<Provenance>,
});

impl ImportInput {
    pub fn schema() -> &'static InputSchema<Self> {
        static SCHEMA: OnceLock<InputSchema<ImportInput>> = OnceLock::new();
        SCHEMA.get_or_init(|| InputSchema::new().expect("import input schema"))
    }
}
