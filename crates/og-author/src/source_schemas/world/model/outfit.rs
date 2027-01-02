//! Named cuts for a human. Choose and check the layers before fitting any geometry.
use super::*;
use serde::de::{DeserializeOwned, value::StrDeserializer};

input!(Outfit {
    role: Option<Role>,
    seed: Option<u32>,
    /// Overrides the role one layer at a time, independent of list order.
    #[serde(default)]
    garments: Vec<Choice>,
});

#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Villager,
    Guard,
    Pedestrian,
}

#[derive(Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(untagged)]
pub enum Choice {
    #[schemars(with = "Name")]
    Plain(String),
    Styled(Style),
}

input!(Style {
    #[schemars(with = "Name")]
    name: String,
    /// Linear RGB, each channel 0..1.
    color: Option<[f64; 3]>,
    fabric: Option<String>,
    /// Tops: waist 0, crotch 1, mid-thigh 1.5. Bottoms: 0.1 to the ground at 1.
    length: Option<f64>,
    /// Shoulder 0, elbow 0.5, wrist 1.
    sleeve: Option<f64>,
    /// Shoe collar, from below the ankle (0) to a hand above (1).
    collar: Option<f64>,
    /// Belt width in metres.
    width: Option<f64>,
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(rename_all = "camelCase")]
pub enum Name {
    TShirt,
    Shirt,
    Tunic,
    Vest,
    Jacket,
    LongCoat,
    Trousers,
    Jeans,
    Shorts,
    Belt,
    WideBelt,
    Breastplate,
    Sneakers,
    LeatherBoots,
    Barefoot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    Feet,
    Bottom,
    Inner,
    Outer,
    Waist,
    Chest,
    Cloak,
    Head,
    Hands,
}

impl Name {
    // A cut can claim more than one slot: a dress replaces both inner and bottom.
    // Skirts take bottom, hoodies take outer; cloaks, hats and gloves layer separately.
    fn slots(self) -> &'static [Slot] {
        use Name::*;
        match self {
            TShirt | Shirt | Tunic => &[Slot::Inner],
            Vest | Jacket | LongCoat => &[Slot::Outer],
            Trousers | Jeans | Shorts => &[Slot::Bottom],
            Belt | WideBelt => &[Slot::Waist],
            Breastplate => &[Slot::Chest],
            Sneakers | LeatherBoots | Barefoot => &[Slot::Feet],
        }
    }
}

/// One resolved cut. The fabric type is supplied by the model's fabric registry.
#[derive(Debug, PartialEq)]
pub struct Cut<F> {
    pub name: Name,
    pub color: [f64; 3],
    pub fabric: Option<F>,
    pub length: Option<f64>,
    pub sleeve: Option<f64>,
    pub collar: Option<f64>,
    pub width: Option<f64>,
}

// Each row is one dye family: light inner, coloured outer, dark trousers, leather.
// Linear RGB. Adjacent seeds walk the full set before repeating.
#[rustfmt::skip]
const DYES: [[[f64; 3]; 4]; 8] = [
    [[0.58,0.42,0.25],[0.05,0.16,0.14],[0.06,0.045,0.03],[0.14,0.055,0.02]],
    [[0.52,0.48,0.36],[0.22,0.05,0.03],[0.045,0.055,0.07],[0.09,0.04,0.015]],
    [[0.48,0.36,0.24],[0.048,0.095,0.19],[0.09,0.06,0.045],[0.16,0.068,0.026]],
    [[0.44,0.49,0.46],[0.27,0.12,0.038],[0.04,0.052,0.047],[0.08,0.036,0.02]],
    [[0.53,0.43,0.31],[0.105,0.145,0.055],[0.074,0.058,0.043],[0.115,0.044,0.02]],
    [[0.48,0.37,0.34],[0.16,0.045,0.085],[0.055,0.043,0.065],[0.095,0.044,0.035]],
    [[0.37,0.46,0.52],[0.024,0.115,0.18],[0.082,0.061,0.04],[0.12,0.06,0.03]],
    [[0.56,0.48,0.39],[0.32,0.085,0.043],[0.038,0.064,0.084],[0.087,0.039,0.018]],
];

fn parse<T: DeserializeOwned>(s: &str) -> Result<T, String> {
    T::deserialize(StrDeserializer::<serde::de::value::Error>::new(s)).map_err(|e| e.to_string())
}

