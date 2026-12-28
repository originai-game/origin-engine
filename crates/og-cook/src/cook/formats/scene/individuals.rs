//! How each of a scatter's copies of a plant differs from the next: which of
//! its individuals (`file.model` plant.variants) it is, and how tall, wide
//! and leant it stands (plant.variation). Which individual each of a
//! scatter's copies is. A copy takes one that grew where it stands: as tall
//! as the copy is large, as bare-stemmed as its neighbours are near. One
//! that leans is turned to the light and down the slope. What fits about as
//! well is drawn by the copy's own place, so moving one leaves the rest.
use super::Source;
use super::scatter::Placement;
use crate::cook::systems::terrain::Relief;
use glam::{DVec2, Quat, Vec2, Vec3, Vec3Swizzles};
use og_core::hash::{mix64, unit24_of64};
use og_core::math::{atan2, exp, ln, sin_cos};
use og_render_data::instances::Instance;
use og_shape::generators::plant::{Growth, Individual};
use std::collections::BTreeMap;

/// The plants of every model that grows one, by the model's id.
pub(crate) type Sets = BTreeMap<String, Vec<Individual>>;

pub(crate) fn sets(sources: &[Source]) -> Result<Sets, String> {
    let mut out = Sets::new();
    for s in sources.iter().filter(|s| !s.rel.contains('#')) {
        if let Some(m) = &s.authored_model {
            let set = m.set().map_err(|e| format!("{}: {e}", s.rel))?;
            if !set.is_empty() {
                out.insert(s.rel.clone(), set);
            }
        }
    }
    Ok(out)
}

/// A kind as drawn: the scatter's kind and the individual of its model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Drawn {
    pub kind: usize,
    pub individual: usize,
    /// Its stem's thickness and height against its set's first plant's.
    pub girth: f32,
    pub height: f32,
}

/// The sides a stem is shaded from.
const SIDES: usize = 4;

/// A tree that stands, and how tall.
struct Stem {
    at: Vec2,
    height: f32,
}

/// Stems by squares of `side` metres.
struct Wood {
    side: f32,
    stems: Vec<Stem>,
    cells: BTreeMap<[i32; 2], Vec<usize>>,
}

impl Wood {
    fn new(stems: Vec<Stem>) -> Self {
        let side = stems.iter().map(|s| s.height).fold(1.0, f32::max);
        let mut cells: BTreeMap<[i32; 2], Vec<usize>> = BTreeMap::new();
        for (i, s) in stems.iter().enumerate() {
            let cell = (s.at / side).floor().as_ivec2().to_array();
            cells.entry(cell).or_default().push(i);
        }
        Wood { side, stems, cells }
    }

    /// How open it is round a stem `height` tall at `at`, as
    /// [`Individual::open`] of a plant that clears its stem as fast as
    /// `clears` ([`Plant::clears`]), and the level way out of its neighbours'
    /// shade, 0 to 1 long.
    fn open(&self, at: Vec2, height: f32, clears: f32) -> (f32, Vec2) {
        let reach = height.min(self.side);
        let [cx, cy] = (at / self.side).floor().as_ivec2().to_array();
        // The nearest on each side: a stem with none on one stands at an edge.
        let mut near = [(reach, Vec2::ZERO); SIDES];
        for y in cy - 1..=cy + 1 {
            for x in cx - 1..=cx + 1 {
                for &i in self.cells.get(&[x, y]).into_iter().flatten() {
                    let s = &self.stems[i];
                    let to = s.at - at;
                    let d = to.length();
                    if d < 1e-3 || s.height < 0.5 * height {
                        continue;
                    }
                    let side = usize::from(to.x > 0.0) + 2 * usize::from(to.y > 0.0);
                    if d < near[side].0 {
                        near[side] = (d, to / d);
                    }
                }
            }
        }
        let share = 1.0 / SIDES as f32;
        let open = near.map(|(d, _)| 1.0 - exp(-clears * d / height));
        // Its limbs live as low as its lightest side lets them.
        let light = open.into_iter().fold(0.0, f32::max);
        let out = near.map(|(d, to)| to * (d / reach - 1.0));
        (
            0.5 * (light + share * open.iter().sum::<f32>()),
            out.iter().sum::<Vec2>().clamp_length_max(1.0),
        )
    }
}

