//! What a human has on.
use super::*;

input!(Garment {
    /// Its mesh is the human's name and this, after the head's, the body's and the hands': the first garment is mesh 3.
    name: String,
    input: GarmentInput,
    /// Materials declared above the human, by part: `cloth` and `trim` for tops and bottoms; `belt`, `buckle`, `armor` and `edging` for a top's optional fittings; `upper`, `trim`, `sole` and `laces` for shoes. Colour, weave and sheen are the material's: og.procgen.surface's cloth pattern makes the maps of a weave.
    #[serde(default)]
    materials: BTreeMap<String, String>,
    /// How thick the cloth is where its edges show. Default 0.0009.
    #[schemars(range(min = 0.0003, max = 0.01), extend("x-og-unit" = "m"))]
    thickness: Option<f64>,
    /// The side of the square of cloth that one repeat of its material's maps covers. Default 0.1.
    #[schemars(range(min = 0.005, max = 5), extend("x-og-unit" = "m"))]
    tile: Option<f64>,
    /// How stiff the cloth is: 0 silk, which creases small and often, 0.3 cotton, 0.6 oilcloth, which folds wide and seldom, 1 board, which lies smooth. It lies in folds where the body presses it: at the elbows, the armpits, the waist, the crotch, behind the knees and over the shoes; the looser it is, the deeper, and what fits close has almost none. Default as `thickness` and `hang` tell.
    #[schemars(range(min = 0, max = 1))]
    stiffness: Option<f64>,
    /// Which folds it has fallen into. Default its wearer's own, so no two people of different build or face share them.
    seed: Option<u32>,
});

/// Every measure is a share of the wearer, so the same garment fits anyone.
#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(
    tag = "kind",
    content = "desc",
    rename_all = "camelCase",
    deny_unknown_fields
)]
pub enum GarmentInput {
    /// Worn on the trunk and arms: a T-shirt, a vest, a jersey.
    Top(Top),
    /// Worn on the hips and legs: trousers, shorts, leggings.
    Bottom(Bottom),
    /// Worn on the feet. Their soles lift the person off the ground.
    Shoes(Shoes),
}

input!(Top {
    /// Where the hem hangs: 0 at the waist, 1 at the crotch, 1.5 at mid-thigh. Default 0.75.
    #[schemars(range(min = 0, max = 1.5))]
    length: Option<f64>,
    /// 0 at the shoulder, 0.5 at the elbow, 1 at the wrist. Default 0.33.
    #[schemars(range(min = 0, max = 1))]
    sleeve: Option<f64>,
    neck: Option<Neck>,
    /// Cinches the top at the waist. Omit for none, {} for a leather belt.
    belt: Option<Belt>,
    /// Fitted over the top, stopping above its belt. Omit for none, {} for steel plate.
    armor: Option<Armor>,
    /// How much wider than the body it is round the chest, as a share of the body's girth. Default 0.1.
    #[schemars(range(min = 0, max = 0.6))]
    chest: Option<f64>,
    /// As `chest`, at the hem. Default 0.1.
    #[schemars(range(min = 0, max = 0.6))]
    hem: Option<f64>,
    /// As `chest`, at the sleeves' ends. Default 0.35.
    #[schemars(range(min = 0, max = 1.5))]
    cuff: Option<f64>,
    /// 0 follows the body in below what sticks out, 1 falls straight from it. Default 0.85.
    #[schemars(range(min = 0, max = 1))]
    hang: Option<f64>,
    /// The band at the hem. Default 0, none.
    #[schemars(range(min = 0, max = 0.1), extend("x-og-unit" = "m"))]
    hem_band: Option<f64>,
    /// The bands at the sleeves' ends. Default 0, none.
    #[schemars(range(min = 0, max = 0.1), extend("x-og-unit" = "m"))]
    cuff_band: Option<f64>,
});

