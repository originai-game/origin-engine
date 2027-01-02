//! `og.procgen.prop`: og-shape's props over the wire, and what each stuff
//! they are of looks like.

use og_api::wire::{self, SurfaceDesc, SurfacePattern};
use og_core::glam::{DVec3, Vec2, Vec3};
use og_core::math::double::to_radians;
use og_shape::generators::prop::{
    self as shape, BackShape, Bay, Cell, Fill, Goods, Kind, LegShape, Made, Make, Outline, Prop,
    Shape, Use, stuff::Stuff,
};

/// Candela to the frame's unit of light (og.PointLight.intensity).
pub const CANDELA: f64 = 1.0 / 28571.0;

/// One enum as another with the same variants.
macro_rules! same {
    ($name:ident: $from:ty => $to:ty { $($v:ident)* }) => {
        fn $name(v: $from) -> $to {
            match v { $(<$from>::$v => <$to>::$v,)* }
        }
    };
}
same!(kind: wire::PropKind => Kind {
    Table Desk Chair Armchair Stool Bench Sofa Bed Cabinet Wardrobe Drawers Shelf Counter Chest
    Crate Barrel Bucket Basket Sack Jar Bottle Plate Bowl Mug Jug Pot Pan Book Candlestick Lamp
    FloorLamp Pendant Chandelier Lantern Sconce Stove Hearth Rug Mirror StreetLamp Sign Signpost
    NoticeBoard Stall Fence Gate Bollard Well Cart Bin Mailbox Planter Hydrant Trough Ladder
    Sedan Hatchback Van Truck Sword Dagger Axe Mace Spear Staff Bow Crossbow Arrow Shield Pistol
    Rifle Cannon Rowboat Motorboat Sailboat Ship Freighter Fascia Awning WindowBox
    Shutters Gutter Downpipe Letterbox WallLamp Clothesline
});
same!(make: wire::PropMake => Make { Rustic Country Classic Industrial Modern });
same!(goods: wire::PropGoods => Goods { Mixed Books Jars Bottles Crockery Boxes Produce });
same!(fill: wire::PropFill => Fill { Open Door Doors Glass Drawer Panel });
same!(stuff: wire::PropStuff => Stuff {
    Pine Oak Walnut Mahogany Weathered Painted Iron Steel Brass Copper Enamel Lacquer Stone Marble
    Concrete Brick Ceramic Clay Glass Mirror Leather Cloth Canvas Wicker Rope Rubber Plastic Paper
    Light Coachwork Tinted Foliage
});
same!(stuff_out: Stuff => wire::PropStuff {
    Pine Oak Walnut Mahogany Weathered Painted Iron Steel Brass Copper Enamel Lacquer Stone Marble
    Concrete Brick Ceramic Clay Glass Mirror Leather Cloth Canvas Wicker Rope Rubber Plastic Paper
    Light Coachwork Tinted Foliage
});
same!(purpose: Use => wire::PropUse { Sit Lie Put Hold Stand Emit Mount Strike });

fn legs(v: wire::PropLegShape) -> Option<LegShape> {
    use wire::PropLegShape as W;
    Some(match v {
        W::Auto => return None,
        W::Square => LegShape::Square,
        W::Taper => LegShape::Taper,
        W::Turned => LegShape::Turned,
        W::Round => LegShape::Round,
        W::Splayed => LegShape::Splayed,
        W::Trestle => LegShape::Trestle,
        W::Slab => LegShape::Slab,
        W::Pedestal => LegShape::Pedestal,
        W::Cross => LegShape::Cross,
        W::Sled => LegShape::Sled,
    })
}

fn back(v: wire::PropBackShape) -> Option<BackShape> {
    use wire::PropBackShape as W;
    Some(match v {
        W::Auto => return None,
        W::None => BackShape::None,
        W::Ladder => BackShape::Ladder,
        W::Spindles => BackShape::Spindles,
        W::Splat => BackShape::Splat,
        W::Panel => BackShape::Panel,
        W::Padded => BackShape::Padded,
        W::Cross => BackShape::Cross,
    })
}

fn outline(v: wire::PropOutline) -> Option<Outline> {
    use wire::PropOutline as W;
    Some(match v {
        W::Auto => return None,
        W::Rect => Outline::Rect,
        W::Round => Outline::Round,
        W::Oval => Outline::Oval,
        W::Octagon => Outline::Octagon,
        W::Pointed => Outline::Pointed,
    })
}

