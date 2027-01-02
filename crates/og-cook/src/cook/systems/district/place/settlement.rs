//! A place of several buildings: each a place's own, tried in its own frame as
//! one alone is and then stood where its street ([`super::town`]) or village
//! ([`super::village`]) has it; and all of them share one navmesh, one table of
//! spots and one count of door links. A building's walls and doors are always
//! there; what stands in its rooms is an og.StreamCell's, there while someone
//! is near.
use super::outhouse::{Open, Outhouse};
use super::*;
use crate::cook::systems::district::texts;

impl Move {
    /// A building's own spots where it stands: with its name before their
    /// ids, on `street`, their links after `links` others. Where one starts
    /// before it is not where one starts on the street.
    pub fn spots(self, own: Spots, name: &str, street: &str, links: u32, all: &mut Spots) {
        for mut row in own.rows {
            if row["id"] == "start" {
                continue;
            }
            row["id"] = json!(format!("{name}/{}", row["id"].as_str().expect("an id")));
            let v = &mut row["values"];
            let at: [f64; 3] = std::array::from_fn(|k| v["position"][k].as_f64().expect("metres"));
            v["position"] = json!(self.of(at.into()).to_array());
            v["yaw"] = json!(v["yaw"].as_f64().unwrap_or(0.0) + self.yaw);
            v["street"] = json!(street);
            if let Some(link) = v["link"].as_u64() {
                v["link"] = json!(link + u64::from(links));
            }
            all.rows.push(row);
        }
        for goal in own.reach.goals {
            all.reach.goals.push(navmesh::Goal {
                what: format!("{} in {name}", goal.what),
                at: (goal.at.iter())
                    .map(|p| self.of(p.as_dvec3()).as_vec3())
                    .collect(),
                slack: goal.slack,
            });
        }
    }
}

/// Where a building goes.
pub(super) struct Stands<'a> {
    pub name: String,
    /// The street its door is on.
    pub street: &'a str,
    pub seed: u64,
    pub to: Move,
    /// Metres of ground at its sides and behind it.
    pub yard: [f64; 2],
    pub look: Look,
    /// What is built by it, its porch aside.
    pub about: Vec<Outhouse>,
}

/// Metres out from a front its porch reaches.
pub(super) const PORCH: f64 = 1.7;

/// The porch over the front door of `made`, `size` metres: its back posts
/// are let into the wall.
fn before(made: &b::Built, size: [f64; 2]) -> Result<Outhouse, String> {
    const INTO: f64 = 0.06;
    let door = (made.doors.iter()).find(|d| d.rooms[1] == b::OUTSIDE);
    let at = door.ok_or("no front door fits its front")?.position;
    Ok(Outhouse {
        name: "porch",
        size: [2.3, PORCH + INTO],
        low: 2.32,
        angle: 20.0,
        open: Open {
            front: true,
            back: true,
            sides: true,
        },
        at: DVec2::new(at.x, size[1] / 2.0 + (PORCH - INTO) / 2.0),
        yaw: 0.0,
    })
}

/// Buildings and what stands among them, as they are put up one by one.
pub(super) struct Settlement<'a> {
    pub rel: &'a str,
    seed: u32,
    /// Metres from a building within which its rooms' things are there.
    near: f64,
    /// Where the navmesh of them all counts its cells from.
    corner: DVec3,
    /// How far all of it is moved once it stands.
    pub to: DVec3,
    /// What they are drawn in.
    pub form: Form,
    pub stand: Stand<'a>,
    pub entities: Vec<Value>,
    pub spots: Spots,
    pub warnings: Vec<String>,
    /// Before each front door.
    pub doors: Vec<DVec2>,
    /// What stands outdoors: its kit, its kind there, its place and how it is
    /// drawn out.
    pub outside: Vec<(usize, usize, Move, DVec3)>,
    pub kits: Vec<((String, u64), Kit)>,
    scenes: Vec<(String, SceneInput)>,
}

