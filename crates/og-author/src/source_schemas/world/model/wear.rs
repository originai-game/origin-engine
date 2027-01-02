//! What a human has on.
use super::*;

input!(Garment {
    /// Its mesh is the human's name and this, after the head's, the body's and the hands': the first garment is mesh 3.
    name: String,
    input: GarmentInput,
    /// Materials declared above the human, by part: `cloth` and `trim`, its bands, of a top or a bottom; `upper`, `trim`, `sole` and `laces` of shoes. Colour, weave and sheen are the material's: og.procgen.surface's cloth pattern makes the maps of a weave.
    #[serde(default)]
    materials: BTreeMap<String, String>,
    /// How thick the cloth is where its edges show. Default 0.0009.
    #[schemars(range(min = 0.0003, max = 0.01), extend("x-og-unit" = "m"))]
    thickness: Option<f64>,
    /// The side of the square of cloth that one repeat of its material's maps covers. Default 0.1.
    #[schemars(range(min = 0.005, max = 5), extend("x-og-unit" = "m"))]
    tile: Option<f64>,
    /// What it is made of. It lies in folds where the body presses it, small and many in silk and jersey, wide and few in denim, almost none in leather, and the looser it is the deeper; where it hangs free it swings, weighs and rubs as that fabric does (og.Garment's `fabric`, which can set each number by itself). Its bands are two layers of it. Default cotton, a bottom denim.
    fabric: Option<Fabric>,
    /// Which folds it has fallen into. Default its wearer's own, so no two people of different build or face share them.
    seed: Option<u32>,
});

/// A fabric of og.physics.fabric.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase")]
pub enum Fabric {
    Cotton,
    Denim,
    Jersey,
    Silk,
    Leather,
    Rubber,
}

impl Fabric {
    /// Its `FABRIC_*`.
    pub fn kind(self) -> u32 {
        use og_core::cloth as c;
        match self {
            Fabric::Cotton => c::FABRIC_COTTON,
            Fabric::Denim => c::FABRIC_DENIM,
            Fabric::Jersey => c::FABRIC_JERSEY,
            Fabric::Silk => c::FABRIC_SILK,
            Fabric::Leather => c::FABRIC_LEATHER,
            Fabric::Rubber => c::FABRIC_RUBBER,
        }
    }
}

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
    /// Where the hem hangs: 0 at the waist, 1 at the crotch. Default 0.75.
    #[schemars(range(min = 0, max = 1))]
    length: Option<f64>,
    /// 0 at the shoulder, 0.5 at the elbow, 1 at the wrist. Default 0.33.
    #[schemars(range(min = 0, max = 1))]
    sleeve: Option<f64>,
    neck: Option<Neck>,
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
