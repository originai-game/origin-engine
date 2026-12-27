//! A stand of plants through the years: seedlings arrive where their kind
//! can live, grow by the light their taller neighbours leave them, are
//! shaded out, age and die, and what falls or is felled lets light in for
//! the next.
//!
//! Every step decides each plant and each seedling from the stand as the
//! step before left it, never from one decided in the same step, and draws
//! from the plant's own identity. So the order they are held in does not
//! show, a stand asked for at two ages is the same stand, and what a plant
//! does depends only on what stood within [`reach`] of it.

use crate::edit::Shape;
use crate::place::{Ground, Placed};
use og_core::glam::{Quat, Vec3};
use og_core::hash::{mix64, unit24_of64};
use og_core::math::{exp, quat_from_axis_angle, quat_from_rotation_arc, smoothstep};
use std::collections::BTreeMap;

/// What a plant is drawn as from one size up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form {
    /// The share of its full size it takes this form at.
    pub from: f32,
    pub kind: u16,
    /// The share of full size its model is drawn at.
    pub size: f32,
}

/// One kind of plant.
#[derive(Clone, Debug, PartialEq)]
pub struct Species {
    /// What it is drawn as, smallest first.
    pub forms: Vec<Form>,
    /// What it leaves: dead on its feet, lying, cut.
    pub snag: Option<u16>,
    pub log: Option<u16>,
    pub stump: Option<u16>,
    pub tags: u32,
    /// The field (0 to 1) of how well it does at a place; `None`: anywhere.
    pub habitat: Option<usize>,
    /// Its crown's radius full grown (m).
    pub crown: f32,
    /// How tall it is full grown, against the others.
    pub height: f32,
    /// Years to half its full size in the open, and the years it lives.
    pub growth: f32,
    pub life: f32,
    /// How well it does in shade, 0 to 1.
    pub shade: f32,
    /// Seedlings a year on 100 m² of bare ground at its best, the share of
    /// them that need no parent near, and how far a parent's seeds fall.
    pub seeds: f32,
    pub arrival: f32,
    pub spread: f32,
    /// Full grown: its least and largest scale; how it stands.
    pub scale: [f32; 2],
    pub align: f32,
    pub tilt: f32,
    pub sink: f32,
}

/// How a disturbance leaves what it kills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaves {
    /// Dead, on its feet.
    Standing,
    /// Lying where it fell.
    Fallen,
    /// Cut and carried off.
    Stumps,
    Nothing,
}

/// A felling, a storm, a fire, a herd: once, in `year`.
#[derive(Clone, Debug, PartialEq)]
pub struct Disturbance {
    pub year: f32,
    /// Where; `None`: everywhere.
    pub area: Option<Shape>,
    /// The share of what it reaches that it kills.
    pub share: f32,
    /// The shares of full size it takes, from and to.
    pub sizes: [f32; 2],
    /// The species it takes; none: all.
    pub species: Vec<u32>,
    pub leaves: Leaves,
    /// The heading a storm lays them, about +Y from +Z towards +X (rad);
    /// `None`: any way.
    pub heading: Option<f32>,
}

/// How a stand is run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub seed: u32,
    pub years: f32,
    /// Years a step takes.
    pub step: f32,
    /// Years dead wood takes to go.
    pub decay: f32,
}

/// A plant of the stand, alive or not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plant {
    pub placed: Placed,
    pub species: u32,
    /// Years since it came up; of a dead one, when it died.
    pub age: f32,
    /// Its size as a share of its full one.
    pub size: f32,
    /// The light that reaches it, 0 to 1.
    pub light: f32,
    /// Years since it died; `None`: it lives.
    pub dead: Option<f32>,
    /// How far its trunk lies along the ground from where it stood (m); 0:
    /// it stands, or its stump does.
    pub lies: f32,
}

impl Plant {
    /// Where it touches the ground, along world x and z: its foot, and every
    /// half metre of a trunk that lies.
    pub fn over(&self) -> impl Iterator<Item = [f64; 2]> + use<> {
        let way = Quat::from_array(self.placed.rotation) * Vec3::Y;
        let [x, _, z] = self.placed.at;
        let steps = (2.0 * self.lies).ceil() as u32;
        let far = f64::from(self.lies) / f64::from(steps.max(1));
        (0..=steps).map(move |k| {
            let d = f64::from(k) * far;
            [x + d * f64::from(way.x), z + d * f64::from(way.z)]
        })
    }
}

/// The most plants a stand holds.
pub const MOST: usize = 1 << 20;
/// The side of the squares seedlings are drawn in (m).
const PLOT: f64 = 2.0;
/// Plants a task takes.
const GRAIN: usize = 512;