/// One enum as another with the same variants, but for `Auto`: none.
macro_rules! drawn {
    ($name:ident: $from:ty => $to:ty { $($v:ident)* }) => {
        fn $name(v: $from) -> Option<$to> {
            Some(match v {
                <$from>::Auto => return None,
                $(<$from>::$v => <$to>::$v,)*
            })
        }
    };
}
drawn!(blade: wire::PropBlade => shape::Blade { Straight Leaf Curved Broad Needle });
drawn!(guard: wire::PropGuard => shape::Guard { None Cross Disc Basket });
drawn!(head: wire::PropHead => shape::Head {
    Single Double Bearded Flanged Spiked Ball Hammer Leaf Barbed Trident Halberd Crook Orb Knob
});
drawn!(action: wire::PropAction => shape::Action {
    Flintlock BreakOpen Lever Bolt Pump Revolver SelfLoading
});
drawn!(sight: wire::PropSight => shape::Sight { None Iron Dot Scope });
drawn!(stern: wire::PropStern => shape::Stern { Pointed Transom Castle });

/// A described prop as og-shape makes it.
pub fn prop_desc(d: wire::PropDesc) -> Prop {
    Prop {
        kind: kind(d.kind),
        make: make(d.make),
        size: d.size.as_dvec3(),
        seed: d.seed,
        variation: d.variation,
        wear: d.wear,
        detail: d.detail,
        least: 0.0,
        form: og_core::form::Form::LIFE,
        open: d.open,
        filled: d.filled,
        goods: goods(d.goods),
        count: d.count,
        legs: shape::Legs {
            shape: legs(d.legs.shape),
            thickness: d.legs.thickness,
            rails: d.legs.rails,
        },
        back: shape::Back {
            shape: back(d.back.shape),
            lean: d.back.lean.map(to_radians),
            count: d.back.count,
        },
        top: shape::Top {
            outline: outline(d.top.outline),
            thickness: d.top.thickness,
            overhang: d.top.overhang,
            boards: d.top.boards,
        },
        arms: d.arms,
        padding: d.padding,
        bays: d
            .bays
            .into_iter()
            .map(|b| Bay {
                share: b.share,
                cells: b
                    .cells
                    .into_iter()
                    .map(|c| Cell {
                        fill: fill(c.fill),
                        share: c.share,
                        shelves: c.shelves,
                    })
                    .collect(),
            })
            .collect(),
        weapon: shape::Weapon {
            blade: blade(d.weapon.blade),
            curve: d.weapon.curve.map(to_radians),
            guard: guard(d.weapon.guard),
            head: head(d.weapon.head),
            action: action(d.weapon.action),
            sight: sight(d.weapon.sight),
            grip: d.weapon.grip,
            barrel: d.weapon.barrel,
        },
        hull: shape::Hull {
            stern: stern(d.hull.stern),
            rake: d.hull.rake,
            draught: d.hull.draught,
            sails: d.hull.sails,
        },
        finishes: d
            .finishes
            .into_iter()
            .map(|f| shape::Wanted {
                slot: f.slot,
                stuff: f.stuff.map(stuff),
                color: f
                    .color
                    .map(|c| DVec3::new(c.r.into(), c.g.into(), c.b.into())),
            })
            .collect(),
    }
}

/// What a stuff looks like.
#[derive(Clone, Copy, Debug)]
pub struct StuffLook {
    /// Its own linear colour, white for a stuff that takes one.
    pub color: DVec3,
    pub roughness: f64,
    pub metalness: f64,
    pub opacity: f64,
    /// Light it gives off, times its colour.
    pub glow: f64,
    pub clearcoat: f64,
    /// Sprayed lacquer: StandardMaterialDesc.carPaint, whose finish it then has.
    pub car_paint: f64,
    /// Its texture: the pattern, one repeat in metres and its relief.
    pub texture: Option<(SurfacePattern, Vec2, f32)>,
    /// How knotty wood is; 1 for all else.
    pub knots: f32,
}

impl StuffLook {
    /// The texture's parameters, bleached and pitted when `old`, with how
    /// much paler than the stuff itself its colour is, for a vertex colour
    /// to go above 1.
    pub fn surface(&self, old: bool) -> Option<(SurfaceDesc, f64)> {
        let (pattern, size, relief) = self.texture?;
        let lift = 1.5_f64.min(0.9 / self.color.max_element());
        let c = (self.color * lift).as_vec3();
        let desc = SurfaceDesc {
            pattern,
            seed: 7,
            side: if pattern == SurfacePattern::Wood {
                1024
            } else {
                512
            },
            size,
            relief,
            color: color(c),
            weathering: if old { 0.6 } else { 0.12 },
            knots: self.knots,
            ..Default::default()
        };
        Some((desc, lift))
    }
}

