//! og.Weathered on what draws: every model and mesh of an entity that carries
//! it, or of one under it, shows what lies on it in place of the weather's.
use super::*;
use crate::host::wire::record;
use crate::present::geometry::Coat;

/// The frame's records, and whose each is.
pub(super) fn name(world: &World, rs: &mut RenderState, h: &mut Hierarchy) {
    rs.scene.objects.worn.clear();
    rs.worn_named.clear();
    // (An instance names its record in 16 bits: what comes after draws as the
    // weather leaves the place it stands.)
    let mut rows = read_rows::<record::Weathered>(world, rs.draw.weathered.as_ref());
    rows.truncate(usize::from(u16::MAX));
    for (e, w) in rows {
        let place = h.world_of(e);
        let y = place.w_axis.y;
        let worn = &mut rs.scene.objects.worn;
        worn.push(og_render::Worn {
            rain: w.rain,
            dipped: w.dipped,
            line: y + w.line,
            mud_line: y + w.mud_line,
            snow: w.snow,
            dust: w.dust,
            mud: w.mud,
            mud_wet: w.mud_wet,
            wheels: wheels(rs.draw.physics.as_ref(), e, place),
        });
        rs.worn_named.insert(e, worn.len() as u16);
    }
}

/// The wheels of `e` where it is drawn, `place`; none of what is no vehicle.
fn wheels(physics: Option<&og_physics::PhysicsSystem>, e: u64, place: Mat4) -> og_render::Wheels {
    let axles = physics.and_then(|p| p.vehicle_axles(og_ecs::Entity::from_bits(e)));
    axles.map_or_else(Default::default, |a| og_render::Wheels {
        rear: place.transform_point3(a.rear).to_array(),
        base: a.base,
        ahead: place
            .transform_vector3(Vec3::Z)
            .normalize_or(Vec3::Z)
            .to_array(),
        half_track: a.half_track,
        up: place
            .transform_vector3(Vec3::Y)
            .normalize_or(Vec3::Y)
            .to_array(),
        radius: a.radius,
    })
}

/// Which record `e` shows, its own or the nearest above it; 0: none.
pub(super) fn of(named: &IdMap<u64, u16>, h: &Hierarchy, e: u64) -> u16 {
    if named.is_empty() {
        return 0;
    }
    h.nearest(e, |x| named.get(&x).copied()).unwrap_or(0)
}

/// The coats of hair of what carries it (og.groom) take its water, each hair
/// by where it grows: they hang and gather by it from their next step on.
fn soak(rs: &mut RenderState, h: &Hierarchy, keys: &[(u64, u32)]) {
    let dry = |c: &Coat| c.groom.water().iter().all(|w| *w == 0.0);
    if rs.worn_named.is_empty() && rs.geo.grooms.values().all(dry) {
        return;
    }
    for (index, coat) in &mut rs.geo.grooms {
        let mesh = rs.geometries[*index];
        let objects = &rs.scene.objects;
        let mut drawn = objects.instances.iter().zip(keys);
        let worn = drawn
            .find(|(i, _)| i.mesh == mesh)
            .and_then(|(i, &(e, _))| {
                let n = usize::from(of(&rs.worn_named, h, e)).checked_sub(1)?;
                Some((i.transform, *objects.worn.get(n)?))
            });
        let wet = |root: Vec3| {
            let Some((at, w)) = worn else { return 0.0 };
            // (The water's line is a hand high, as on what it wets.)
            let under = (w.line - at.transform_point3(root).y) / 0.09 + 0.5;
            w.rain.max(w.dipped * under.clamp(0.0, 1.0))
        };
        if coat.groom.soak(wet) {
            rs.scene.set_strands(mesh, &coat.groom);
        }
    }
}

/// On the cloths and the soft bodies, the instances from `from` on, whose
/// `keys` these are: made anew each frame, after what is rigid.
pub(super) fn soft(rs: &mut RenderState, h: &Hierarchy, from: usize, keys: &[(u64, u32)]) {
    if rs.worn_named.is_empty() {
        return;
    }
    let made = rs.scene.objects.instances.iter_mut().skip(from);
    for (inst, &(e, _)) in made.zip(keys) {
        inst.fx.worn = of(&rs.worn_named, h, e);
    }
}

pub(super) fn apply(
    rs: &mut RenderState,
    h: &Hierarchy,
    keys: &[(u64, u32)],
    touched: &mut Vec<(u32, Touch)>,
) {
    soak(rs, h, keys);
    if rs.worn_named.is_empty() {
        return;
    }
    // What is static does not move out of the weather: it stays the place's.
    let objects = &mut rs.scene.objects;
    let fixed = objects.static_count.min(keys.len());
    for (i, &(e, _)) in keys.iter().enumerate().skip(fixed) {
        let Some(inst) = objects.instances.get_mut(i) else {
            break;
        };
        let worn = of(&rs.worn_named, h, e);
        if worn != 0 {
            inst.fx.worn = worn;
            touched.push((i as u32, (0, worn, 0)));
        }
    }
    let of_palette: IdMap<u32, u64> = rs.atmo.palettes.iter().map(|(e, p)| (*p, *e)).collect();
    for inst in &mut objects.skinned_instances {
        if inst.baked.is_none()
            && let Some(&e) = of_palette.get(&inst.palette)
        {
            inst.fx.worn = of(&rs.worn_named, h, e);
        }
    }
}
