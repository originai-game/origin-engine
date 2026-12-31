//! What is built on to a house or stands by it: a porch over its door, a
//! lean-to on its gable, a shed in its yard. Each is an og.procgen.building
//! of its own under a roof of one slope, its open sides one bare opening, so
//! what is left of a wall there is its posts and the beam on them.
use super::*;

/// The posts' and the boarded walls' thickness.
const POST: f64 = 0.14;

/// Which sides of an outbuilding are open; its roof is lowest over its front.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Open {
    pub front: bool,
    pub back: bool,
    pub sides: bool,
}

/// An outbuilding: its size, how high its lower wall is, how steep its roof
/// is, and where it stands in its house's frame.
#[derive(Clone, Debug)]
pub(super) struct Outhouse {
    pub name: &'static str,
    pub size: [f64; 2],
    pub low: f64,
    pub angle: f64,
    pub open: Open,
    pub at: DVec2,
    pub yaw: f64,
}

impl Outhouse {
    /// It as built: all its woodwork is of what frames its house's windows,
    /// and its roof, by `seed`, of what covers the house, drawn in `form`.
    pub fn build(&self, seed: u32, form: Form) -> Result<(b::Building, b::Built), String> {
        let [wide, deep] = self.size;
        let (x, z) = (wide / 2.0, deep / 2.0);
        let corners = [[-x, z], [x, z], [x, -z], [-x, -z]];
        let hole = |long: f64| {
            json!({"width": long - 2.0 * (POST + 0.02), "height": self.low - 0.2, "sill": 0, "rise": 0,
                "kind": 0, "depth": 0, "dressing": null})
        };
        let wall = |long: f64, opening: Option<u32>| json!({"parts": [{"size": "repeat", "length": long, "opening": opening}]});
        let on = |facade: u32, sides: &str| json!({"facade": facade, "from": 0, "to": 0, "sides": sides});
        let mut uses = vec![on(0, "all")];
        for (open, facade, sides) in [
            (self.open.front, 1, "front"),
            (self.open.back, 1, "back"),
            (self.open.sides, 2, "sides"),
        ] {
            uses.extend(open.then(|| on(facade, sides)));
        }
        let desc = json!({
            "footprint": corners.map(|[x, z]| json!({"x": x, "y": z})),
            "seed": seed,
            "foundation": {"level": "fixed", "height": 0, "plinth": 0.03, "depth": 0.5},
            "storeys": [{"height": self.low, "inset": 0, "slab": 0}],
            "wall": POST,
            "openings": [hole(wide), hole(deep)],
            "facades": [wall(1.0, None), wall(wide, Some(0)), wall(deep, Some(1))],
            "uses": uses,
            "roof": {"kind": "shed", "angle": self.angle, "upper": 0, "rise": 0, "overhang": 0.18, "thickness": 0.12,
                "parapet": 0, "coping": 0, "chimneys": {"count": 0}},
            "interior": null,
            "steps": {"riser": 0.17, "tread": 0.3, "margin": 0},
            "courses": [],
        });
        let desc: Desc<BuildingDesc> =
            serde_json::from_value(desc).map_err(|e| format!("its {}: {e}", self.name))?;
        let mut desc = og_generation::building_of(&desc.0)?;
        desc.form = form;
        let mut made = b::build(&desc).map_err(|e| format!("its {}: {e}", self.name))?;
        for (label, _) in &mut made.parts {
            match label.as_str() {
                "wall" | "reveal" | "interior" | "ceiling" | "gable" => *label = "frame".into(),
                "floor" => *label = "steps".into(),
                _ => {}
            }
        }
        Ok((desc, made))
    }

    /// Where it stands about a house that stands `to`.
    pub fn stands(&self, to: Move) -> Move {
        Move {
            to: to.of(DVec3::new(self.at.x, 0.0, self.at.y)),
            yaw: to.yaw + self.yaw,
        }
    }
}