pub fn stuff_look(s: Stuff) -> StuffLook {
    use SurfacePattern as P;
    let look = |r: f64, g: f64, b: f64, roughness: f64, metalness: f64| StuffLook {
        color: DVec3::new(r, g, b),
        roughness,
        metalness,
        opacity: 1.0,
        glow: 0.0,
        clearcoat: 0.0,
        car_paint: 0.0,
        texture: None,
        knots: 1.0,
    };
    let of = |pattern, x: f32, y: f32, relief: f32, l: StuffLook| StuffLook {
        texture: Some((pattern, Vec2::new(x, y), relief)),
        ..l
    };
    let made = match s {
        Stuff::Pine => of(P::Wood, 0.7, 1.4, 0.0008, look(0.42, 0.27, 0.135, 0.6, 0.0)),
        Stuff::Oak => of(
            P::Wood,
            0.6,
            1.2,
            0.001,
            look(0.27, 0.155, 0.072, 0.55, 0.0),
        ),
        Stuff::Walnut => of(
            P::Wood,
            0.6,
            1.2,
            0.0006,
            look(0.125, 0.063, 0.031, 0.42, 0.0),
        ),
        Stuff::Mahogany => of(
            P::Wood,
            0.6,
            1.2,
            0.0005,
            look(0.165, 0.052, 0.024, 0.38, 0.0),
        ),
        Stuff::Weathered => of(P::Wood, 0.6, 1.2, 0.0022, look(0.2, 0.17, 0.135, 0.85, 0.0)),
        Stuff::Painted => of(P::Wood, 0.7, 1.4, 0.0004, look(1.0, 1.0, 1.0, 0.55, 0.0)),
        Stuff::Iron => of(
            P::Metal,
            0.5,
            0.5,
            0.0012,
            look(0.085, 0.082, 0.08, 0.6, 0.8),
        ),
        Stuff::Steel => of(
            P::Metal,
            0.5,
            0.5,
            0.0002,
            look(0.52, 0.53, 0.54, 0.32, 1.0),
        ),
        Stuff::Brass => of(P::Metal, 0.4, 0.4, 0.0002, look(0.62, 0.42, 0.15, 0.3, 1.0)),
        Stuff::Copper => of(P::Metal, 0.4, 0.4, 0.0002, look(0.68, 0.33, 0.2, 0.32, 1.0)),
        Stuff::Enamel => StuffLook {
            clearcoat: 0.6,
            ..look(1.0, 1.0, 1.0, 0.4, 0.0)
        },
        Stuff::Lacquer => StuffLook {
            clearcoat: 0.8,
            ..look(1.0, 1.0, 1.0, 0.35, 0.0)
        },
        Stuff::Stone => of(
            P::Stone,
            1.0,
            1.0,
            0.006,
            look(0.27, 0.255, 0.225, 0.85, 0.0),
        ),
        Stuff::Marble => of(
            P::Marble,
            1.2,
            1.2,
            0.0003,
            look(0.62, 0.6, 0.56, 0.25, 0.0),
        ),
        Stuff::Concrete => of(
            P::Concrete,
            1.0,
            1.0,
            0.002,
            look(0.32, 0.31, 0.29, 0.85, 0.0),
        ),
        Stuff::Brick => of(P::Brick, 0.9, 0.6, 0.006, look(0.3, 0.105, 0.06, 0.85, 0.0)),
        Stuff::Ceramic => StuffLook {
            clearcoat: 0.7,
            ..look(1.0, 1.0, 1.0, 0.4, 0.0)
        },
        Stuff::Clay => of(P::Plaster, 0.6, 0.6, 0.001, look(0.4, 0.17, 0.09, 0.8, 0.0)),
        Stuff::Glass => StuffLook {
            opacity: 0.3,
            ..look(1.0, 1.0, 1.0, 0.06, 0.0)
        },
        Stuff::Mirror => look(0.88, 0.9, 0.9, 0.03, 1.0),
        Stuff::Leather => of(P::Leather, 0.3, 0.3, 0.0008, look(1.0, 1.0, 1.0, 0.45, 0.0)),
        Stuff::Cloth | Stuff::Foliage => {
            of(P::Cloth, 0.06, 0.06, 0.0005, look(1.0, 1.0, 1.0, 0.9, 0.0))
        }
        Stuff::Canvas => of(P::Cloth, 0.12, 0.12, 0.001, look(1.0, 1.0, 1.0, 0.92, 0.0)),
        Stuff::Wicker => of(
            P::Wood,
            0.2,
            0.4,
            0.0006,
            look(0.36, 0.235, 0.105, 0.65, 0.0),
        ),
        Stuff::Rope => of(
            P::Cloth,
            0.03,
            0.03,
            0.0008,
            look(0.36, 0.265, 0.145, 0.9, 0.0),
        ),
        Stuff::Rubber => look(0.028, 0.028, 0.028, 0.8, 0.0),
        Stuff::Plastic => look(1.0, 1.0, 1.0, 0.45, 0.0),
        Stuff::Paper => look(1.0, 1.0, 1.0, 0.9, 0.0),
        Stuff::Coachwork => StuffLook {
            clearcoat: 1.0,
            car_paint: 1.0,
            ..look(1.0, 1.0, 1.0, 0.4, 0.5)
        },
        Stuff::Tinted => StuffLook {
            opacity: 0.6,
            ..look(1.0, 1.0, 1.0, 0.04, 0.0)
        },
        Stuff::Light => StuffLook {
            glow: 0.6,
            ..look(1.0, 1.0, 1.0, 0.6, 0.0)
        },
    };
    // A joiner picks timber with few knots; a plank is as it was sawn.
    let knots = match s {
        Stuff::Pine | Stuff::Weathered => 0.4,
        Stuff::Oak | Stuff::Walnut | Stuff::Mahogany | Stuff::Painted | Stuff::Wicker => 0.0,
        _ => 1.0,
    };
    StuffLook { knots, ..made }
}