input!(Belt {
    /// Width of the band. Default 0.055.
    #[schemars(range(min = 0.025, max = 0.1), extend("x-og-unit" = "m"))]
    width: Option<f64>,
    /// Centre above the waist, negative below it. Default 0.
    #[schemars(range(min = -0.08, max = 0.06), extend("x-og-unit" = "m"))]
    height: Option<f64>,
});

input!(Armor {
    /// Space above the cloth. Default 0.012.
    #[schemars(range(min = 0.006, max = 0.04), extend("x-og-unit" = "m"))]
    clearance: Option<f64>,
    /// From armpits towards waist, 1 at the waist. Default 1.
    #[schemars(range(min = 0.5, max = 1.25))]
    length: Option<f64>,
    /// Overlapping plates per shoulder, 0 for none. Default 2.
    #[schemars(range(max = 4))]
    shoulder_layers: Option<u32>,
});

input!(Neck {
    /// 0 close to the neck, 1 out to the points of the shoulders. Default 0.05.
    #[schemars(range(min = 0, max = 1))]
    width: Option<f64>,
    /// 0 at the throat, 1 level with the armpits. Default 0.08.
    #[schemars(range(min = 0, max = 1))]
    front: Option<f64>,
    /// As `front`, down the back. Default 0.
    #[schemars(range(min = 0, max = 1))]
    back: Option<f64>,
    /// The curve: 1 a V, 2 round, 4 nearly square. Default 2.
    #[schemars(range(min = 1, max = 6))]
    shape: Option<f64>,
    /// The collar's band. Default 0.02.
    #[schemars(range(min = 0, max = 0.08), extend("x-og-unit" = "m"))]
    band: Option<f64>,
});

input!(Bottom {
    /// Where it sits: 0 at the hip joints, 1 at the waist. Default 0.55.
    #[schemars(range(min = 0, max = 1))]
    rise: Option<f64>,
    /// 0.1 just below the crotch, 0.5 at the knee, 1 on the ground. Default 0.93.
    #[schemars(range(min = 0.1, max = 1))]
    length: Option<f64>,
    /// How much wider than the body it is round the hips, as a share of the body's girth. Default 0.05.
    #[schemars(range(min = 0, max = 0.5))]
    hip: Option<f64>,
    /// As `hip`, round the thigh. Default 0.12.
    #[schemars(range(min = 0, max = 1))]
    thigh: Option<f64>,
    /// As `hip`, round the knee. Default 0.25.
    #[schemars(range(min = 0, max = 1.5))]
    knee: Option<f64>,
    /// As `hip`, round the ankle. Default 0.6.
    #[schemars(range(min = 0, max = 2.5))]
    hem: Option<f64>,
    /// 0 follows the leg in, 1 falls straight from what sticks out. Default 0.85.
    #[schemars(range(min = 0, max = 1))]
    hang: Option<f64>,
    /// The band at the waist. Default 0.035.
    #[schemars(range(min = 0, max = 0.1), extend("x-og-unit" = "m"))]
    waist_band: Option<f64>,
    /// The bands at the legs' ends. Default 0, none.
    #[schemars(range(min = 0, max = 0.1), extend("x-og-unit" = "m"))]
    hem_band: Option<f64>,
});

input!(Shoes {
    /// The sole's thickness, which the person stands taller by. Default 0.028.
    #[schemars(range(min = 0.004, max = 0.08), extend("x-og-unit" = "m"))]
    sole: Option<f64>,
    /// How high the collar is: 0 under the ankle, 1 a hand above it. Default 0.15.
    #[schemars(range(min = 0, max = 1))]
    collar: Option<f64>,
    /// How much longer and wider than the foot they are. Default 0.012.
    #[schemars(range(min = 0.004, max = 0.03), extend("x-og-unit" = "m"))]
    room: Option<f64>,
    /// 0 a pointed toe, 1 a blunt one. Default 0.7.
    #[schemars(range(min = 0, max = 1))]
    toe: Option<f64>,
    /// Rows of laces; 0 is a slip-on. Default 6.
    #[schemars(range(max = 10))]
    laces: Option<u32>,
});