impl<'a> Settlement<'a> {
    pub fn new(
        rel: &'a str,
        d: &PlaceInput,
        stand: Stand<'a>,
        corner: DVec3,
        spots: Spots,
        form: Form,
    ) -> Self {
        Settlement {
            rel,
            seed: d.seed.unwrap_or(0),
            near: (d.plan.as_ref()).and_then(|p| p.interiors).unwrap_or(14.0),
            corner,
            to: DVec3::ZERO,
            form,
            stand,
            entities: Vec::new(),
            spots,
            warnings: Vec::new(),
            doors: Vec::new(),
            outside: Vec::new(),
            kits: Vec::new(),
            scenes: Vec::new(),
        }
    }

    /// The kit of things made so, by its number.
    pub fn kit(&mut self, make: Make, density: f64) -> Result<usize, String> {
        let how = (format!("{make:?}"), density.to_bits());
        if let Some(at) = self.kits.iter().position(|(h, _)| *h == how) {
            return Ok(at);
        }
        let tag = match self.kits.len() {
            0 => String::new(),
            n => format!("kit-{}-", n + 1),
        };
        let kit = Kit::new(make, self.seed, density, self.stand.lit, &tag)?;
        self.kits.push((how, kit));
        Ok(self.kits.len() - 1)
    }

    /// What stands outdoors is of the first building's making.
    pub fn first(&self) -> Result<&Kit, String> {
        Ok(&self.kits.first().ok_or("no building stands in it")?.1)
    }

    /// Puts up a building of `kind`, `size` metres.
    pub fn raise(&mut self, kind: &Building, size: [f64; 2], at: Stands<'_>) -> Result<(), String> {
        let Stands {
            name,
            street,
            seed,
            to,
            yard,
            look,
            mut about,
        } = at;
        let mut w = uses::wanted(kind, size, yard, look);
        let own = self.kit(w.make, w.density)?;
        let kit = &self.kits[own].1;
        let house = format!("{}/{name}", self.rel);
        let asked = kind.storeys.is_some();
        let among = Some((to, self.corner));
        let ((desc, mut made, spots), warning) =
            settle_down(&mut w, kit, seed as u32, &house, asked, among, self.form)
                .map_err(|e| format!("{name}: {e}"))?;
        (self.warnings).extend(warning.map(|e| format!("{name}: {e}")));
        // Of wood, as all that is built on to it is.
        for (label, _) in made.parts.iter_mut().filter(|p| p.0 == "canopy") {
            *label = "frame".into();
        }
        let front = to.of(spots.reach.start.as_dvec3());
        self.doors.push(DVec2::new(front.x, front.z));
        let links = self.stand.raiser.link;
        to.spots(spots, &name, street, links, &mut self.spots);
        for l in dress::front(&w, kit, &made, seed) {
            let place = Move {
                to: to.of(l.position),
                yaw: to.yaw + l.yaw,
            };
            self.outside.push((own, l.kind, place, DVec3::ONE));
        }
        let id = format!("{}#{name}", self.rel);
        let (mut entity, inside) =
            (self.stand).building([&id, &house, &house], (&w, kit), (&desc, &made))?;
        let turn = to.turn().as_quat().to_array();
        entity["components"]["og.Transform"] = json!({
            "position": to.of(DVec3::Y * made.floor).as_vec3().to_array(), "quaternion": turn,
        });
        self.entities.push(entity);
        if look.porch {
            about.push(before(&made, size)?);
        }
        for o in &about {
            let (desc, made) = o.build(desc.seed as u32, self.form)?;
            let (id, name) = (format!("{id}-{}", o.name), format!("{house}/{}", o.name));
            let there = o.stands(to);
            let at = there.of(DVec3::Y * made.floor);
            let (mut entity, _) =
                (self.stand.raiser).entity(&desc, &made, &id, &name, at, o.name)?;
            entity["components"]["og.Transform"]["quaternion"] =
                json!(there.turn().as_quat().to_array());
            self.entities.push(entity);
        }
        let size = DVec3::new(size[0], 2.0 * made.top, size[1]);
        self.rooms(&name, inside, to, size)
    }