impl Outfit {
    /// Resolve explicit choices first, then fill only unclaimed slots. An explicit
    /// barefoot claims feet until after defaults, but emits no shoe geometry.
    pub fn resolve<F: DeserializeOwned>(
        &self,
        wear: &[wear::Garment],
    ) -> Result<Vec<Cut<F>>, String> {
        use Name::*;
        use Slot::*;
        if !wear.is_empty() {
            return Err(
                "human.outfit and human.wear both dress the same person; choose one".into(),
            );
        }
        let mut chosen = Vec::new();
        let mut owners = BTreeMap::new();
        for (i, choice) in self.garments.iter().enumerate() {
            let (label, style) = match choice {
                Choice::Plain(s) => (s, None),
                Choice::Styled(s) => (&s.name, Some(s)),
            };
            let name: Name = parse(label).map_err(|e| format!("outfit.garments[{i}]: {e}"))?;
            for slot in name.slots() {
                if let Some((j, prev)) = owners.insert(*slot, (i, label)) {
                    return Err(format!(
                        "outfit.garments[{i}] '{label}' and outfit.garments[{j}] '{prev}' both occupy {slot:?}; keep only one"
                    ));
                }
            }
            chosen.push((name, style));
        }
        let defaults: &[Name] = match self.role {
            Some(Role::Villager) => &[Tunic, Trousers],
            Some(Role::Guard) => &[LongCoat, Trousers, Breastplate, WideBelt],
            Some(Role::Pedestrian) => &[TShirt, Jeans],
            None => &[],
        };
        for &name in defaults {
            if !name.slots().iter().any(|slot| owners.contains_key(slot)) {
                chosen.push((name, None));
            }
        }
        let occupied = |slot| chosen.iter().any(|(n, _)| n.slots().contains(&slot));
        let needs_shirt =
            !occupied(Inner) && (!occupied(Outer) || chosen.iter().any(|(n, _)| *n == Vest));
        let bottom = occupied(Bottom);
        let feet = occupied(Feet);
        if needs_shirt {
            chosen.push((Shirt, None));
        }
        if !bottom {
            chosen.push((Trousers, None));
        }
        if !feet {
            let boots = chosen
                .iter()
                .any(|(n, _)| matches!(n, LongCoat | Tunic | Breastplate));
            let modern = chosen
                .iter()
                .any(|(n, _)| matches!(n, TShirt | Jacket | Jeans | Shorts));
            chosen.push((
                if modern && !boots {
                    Sneakers
                } else {
                    LeatherBoots
                },
                None,
            ));
        }
        let [inner, outer, pants, leather] = DYES[self.seed.unwrap_or(0) as usize % DYES.len()];
        let mut cuts = Vec::new();
        for (i, (name, style)) in chosen.into_iter().enumerate() {
            let slot = name.slots()[0];
            let color = match slot {
                Inner => inner,
                Outer | Cloak => outer,
                Bottom | Head => pants,
                Waist | Hands => leather,
                Chest => [0.21, 0.24, 0.28],
                Feet if name == Sneakers => inner.map(|v| v * 0.75),
                Feet => leather.map(|v| v * 0.55),
            };
            // Length and sleeve are proportions of the wearer. Only the belt uses metres.
            let (fabric, length, sleeve) = match name {
                TShirt => (Some("jersey"), Some(0.55), Some(0.32)),
                Shirt => (Some("cotton"), Some(0.72), Some(0.95)),
                Tunic => (Some("cotton"), Some(1.0), Some(0.69)),
                Vest => (Some("leather"), Some(0.44), Some(0.0)),
                Jacket => (Some("denim"), Some(0.64), Some(0.98)),
                LongCoat => (Some("cotton"), Some(1.48), Some(0.97)),
                Trousers => (Some("denim"), Some(0.87), None),
                Jeans => (Some("denim"), Some(0.93), None),
                Shorts => (Some("cotton"), Some(0.42), None),
                Belt | WideBelt | Breastplate | LeatherBoots | Sneakers | Barefoot => {
                    (None, None, None)
                }
            };
            let collar = match name {
                Sneakers => Some(0.08),
                LeatherBoots => Some(0.99),
                _ => None,
            };
            let width = match name {
                Belt => Some(0.046),
                WideBelt => Some(0.08),
                _ => None,
            };
            let mut cut = Cut {
                name,
                color,
                fabric: None,
                length,
                sleeve,
                collar,
                width,
            };
            let mut selected = fabric;
            if let Some(s) = style {
                let at = format!("outfit.garments[{i}] '{}'", s.name);
                let allowed = match slot {
                    Inner | Outer => "color, fabric, length, sleeve",
                    Bottom => "color, fabric, length",
                    Waist => "color, width",
                    Chest | Head | Hands | Cloak => "color",
                    Feet if name == Barefoot => "no parameters",
                    Feet => "color, collar",
                };
                let unsupported = |key| format!("{at} does not take {key}; accepts {allowed}");
                if let Some(rgb) = s.color {
                    if name == Barefoot {
                        return Err(unsupported("color"));
                    }
                    if !rgb.iter().all(|v| (0.0..=1.0).contains(v)) {
                        return Err(format!("{at}.color needs linear RGB in 0..1"));
                    }
                    cut.color = rgb;
                }
                if let Some(f) = &s.fabric {
                    if fabric.is_none() {
                        return Err(unsupported("fabric"));
                    }
                    selected = Some(f);
                }
                for (key, value, dest, range) in [
                    (
                        "length",
                        s.length,
                        &mut cut.length,
                        if slot == Bottom { 0.1..=1.0 } else { 0.0..=1.5 },
                    ),
                    ("sleeve", s.sleeve, &mut cut.sleeve, 0.0..=1.0),
                    ("collar", s.collar, &mut cut.collar, 0.0..=1.0),
                    ("width", s.width, &mut cut.width, 0.025..=0.1),
                ] {
                    if let Some(v) = value {
                        if dest.is_none() {
                            return Err(unsupported(key));
                        }
                        if !range.contains(&v) {
                            return Err(format!("{at}.{key} {v} is outside {range:?}"));
                        }
                        *dest = Some(v);
                    }
                }
            }
            if name != Barefoot {
                cut.fabric = selected
                    .map(parse)
                    .transpose()
                    .map_err(|e| format!("outfit.garments[{i}].fabric: {e}"))?;
                cuts.push(cut);
            }
        }
        cuts.sort_by_key(|c| c.name.slots()[0]);
        Ok(cuts)
    }
}