fn color(c: Vec3) -> wire::Color {
    wire::Color {
        r: c.x,
        g: c.y,
        b: c.z,
    }
}

fn on(v: Option<usize>) -> i32 {
    v.map_or(-1, |i| i as i32)
}

pub fn og_procgen_prop(desc: Option<&[u8]>) -> Result<wire::PropResult, String> {
    let m: Made = shape::prop(&prop_desc(wire::decode(desc, "desc")?))?;
    Ok(wire::PropResult {
        parts: m
            .parts
            .into_iter()
            .map(|p| wire::PropPart {
                slot: p.slot.into(),
                on: on(p.on),
                positions: p.mesh.positions.as_flattened().to_vec(),
                normals: p.mesh.normals.as_flattened().to_vec(),
                uvs: p.mesh.uvs.as_flattened().to_vec(),
                colors: p.mesh.colors.as_flattened().to_vec(),
                indices: p.mesh.indices,
            })
            .collect(),
        finishes: m
            .finishes
            .iter()
            .map(|f| {
                let l = stuff_look(f.stuff);
                let c = l.color * f.color;
                wire::PropSurface {
                    slot: f.slot.into(),
                    stuff: stuff_out(f.stuff),
                    color: color(c.as_vec3()),
                    roughness: l.roughness as f32,
                    metalness: l.metalness as f32,
                    opacity: l.opacity as f32,
                    car_paint: l.car_paint as f32,
                    emissive: color((c * l.glow).as_vec3()),
                }
            })
            .collect(),
        moves: m
            .moves
            .into_iter()
            .map(|v| wire::PropMove {
                name: v.name,
                slide: v.slide,
                pivot: v.pivot.as_vec3(),
                axis: v.axis.as_vec3(),
                reach: v.reach,
                like: on(v.like),
            })
            .collect(),
        spots: m
            .spots
            .into_iter()
            .map(|s| wire::PropSpot {
                name: s.name,
                purpose: purpose(s.kind),
                position: s.position.as_vec3(),
                quaternion: s.rotation.as_quat(),
                size: s.size.as_vec3(),
                on: on(s.on),
            })
            .collect(),
        colliders: m
            .solids
            .into_iter()
            .map(|s| {
                let c = s.collider;
                let (shape, size, radius, height) = match c.shape {
                    Shape::Box(size) => (wire::ColliderShape::Box, size.as_vec3(), 0.0, 0.0),
                    Shape::Cylinder(r, h) => (wire::ColliderShape::Cylinder, Vec3::ZERO, r, h),
                };
                wire::PropCollider {
                    shape,
                    size,
                    radius: radius as f32,
                    height: height as f32,
                    offset: c.position.as_vec3(),
                    quaternion: c.rotation.as_quat(),
                    density: s.density as f32,
                    on: on(s.on),
                }
            })
            .collect(),
        lamps: m
            .lamps
            .into_iter()
            .map(|l| wire::PropLamp {
                position: l.position.as_vec3(),
                aim: l.aim.map(|a| a.as_vec3()),
                color: color(l.color.as_vec3()),
                intensity: (l.candela * CANDELA) as f32,
                radius: l.radius as f32,
            })
            .collect(),
        width: m.size.x,
        depth: m.size.z,
        height: m.size.y,
        up: m.up,
        front: m.front,
        wheels: m.wheels.map(|w| wire::PropWheels {
            wheel_base: w.base,
            track: w.track,
            radius: w.radius,
        }),
        afloat: m.afloat.map(|a| wire::PropAfloat {
            waterline: a.waterline,
            water_density: a.density,
        }),
    })
}