#[derive(Clone, Copy)]
struct Tree {
    id: u64,
    at: [f64; 2],
    species: u32,
    born: f32,
    size: f32,
    /// How well the ground suits it.
    good: f32,
    light: f32,
    /// Years it has gone short.
    short: f32,
    dead: Option<(f32, Leaves, Option<f32>)>,
}

/// Trees by squares fixed to the world, each square's by identity, so a
/// sum over neighbours adds in one order wherever it is taken.
struct Near {
    side: f64,
    cells: BTreeMap<[i64; 2], Vec<usize>>,
}

impl Near {
    fn new(trees: &[Tree], side: f64) -> Near {
        let mut cells: BTreeMap<[i64; 2], Vec<usize>> = BTreeMap::new();
        for (i, t) in trees.iter().enumerate().filter(|t| t.1.dead.is_none()) {
            let cell = t.at.map(|v| (v / side).floor() as i64);
            cells.entry(cell).or_default().push(i);
        }
        for cell in cells.values_mut() {
            cell.sort_by_key(|&i| trees[i].id);
        }
        Near { side, cells }
    }

    fn round(&self, at: [f64; 2]) -> impl Iterator<Item = usize> + '_ {
        let [x, z] = at.map(|v| (v / self.side).floor() as i64);
        (-1..=1)
            .flat_map(move |j| (-1..=1).map(move |i| [x + i, z + j]))
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .copied()
    }
}