#[cfg(test)]
mod tests {
    use super::{Cut, Name::*, Outfit};
    use serde_json::{Value, json};

    fn resolve(value: Value) -> Result<Vec<Cut<String>>, String> {
        serde_json::from_value::<Outfit>(value)
            .unwrap()
            .resolve(&[])
    }

    #[test]
    fn eight_coats_keep_their_dyes_when_reordered() {
        let mut swatches = Vec::new();
        for seed in 0..8 {
            let row = resolve(json!({"seed":seed,"garments":["longCoat","wideBelt"]})).unwrap();
            assert_eq!(
                row,
                resolve(json!({"seed":seed,"garments":["wideBelt","longCoat"]})).unwrap()
            );
            assert_eq!(
                row.iter().map(|c| c.name).collect::<Vec<_>>(),
                [LeatherBoots, Trousers, LongCoat, WideBelt]
            );
            assert!(!swatches.contains(&row[2].color));
            swatches.push(row[2].color);
            for (i, cut) in row.iter().enumerate() {
                assert!(row[..i].iter().all(|other| other.color != cut.color));
            }
        }
    }

    #[test]
    fn explicit_layers_replace_defaults_without_erasing_the_others() {
        for (input, expected) in [
            (
                json!({"garments":["vest"]}),
                vec![LeatherBoots, Trousers, Shirt, Vest],
            ),
            (
                json!({"garments":["vest","tShirt"]}),
                vec![Sneakers, Trousers, TShirt, Vest],
            ),
            (
                json!({"role":"guard"}),
                vec![LeatherBoots, Trousers, LongCoat, WideBelt, Breastplate],
            ),
        ] {
            let row = resolve(input).unwrap();
            assert_eq!(row.iter().map(|c| c.name).collect::<Vec<_>>(), expected);
        }
        let row = resolve(json!({"role":"pedestrian","garments":[{"name":"shorts","length":0.1}]}))
            .unwrap();
        assert_eq!(
            row.iter().map(|c| c.name).collect::<Vec<_>>(),
            [Sneakers, Shorts, TShirt]
        );
        assert_eq!(row[1].length, Some(0.1));
        assert_eq!(row[2].fabric.as_deref(), Some("jersey"));
        let row = resolve(json!({"role":"guard","garments":["barefoot","belt",{"name":"breastplate","color":[0.3,0.2,0.1]},{"name":"jacket","color":[0.1,0.2,0.3],"fabric":"silk","length":1.5,"sleeve":0}]})).unwrap();
        assert_eq!(
            row.iter().map(|c| c.name).collect::<Vec<_>>(),
            [Trousers, Jacket, Belt, Breastplate]
        );
        assert_eq!(row[3].color, [0.3, 0.2, 0.1]);
        assert_eq!(row[1].color, [0.1, 0.2, 0.3]);
        assert_eq!(row[1].fabric.as_deref(), Some("silk"));
        assert_eq!((row[1].length, row[1].sleeve), (Some(1.5), Some(0.0)));
    }

    #[test]
    fn errors_identify_the_conflicting_choices_and_only_offer_available_cuts() {
        let err = resolve(json!({"garments":["longCot"]})).unwrap_err();
        assert!(
            err.contains("longCoat") && err.contains("barefoot") && !err.contains("dress"),
            "{err}"
        );
        for (choices, clues) in [
            (
                json!(["jacket", "longCoat"]),
                ["jacket", "longCoat", "garments[1]"],
            ),
            (
                json!(["barefoot", "sneakers"]),
                ["barefoot", "sneakers", "garments[0]"],
            ),
            (
                json!([{"name":"belt","fabric":"silk"}]),
                ["belt", "fabric", "width"],
            ),
            (
                json!([{"name":"jeans","length":1.01}]),
                ["jeans", "length", "1.01"],
            ),
            (
                json!([{"name":"wideBelt","width":0.024}]),
                ["wideBelt", "width", "0.025"],
            ),
        ] {
            let err = resolve(json!({"garments":choices})).unwrap_err();
            assert!(clues.iter().all(|c| err.contains(c)), "{err}");
        }
    }
}