    /// The rooms of building `name`, `size` metres about the foot of it at
    /// `to`, and all that is `inside`: there while someone is near.
    pub fn rooms(
        &mut self,
        name: &str,
        inside: Vec<Value>,
        to: Move,
        size: DVec3,
    ) -> Result<(), String> {
        let (house, id) = (
            format!("{}/{name}", self.rel),
            format!("{}#{name}", self.rel),
        );
        let rooms = format!("{id}#rooms");
        let mut scene = scene_of(inside)?;
        let beams = (self.stand.raiser.models.iter())
            .map(|(m, _)| m)
            .filter(|m| m.starts_with(&format!("{id}#beams-")));
        let group = og_core::hash::hash_bytes(self.rel.as_bytes()) as u32;
        scene.streams = serde_json::from_value(json!({
            format!("place-{group:08x}-{name}"): {
                "assets": beams.map(|m| json!({"$ogRef": m})).collect::<Vec<_>>(),
                "trigger": {"kind": "cell"},
            },
        }))
        .map_err(|e| format!("its scene: {e}"))?;
        self.scenes.push((rooms.clone(), scene));
        let cell = texts::cell(
            &format!("{house}/rooms"),
            &rooms,
            (to.to, to.turn()),
            size,
            self.near,
        );
        (self.entities).push(serde_json::to_value(cell).map_err(|e| e.to_string())?);
        Ok(())
    }

    /// All of it, with what stands outdoors and what one does there, on
    /// `street`.
    pub fn finish(mut self, street: &str) -> Result<Output, String> {
        let outside = (self.outside.iter())
            .map(|(kit, kind, place, scale)| (&self.kits[*kit].1.0[*kind], (*place, *scale)));
        for (name, thing, (place, scale)) in numbered(outside) {
            let id = format!("{}/{name}", self.rel);
            let mut entity = self.stand.thing(&id, thing, place.to, place.yaw);
            if scale != DVec3::ONE {
                entity["components"]["og.Transform"]["scale"] = json!(scale.to_array());
            }
            self.entities.push(entity);
            for (n, u) in thing.uses.iter().enumerate() {
                let stands = place.of(DVec3::new(u.at[0], 0.0, u.at[1]));
                self.spots
                    .rows
                    .push(json!({"id": format!("{name}-{}", n + 1), "values": {
                        "kind": u.does.kind, "role": u.does.role, "use": u.does.r#use,
                        "position": stands.to_array(), "yaw": place.yaw + u.turn, "street": street,
                    }}));
                self.spots.reach.goals.push(navmesh::Goal {
                    what: format!("where one can {} at {name}", u.does.r#use),
                    at: vec![stands.as_vec3()],
                    slack: 0.7,
                });
            }
        }
        let move_on = |p: &mut Value| {
            let at: [f64; 3] = std::array::from_fn(|k| p[k].as_f64().unwrap_or(0.0));
            *p = json!((DVec3::from(at) + self.to).to_array());
        };
        if self.to != DVec3::ZERO {
            for e in &mut self.entities {
                move_on(&mut e["components"]["og.Transform"]["position"]);
            }
            for row in &mut self.spots.rows {
                move_on(&mut row["values"]["position"]);
            }
            let reach = &mut self.spots.reach;
            let goals = reach.goals.iter_mut().flat_map(|g| &mut g.at);
            for p in goals.chain([&mut reach.start]) {
                *p = (p.as_dvec3() + self.to).as_vec3();
            }
        }
        let mut out = self
            .stand
            .finish(self.entities, self.spots, self.warnings)?;
        out.scenes = self.scenes;
        Ok(out)
    }
}