fn unit(id: u64, k: u64) -> f32 {
    unit24_of64(mix64(id ^ k.wrapping_mul(0x9e37_79b9_7f4a_7c15)))
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f32 {
    let [x, z] = [a[0] - b[0], a[1] - b[1]];
    (x * x + z * z).sqrt() as f32
}

/// How far from a plant what it does depends on others, within the years.
pub fn reach(species: &[Species], s: &Stand) -> f64 {
    let widest = side(species);
    f64::from((s.years / s.step).ceil()) * widest
}

/// Squares wide enough that a plant's neighbours lie in the ones round it.
fn side(species: &[Species]) -> f64 {
    let far = |s: &Species| (1.5 * s.crown).max(2.0 * s.spread);
    f64::from(species.iter().map(far).fold(0.5, f32::max))
}

/// Runs the stand over `ground` from bare soil and answers the plants the
/// region owns, by the square each came up in.
pub fn grow(
    ground: &Ground,
    species: &[Species],
    disturbances: &[Disturbance],
    s: &Stand,
) -> Result<Vec<Plant>, String> {
    let region = ground.region;
    let lattice = ground.lattice;
    let lo = lattice.position(region.index(0, 0));
    let hi = lattice.position(region.index(region.columns() - 1, region.rows() - 1));
    let habitat = |k: u32, x: f64, z: f64| {
        let field = species[k as usize].habitat.map(|f| ground.fields[f]);
        field.map_or(1.0, |f| {
            crate::ground::clamped(&lattice, f, x, z).clamp(0.0, 1.0)
        })
    };
    let side = side(species);
    let mut trees: Vec<Tree> = Vec::new();
    // What a crown's shade leaves of the light `height` up at a place.
    let light = |trees: &[Tree], near: &Near, at: [f64; 2], height: f32, me: u64| {
        let mut light = 1.0f32;
        for i in near.round(at) {
            let t = &trees[i];
            let of = &species[t.species as usize];
            let (tall, crown) = (of.height * t.size, of.crown * t.size);
            let far = apart(t.at, at);
            if t.id == me || tall <= height || far >= 1.5 * crown {
                continue;
            }
            // Full under the crown, thinning past its edge; one barely
            // taller takes little.
            let under = 1.0 - smoothstep(0.6 * crown, 1.5 * crown, far);
            let over = smoothstep(0.0, 0.25, (tall - height) / tall);
            light *= 1.0 - 0.75 * under * over;
        }
        light
    };
    // How well it grows in that light: a tree of the open needs most of it.
    let thrives = |of: &Species, light: f32| {
        let need = 0.75 * (1.0 - of.shade);
        smoothstep(need - 0.2, need + 0.25, light)
    };
    let steps = (s.years / s.step).ceil() as u32;
    for n in 0..steps {
        let from = n as f32 * s.step;
        let until = if n + 1 < steps {
            (n + 1) as f32 * s.step
        } else {
            s.years
        };
        let dt = until - from;
        let near = Near::new(&trees, side);
        let old = &trees;
        let mut next: Vec<Tree> = og_lanes::map(og_lanes::Site::Worldgen, old, GRAIN, |t| {
            let mut t = *t;
            if t.dead.is_some() {
                return t;
            }
            let of = &species[t.species as usize];
            t.light = light(old, &near, t.at, of.height * t.size, t.id);
            let well = thrives(of, t.light) * (0.3 + 0.7 * t.good);
            t.size += (1.0 - t.size) * (1.0 - exp(-std::f32::consts::LN_2 * dt * well / of.growth));
            // It lives on what it has put by, a small one not for long.
            t.short = (t.short + dt * (1.0 - 2.0 * well)).max(0.0);
            let bears = (0.04 + 0.12 * t.size) * of.life * (0.6 + 0.8 * unit(t.id, 3));
            let age = from + dt - t.born;
            if age > of.life * (0.7 + 0.6 * unit(t.id, 4)) {
                let falls = unit(t.id, 5) < 0.5;
                let how = if falls {
                    Leaves::Fallen
                } else {
                    Leaves::Standing
                };
                t.dead = Some((from + dt, how, None));
            } else if t.short > bears {
                t.dead = Some((from + dt, Leaves::Standing, None));
            }
            t
        });
        let cells = |k: usize| {
            let first = (lo[k] / PLOT).floor() as i64;
            first..=(hi[k] / PLOT).floor() as i64
        };
        let columns = cells(0);
        let rows: Vec<i64> = cells(1).collect();
        let came = og_lanes::map(og_lanes::Site::Worldgen, &rows, 1, |&row| {
            let mut came = Vec::new();
            for column in columns.clone() {
                let plot = mix64(
                    mix64(column as u64 ^ mix64(row as u64) ^ u64::from(s.seed)) ^ u64::from(n),
                );
                for (k, of) in species.iter().enumerate() {
                    let draw = mix64(plot ^ (k as u64 + 1) << 40);
                    let most = of.seeds * dt * (PLOT * PLOT / 100.0) as f32;
                    for i in 0..(most + unit(draw, 0)).floor() as u64 {
                        let id = mix64(draw ^ (i + 1));
                        let at = [
                            (column as f64 + f64::from(unit(id, 1))) * PLOT,
                            (row as f64 + f64::from(unit(id, 2))) * PLOT,
                        ];
                        if (0..2).any(|k| at[k] < lo[k] || at[k] > hi[k]) {
                            continue;
                        }
                        let good = habitat(k as u32, at[0], at[1]);
                        let mut parents = 0.0f32;
                        let mut room = true;
                        for j in near.round(at) {
                            let t = &old[j];
                            let far = apart(t.at, at);
                            // Nothing comes up in another's stem.
                            room &= far > 0.12 * species[t.species as usize].crown * t.size;
                            if t.species == k as u32 && t.size > 0.5 && far < 2.0 * of.spread {
                                parents += exp(-far / of.spread.max(0.1));
                            }
                        }
                        let sown = of.arrival + (1.0 - of.arrival) * parents.min(1.0);
                        let lit = light(old, &near, at, 0.0, id);
                        let takes = good * sown * thrives(of, lit);
                        if room && unit(id, 6) < takes {
                            came.push(Tree {
                                id,
                                at,
                                species: k as u32,
                                born: from + dt * unit(id, 7),
                                size: 0.01,
                                good,
                                light: lit,
                                short: 0.0,
                                dead: None,
                            });
                        }
                    }
                }
            }
            came
        });
        next.extend(came.into_iter().flatten());
        for (k, d) in disturbances.iter().enumerate() {
            // In the step that ends with its year, however many follow.
            if d.year <= from || d.year > until {
                continue;
            }
            for t in next.iter_mut().filter(|t| t.dead.is_none()) {
                let reached = (d.area.as_ref()).is_none_or(|a| a.distance(t.at[0], t.at[1]) <= 0.0)
                    && (d.sizes[0]..=d.sizes[1]).contains(&t.size)
                    && (d.species.is_empty() || d.species.contains(&t.species))
                    && t.born <= d.year;
                if reached && unit(t.id ^ mix64(k as u64 + 11), 8) < d.share {
                    t.dead = Some((d.year, d.leaves, d.heading));
                }
            }
        }
        // Dead wood goes in its own time, thin wood sooner.
        let now = from + dt;
        next.retain(|t| {
            t.dead.is_none_or(|(year, leaves, _)| {
                leaves != Leaves::Nothing && now - year < rots(s, t)
            })
        });
        if next.len() > MOST {
            return Err(format!(
                "over {MOST} plants after {now} years; sow fewer seeds or a smaller area"
            ));
        }
        trees = next;
    }
    let own_lo = lattice.position(region.start);
    let own_hi = lattice.position([
        region.start[0] + i64::from(region.size[0]) - 1,
        region.start[1] + i64::from(region.size[1]) - 1,
    ]);
    trees.retain(|t| (0..2).all(|k| t.at[k] >= own_lo[k] && t.at[k] < own_hi[k]));
    let order = |t: &Tree| {
        let [x, z] = t.at.map(|v| (v / PLOT).floor() as i64);
        (t.species, z, x, t.id)
    };
    trees.sort_by_key(order);
    Ok(trees
        .iter()
        .filter_map(|t| stand(ground, species, s, t))
        // A trunk that would lie where its kind cannot live, over a road or
        // in a river, has been cleared away.
        .filter(|p| p.lies == 0.0 || p.over().all(|[x, z]| habitat(p.species, x, z) > 0.0))
        .collect())
}

fn rots(s: &Stand, t: &Tree) -> f32 {
    s.decay * (0.1 + 0.9 * t.size) * (0.7 + 0.6 * unit(t.id, 9))
}

/// How it stands on the ground, if there is anything to draw.
fn stand(ground: &Ground, species: &[Species], s: &Stand, t: &Tree) -> Option<Plant> {
    let of = &species[t.species as usize];
    let whole = |kind: Option<u16>| kind.map(|k| (k, 1.0));
    let (kind, drawn) = match t.dead {
        None => {
            let grown = of.forms.iter().rev().find(|f| t.size >= f.from);
            grown.or(of.forms.first()).map(|f| (f.kind, f.size))
        }
        Some((_, Leaves::Standing, _)) => whole(of.snag),
        Some((_, Leaves::Fallen, _)) => whole(of.log.or(of.snag)),
        Some((_, Leaves::Stumps, _)) => whole(of.stump),
        Some((_, Leaves::Nothing, _)) => None,
    }?;
    let full = of.scale[0] + (of.scale[1] - of.scale[0]) * unit(t.id, 10);
    let scale = full * t.size;
    let [x, z] = t.at;
    let (height, normal) = ground.height.map_or((0.0, Vec3::Y), |h| {
        let at = |x, z| crate::ground::clamped(&ground.lattice, h, x, z);
        let [dx, dz] = ground.lattice.spacing;
        let run = |a: f32, b: f32, d: f64| (a - b) / (2.0 * d) as f32;
        let slope = Vec3::new(
            run(at(x - dx, z), at(x + dx, z), dx),
            1.0,
            run(at(x, z - dz), at(x, z + dz), dz),
        );
        (at(x, z), slope.normalize())
    });
    let turn = quat_from_axis_angle(Vec3::Y, std::f32::consts::TAU * unit(t.id, 11));
    let lies = matches!(t.dead, Some((_, Leaves::Fallen, _)));
    let rotation = if lies {
        // Along the ground, the way the storm blew.
        let heading = (t.dead.and_then(|d| d.2)).unwrap_or(std::f32::consts::TAU * unit(t.id, 12));
        let heading = heading + 0.5 * (unit(t.id, 13) - 0.5);
        let (sin, cos) = og_core::math::sin_cos(heading);
        let way = Vec3::new(sin, 0.0, cos);
        let along = (way - normal * way.dot(normal)).normalize_or(way);
        quat_from_rotation_arc(Vec3::Y, along) * turn
    } else {
        let up = Vec3::Y.lerp(normal, of.align).normalize_or(Vec3::Y);
        let (sin, cos) = og_core::math::sin_cos(std::f32::consts::TAU * unit(t.id, 14));
        let lean = quat_from_axis_angle(Vec3::new(cos, 0.0, sin), of.tilt * unit(t.id, 15));
        quat_from_rotation_arc(Vec3::Y, up) * lean * turn
    };
    let rotation: Quat = rotation.normalize();
    let steep = (1.0 / (normal.y * normal.y).max(0.01) - 1.0).sqrt();
    let sunk = if lies {
        0.0
    } else {
        of.sink * scale * (1.0 + steep)
    };
    let died = t.dead.map(|d| d.0);
    Some(Plant {
        placed: Placed {
            at: [x, f64::from(height - sunk), z],
            rotation: rotation.to_array(),
            // Its model may be of a smaller plant than a grown one.
            scale: [scale / drawn; 3],
            kind,
            tags: of.tags,
        },
        species: t.species,
        age: died.unwrap_or(s.years) - t.born,
        size: t.size,
        light: t.light,
        dead: died.map(|year| s.years - year),
        lies: if lies { of.height * scale } else { 0.0 },
    })
}