/// `rotation` turned about its own up to bring its level heading, about +Y
/// from +Z towards +X, from what it is to `to`.
fn faced(rotation: Quat, to: f32) -> Quat {
    let ahead = rotation * Vec3::Z;
    rotation * Quat::from_rotation_y(to - atan2(ahead.x, ahead.z))
}

/// Gives every copy of `placed` whose kind's model grows a set (`models`,
/// by kind) its individual: `kind` counts on past the scatter's own for the
/// others, in the order answered.
pub(super) fn settle(
    placed: &mut Placement,
    models: &[Option<&Vec<Individual>>],
    relief: Option<&Relief>,
) -> Vec<Drawn> {
    let mut drawn: Vec<Drawn> = (0..models.len())
        .map(|kind| Drawn {
            kind,
            individual: 0,
            girth: 1.0,
            height: 1.0,
        })
        .collect();
    let mut first = vec![0; models.len()];
    for (kind, set) in models.iter().enumerate() {
        let Some(set) = set else { continue };
        first[kind] = drawn.len();
        let stem = |i: &Individual| i.plant.level[0].radius;
        drawn.extend(set.iter().enumerate().skip(1).map(|(individual, i)| Drawn {
            kind,
            individual,
            girth: (stem(i) / stem(&set[0]).max(1e-6)) as f32,
            height: i.height as f32,
        }));
    }
    // A tree's stem, in metres at a scale of 1; none for a bush or a fern.
    let stem = |kind: usize| {
        let p = &models.get(kind).copied().flatten()?[0].plant;
        (p.level[0].length >= 3.0 && p.growth != Growth::Rosette)
            .then_some(p.level[0].length as f32)
    };
    let mut wood = Vec::new();
    // A fallen trunk shades nothing and leans no way.
    let upright = |q: Quat| (q * Vec3::Y).y > 0.5;
    let mut stand = |kind: usize, at: Vec3, q: Quat, scale: Vec3| {
        if let Some(stem) = stem(kind).filter(|_| upright(q)) {
            wood.push(Stem {
                at: at.xz(),
                height: stem * scale.y,
            });
        }
    };
    for i in &placed.set.instances {
        stand(
            usize::from(i.kind),
            i.position.into(),
            i.rotation(),
            i.scale(),
        );
    }
    for (kind, at, q, scale) in &placed.entities {
        stand(*kind as usize, *at, *q, *scale);
    }
    let wood = Wood::new(wood);
    let pick = |kind: usize, at: Vec3, q: Quat, scale: Vec3| -> Option<(usize, Quat, Vec3)> {
        let set = models.get(kind).copied().flatten()?;
        let size = (scale.x * scale.y * scale.z).max(1e-9).cbrt();
        let round = stem(kind)
            .filter(|_| upright(q))
            .map(|h| wood.open(at.xz(), h * scale.y, set[0].plant.clears() as f32));
        let seed = mix64(
            (u64::from(at.x.to_bits()) << 32 | u64::from(at.z.to_bits())) ^ (kind as u64) << 17,
        );
        let mut best = (f32::INFINITY, 0);
        for (k, i) in set.iter().enumerate() {
            let tall = ln(size / i.height as f32) / 0.22;
            let shade = round.map_or(0.0, |(open, _)| (open - i.open as f32) / 0.14);
            // Drawn in proportion to how well each fits (Gumbel's trick).
            let u = unit24_of64(mix64(
                seed ^ (k as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15),
            ));
            let luck = -ln(-ln(u.clamp(1e-6, 1.0 - 1e-6)));
            let cost = 0.5 * (tall * tall + shade * shade) - luck;
            if cost < best.0 {
                best = (cost, k);
            }
        }
        let i = &set[best.1];
        let lean = i.plant.lean;
        let q = match round {
            Some((_, out)) if lean.crown > 0.0 || lean.sweep > 0.0 => {
                let fall = relief.map_or(Vec2::ZERO, |r| {
                    let n = r.normal(DVec2::new(f64::from(at.x), f64::from(at.z)));
                    Vec2::new(n.x as f32, n.z as f32) / (n.y as f32).max(0.1)
                });
                let way = out + 1.5 * fall;
                if way.length() > 0.12 {
                    let stray = 0.8 * (unit24_of64(mix64(seed ^ 0x51ed)) - 0.5);
                    faced(q, atan2(way.x, way.y) - lean.bearing as f32 + stray)
                } else {
                    q
                }
            }
            _ => q,
        };
        let kind = if best.1 == 0 {
            kind
        } else {
            first[kind] + best.1 - 1
        };
        let mut scale = scale / i.height as f32;
        let mut q = q;
        if upright(q) {
            // Each copy's own height, width and lean, from its place.
            let own = |k: u64| 2.0 * unit24_of64(mix64(seed ^ k)) - 1.0;
            let v = &set[0].plant.variation;
            let tall = 1.0 + v.height as f32 * own(0xa11);
            let wide = tall * (1.0 + v.crown as f32 * own(0xc20));
            scale *= Vec3::new(wide, tall, wide);
            let (sin, cos) = sin_cos(std::f32::consts::PI * own(0xbea));
            let by = v.lean as f32 * own(0x1ea).abs();
            q = Quat::from_axis_angle(Vec3::new(cos, 0.0, sin), by) * q;
        }
        Some((kind, q, scale))
    };
    for i in &mut placed.set.instances {
        let at = Vec3::from(i.position);
        if let Some((kind, q, scale)) = pick(usize::from(i.kind), at, i.rotation(), i.scale()) {
            *i = Instance::new(at, q, scale, kind as u16, i.tags);
        }
    }
    for (kind, at, q, scale) in &mut placed.entities {
        if let Some((k, turned, size)) = pick(*kind as usize, *at, *q, *scale) {
            (*kind, *q, *scale) = (k as u32, turned, size);
        }
    }
    drawn
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_render_data::instances::InstanceSet;
    use og_shape::generators::plant::{Kind, individual};

    /// A square wood of pines 5 m apart, 100 m a side, its set of six.
    fn wood(scale: impl Fn(f32) -> f32) -> (Vec<Individual>, Placement) {
        let mut p = Kind::Pine.plant().0;
        p.stand = 6.0;
        let set = (0..6).map(|at| individual(&p, at)).collect();
        let mut instances = Vec::new();
        for z in 0..21 {
            for x in 0..21 {
                let stray = |k: i32| ((x * 31 + z * 17 + k) * 53 % 97) as f32 / 97.0 - 0.5;
                let at = Vec3::new(
                    5.0 * x as f32 - 50.0 + stray(0),
                    0.0,
                    5.0 * z as f32 - 50.0 + stray(9),
                );
                let q = Quat::from_rotation_y((x * 7 + z * 3) as f32);
                instances.push(Instance::new(at, q, Vec3::splat(scale(at.x)), 0, 9));
            }
        }
        let placed = Placement {
            set: InstanceSet::new([0.0; 3], instances),
            entities: Vec::new(),
            outside: Vec::new(),
            holes: Vec::new(),
            gpu: Vec::new(),
        };
        (set, placed)
    }

    /// Ways this could fail: a wood draws one tree, a copy changes its size
    /// with its model, the edge is no more limbed than the heart, small
    /// copies are old trees shrunk, or trees at the edge lean into the wood.
    #[test]
    fn copies_take_the_individual_that_grew_where_they_stand() {
        let (set, mut placed) = wood(|x| if x < 0.0 { 1.0 } else { 0.5 });
        let before = placed.set.instances.clone();
        let drawn = settle(&mut placed, &[Some(&set)], None);
        assert_eq!(drawn.len(), 6);
        let of = |i: &Instance| drawn[usize::from(i.kind)].individual;
        let mut used = [0; 6];
        let (mut open, mut height) = ([0.0; 2], [0.0; 2]);
        let mut count = [0.0; 2];
        for (i, b) in placed.set.instances.iter().zip(&before) {
            assert_eq!((i.position, i.tags), (b.position, b.tags));
            used[of(i)] += 1;
            let whole = i.scale().y * set[of(i)].height as f32;
            assert!((whole / b.scale().y - 1.0).abs() < 0.201);
            let [x, _, z] = i.position;
            if x < -1.0 {
                let edge = usize::from(x < -47.5 || z.abs() > 47.5);
                open[edge] += set[of(i)].open;
                count[edge] += 1.0;
            }
            height[usize::from(x < 0.0)] += set[of(i)].height;
        }
        assert!(used.iter().filter(|n| **n > 8).count() >= 5, "{used:?}");
        assert!(
            open[1] / count[1] > open[0] / count[0] + 0.03,
            "{open:?} {count:?}"
        );
        assert!(height[0] / 231.0 < 0.85 * height[1] / 210.0, "{height:?}");
        let mut out = 0.0;
        for i in placed
            .set
            .instances
            .iter()
            .filter(|i| i.position[0] < -47.5)
        {
            let lean = set[of(i)].plant.lean;
            if lean.crown > 0.0 {
                let (sin, cos) = og_core::math::sin_cos(lean.bearing as f32);
                out -= (i.rotation() * Vec3::new(sin, 0.0, cos)).x;
                assert!((i.rotation() * Vec3::new(sin, 0.0, cos)).x < 0.0);
            }
        }
        assert!(out > 3.0, "{out}");
    }

    /// Ways this could fail: copies of one model stay alike, stray past the
    /// plant's variation, or move.
    #[test]
    fn copies_of_one_model_differ_by_its_variation() {
        let (mut set, placed) = wood(|_| 1.0);
        set.truncate(1);
        let settled = |set: &Vec<Individual>| {
            let (_, mut own) = wood(|_| 1.0);
            assert_eq!(settle(&mut own, &[Some(set)], None).len(), 1);
            own.set.instances
        };
        let grown = settled(&set);
        let spread = |f: &dyn Fn(&Instance) -> f32| {
            let v: Vec<f32> = grown.iter().map(f).collect();
            (
                v.iter().copied().fold(f32::MAX, f32::min),
                v.iter().copied().fold(f32::MIN, f32::max),
            )
        };
        let (low, high) = spread(&|i| i.scale().y);
        assert!(low > 0.799 && low < 0.83 && high < 1.201 && high > 1.17);
        let (slim, wide) = spread(&|i| i.scale().x / i.scale().y);
        assert!(slim > 0.819 && slim < 0.85 && wide < 1.181 && wide > 1.15);
        let (least, _) = spread(&|i| (i.rotation() * Vec3::Y).y);
        // The cosines of the 4 degrees a plant may lean, and of 3.4.
        assert!(least > 0.9974 && least < 0.9983, "{least}");
        for (i, b) in grown.iter().zip(&placed.set.instances) {
            assert_eq!((i.position, i.kind, i.tags), (b.position, b.kind, b.tags));
        }
        let v = &mut set[0].plant.variation;
        (v.height, v.crown, v.lean) = (0.0, 0.0, 0.0);
        for (i, b) in settled(&set).iter().zip(&placed.set.instances) {
            assert!(i.scale() == b.scale() && i.rotation().dot(b.rotation()).abs() > 0.999999);
        }
    }

    #[test]
    fn a_scatter_without_sets_is_as_placed() {
        let (_, mut placed) = wood(|_| 1.0);
        let before = placed.set.clone();
        assert_eq!(settle(&mut placed, &[None], None).len(), 1);
        assert_eq!(placed.set, before);
    }
}
