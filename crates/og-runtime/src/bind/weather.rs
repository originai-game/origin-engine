//! og.weather (the R4 round): og.Weather drawn and og.WeatherState
//! simulated in the tick. The weather drawn (og.Weather's readonly fields,
//! `og_env::weather::DrawnWeather`) follows the game's kind, intensity and
//! overrides over og.Weather.change, so a switch builds the new weather as
//! the old one thins out and each physical fact (cover, visibility,
//! precipitation, wind, gusts, lightning) moves on its own; the ground
//! (wetness, puddles, lying snow and dust) follows the weather drawn, and
//! its lightning strikes at random ticks from a stream forked from og.Rng
//! and kept in the state, so a replay, a restore and every host strike
//! alike, each strike telling how far from og.Camera it landed and how late
//! its thunder comes. og.WeatherState and og.LightningStrike are lazy
//! (crate::engine::lazy): until a game names one, or its weather would
//! leave something on the ground or strike ([`before_tick`]), this system
//! draws the weather alone and the world keeps its type table. A weather of the game's
//! own (og.Weather.form: an og.WeatherForm on an entity, lazy as well) is
//! drawn in a kind's place, as the weather after the kinds' by its entity's
//! index. The records are
//! written field by field in their packed bytes. Plain f32 arithmetic and
//! og-core's deterministic functions only, so every host computes the same
//! bits.

use crate::bind::physics_ext::Reader;
use crate::host::codec::{Kind, Layout};
use crate::host::wire::{self, record};
use glam::Vec3;
use og_ecs::{Entity, SchemaId, SystemContext, SystemDesc, World};
use og_env::weather::{
    DrawnWeather, Ground, Rates, WeatherFacts, WeatherForm, WeatherKind, disc, shelter_fall, step,
    thunder_delay,
};
use std::collections::BTreeMap;

pub(crate) const STATE: &str = "og.WeatherState";
pub(crate) const STRIKE: &str = "og.LightningStrike";
pub(crate) const SYSTEM: &str = "og.weather";
const WEATHER: &str = "og.Weather";
const CAMERA: &str = "og.Camera";
/// og.WeatherState and its event, registered together (crate::engine::lazy).
pub(crate) const RECORDS: [&str; 2] = [STATE, STRIKE];

/// og.WeatherState's settings as the ground's rates.
fn rates(state: &record::WeatherState) -> Rates {
    Rates {
        soak_time: state.soak_time,
        puddle_time: state.puddle_time,
        dry_time: state.dry_time,
        drain_time: state.drain_time,
        puddle_limit: state.puddle_limit,
        snowfall: state.snowfall,
        melt: state.melt,
        dust_time: state.dust_time,
        wash_time: state.wash_time,
    }
}

/// The id of the weather the og.WeatherForm on entity `bits` declares:
/// after the kinds', by the entity's index.
fn form_id(bits: u64) -> u32 {
    (WeatherKind::ALL.len() as u32).wrapping_add(Entity::from_bits(bits).index())
}

/// The weather og.Weather names: the og.WeatherForm on `form` (`forms`
/// reads it; none for no entity or one without it), or `kind`'s.
fn named(
    kind: wire::WeatherKind,
    form: u64,
    forms: &dyn Fn(u64) -> Option<record::WeatherForm>,
) -> WeatherForm {
    match forms(form) {
        Some(r) => crate::bind::forms::weather(&r, form_id(form)),
        None => crate::bind::forms::weather_kind(kind).form(),
    }
}

/// og.Weather's overrides (0: the kind's).
fn overrides(w: &record::Weather) -> WeatherFacts {
    WeatherFacts {
        cover: w.cover,
        visibility: w.visibility,
        precipitation: w.precipitation,
        wind: w.wind,
        gust: w.gust,
        lightning: w.lightning,
    }
}

/// The facts og.Weather draws: its readonly fields, or before the first
/// tick wrote them, its kind's as they are (a form's are drawn from the
/// first tick).
pub(crate) fn facts(w: &record::Weather) -> WeatherFacts {
    if w.drawn_intensity < 0.0 {
        let kind = crate::bind::forms::weather_kind(w.kind).form();
        return DrawnWeather::now(&kind, w.intensity, &overrides(w)).facts;
    }
    WeatherFacts {
        cover: w.drawn_cover,
        visibility: w.drawn_visibility,
        precipitation: w.drawn_precipitation,
        wind: w.drawn_wind,
        gust: w.drawn_gust,
        lightning: w.drawn_lightning,
    }
}

/// The weather og.Weather draws: its readonly fields, or before the first
/// tick wrote them, the game's weather as it is. `forms` reads the
/// og.WeatherForm on an entity.
pub(crate) fn drawn(
    w: &record::Weather,
    forms: &dyn Fn(u64) -> Option<record::WeatherForm>,
) -> DrawnWeather {
    if w.drawn_intensity < 0.0 {
        return DrawnWeather::now(&named(w.kind, w.form, forms), w.intensity, &overrides(w));
    }
    DrawnWeather {
        kind: named(w.drawn_kind, w.drawn_form, forms),
        intensity: w.drawn_intensity,
        fading_kind: named(w.fading_kind, w.fading_form, forms),
        fading_intensity: w.fading_intensity,
        settling: w.settling,
        facts: facts(w),
    }
}

/// og.Weather's drawn weather as `r` reads it, none in a world without.
pub(crate) fn drawn_now(
    eng: &crate::engine::Engine,
    r: &Reader<'_>,
) -> Result<Option<DrawnWeather>, String> {
    let st = eng.state.borrow();
    let Some(w) = r.declared_resource::<record::Weather>(st.layouts.get(WEATHER))? else {
        return Ok(None);
    };
    let forms = if [w.form, w.drawn_form, w.fading_form] == [0; 3] {
        Vec::new()
    } else {
        r.typed_rows::<record::WeatherForm>(st.layouts.get(crate::bind::forms::WEATHER))?
    };
    let form = |e: u64| {
        forms
            .iter()
            .find(|(on, _)| *on == e)
            .map(|(_, f)| f.clone())
    };
    Ok(Some(drawn(&w, &form)))
}

/// The way shelter is looked for now, as the drawn shelter map does
/// (`shelter_fall`): straight down in a world without weather.
fn fall(eng: &crate::engine::Engine, r: &Reader<'_>) -> Result<Vec3, String> {
    let Some(drawn) = drawn_now(eng, r)? else {
        return Ok(Vec3::NEG_Y);
    };
    let st = eng.state.borrow();
    let weather = r.declared_resource::<record::Weather>(st.layouts.get(WEATHER))?;
    let wind = r.declared_resource::<record::Wind>(st.layouts.get("og.Wind"))?;
    let wind = crate::bind::wind::WorldWind::of(wind.as_ref(), weather.as_ref());
    Ok(shelter_fall(drawn.velocity(wind.velocity)))
}

/// How far og.atmosphere.exposureAt looks for cover, in metres.
const COVER_REACH: f32 = 100.0;

/// How far its rays fan from the fall, over their length: as wide as the
/// drawn drip line's soft edge (0.4 m) under a roof 3 m up. They leave from
/// the point itself, so ground sloping beside it does not cover it.
const COVER_FAN: f32 = 1.0 / 15.0;

/// The way one engine's rays look for cover now.
pub(crate) struct Cover([Vec3; 5]);

impl Cover {
    pub(crate) fn of(eng: &crate::engine::Engine, r: &Reader<'_>) -> Result<Cover, String> {
        let up = -fall(eng, r)?;
        // Level leans, a 2D world's in its plane.
        let side = if eng.state.borrow().profile == og_physics::PROFILE_2D {
            Vec3::X * 0.5
        } else {
            Vec3::Z
        };
        let leans = [Vec3::ZERO, Vec3::X, Vec3::NEG_X, side, -side];
        Ok(Cover(leans.map(|l| up + l * COVER_FAN)))
    }

    /// The share of the rays from `point` against the fall that meet no
    /// collider.
    pub(crate) fn open(
        &self,
        rays: &og_physics::Rays<'_>,
        point: Vec3,
        filter: og_physics::QueryFilter,
    ) -> og_core::Result<f32> {
        let mut open = 0u8;
        for direction in self.0 {
            let hit = rays.cast(&og_physics::RaycastDesc {
                // (A hair up: a point on a floor is not in it.)
                origin: point + Vec3::Y * 0.02,
                direction,
                max_distance: COVER_REACH,
                solid: true,
                filter,
            })?;
            open += u8::from(hit.is_none());
        }
        Ok(f32::from(open) / self.0.len() as f32)
    }
}

/// `og.atmosphere.exposureAt` ([`Cover::open`]).
pub fn og_atmosphere_exposure_at(
    world: u32,
    point: &[u8],
    filter: Option<&[u8]>,
) -> Result<f32, String> {
    let point: Vec3 = wire::decode(Some(point), "point")?;
    if !point.is_finite() {
        return Err("point is not finite".to_string());
    }
    let filter = crate::bind::modules::filter(wire::decode(filter, "filter")?)?;
    let eng = crate::engine::engine(world)?;
    let cover = Cover::of(&eng, &Reader::of(&eng, world)?)?;
    crate::bind::modules::query(world)?
        .with_rays(|rays| cover.open(rays, point, filter))
        .map_err(|e| e.to_string())
}

/// Where a field of `kind` lies in a record's packed bytes.
pub(crate) fn offset(layout: &Layout, key: &str, kind: Kind) -> Result<usize, String> {
    match layout.slot(key) {
        Some((f, at)) if f.kind == kind => Ok(at),
        Some((f, _)) => Err(format!(
            "'{}.{key}' is a {:?}, not a {kind:?}",
            layout.schema, f.kind
        )),
        None => Err(format!("'{}' has no field '{key}'", layout.schema)),
    }
}

/// `words` written little-endian at `at` in `bytes`.
pub(crate) fn put(bytes: &mut [u8], at: usize, words: &[u32]) {
    for (i, w) in words.iter().enumerate() {
        bytes[at + 4 * i..at + 4 * i + 4].copy_from_slice(&w.to_le_bytes());
    }
}

fn vec3(v: Vec3) -> [u32; 3] {
    [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()]
}

/// og.Weather's drawn fields' offsets.
struct WeatherSlots {
    drawn_kind: usize,
    drawn_form: usize,
    drawn_intensity: usize,
    fading_kind: usize,
    fading_form: usize,
    fading_intensity: usize,
    settling: usize,
    cover: usize,
    visibility: usize,
    precipitation: usize,
    wind: usize,
    gust: usize,
    lightning: usize,
}

impl WeatherSlots {
    fn of(l: &Layout) -> Result<WeatherSlots, String> {
        Ok(WeatherSlots {
            drawn_kind: offset(l, "drawnKind", Kind::Enum)?,
            drawn_form: offset(l, "drawnForm", Kind::Entity)?,
            drawn_intensity: offset(l, "drawnIntensity", Kind::F32)?,
            fading_kind: offset(l, "fadingKind", Kind::Enum)?,
            fading_form: offset(l, "fadingForm", Kind::Entity)?,
            fading_intensity: offset(l, "fadingIntensity", Kind::F32)?,
            settling: offset(l, "settling", Kind::F32)?,
            cover: offset(l, "drawnCover", Kind::F32)?,
            visibility: offset(l, "drawnVisibility", Kind::F32)?,
            precipitation: offset(l, "drawnPrecipitation", Kind::F32)?,
            wind: offset(l, "drawnWind", Kind::F32)?,
            gust: offset(l, "drawnGust", Kind::F32)?,
            lightning: offset(l, "drawnLightning", Kind::F32)?,
        })
    }

    /// `d` into og.Weather's drawn fields. A weather is written as its
    /// kind, or as the entity among `forms` (og.Weather's form, drawnForm
    /// and fadingForm) that declares it, its kind then clear.
    fn write(&self, bytes: &mut [u8], d: &DrawnWeather, forms: [u64; 3]) {
        let f = |x: f32| [x.to_bits()];
        let name = |id: u32| match forms.iter().find(|e| **e != 0 && form_id(**e) == id) {
            Some(e) => (0, *e),
            None if (id as usize) < WeatherKind::ALL.len() => (id, 0),
            None => (0, 0),
        };
        let entity = |e: u64| [e as u32, (e >> 32) as u32];
        let (kind, form) = name(d.kind.id);
        put(bytes, self.drawn_kind, &[kind]);
        put(bytes, self.drawn_form, &entity(form));
        put(bytes, self.drawn_intensity, &f(d.intensity));
        let (kind, form) = name(d.fading_kind.id);
        put(bytes, self.fading_kind, &[kind]);
        put(bytes, self.fading_form, &entity(form));
        put(bytes, self.fading_intensity, &f(d.fading_intensity));
        put(bytes, self.settling, &f(d.settling));
        put(bytes, self.cover, &f(d.facts.cover));
        put(bytes, self.visibility, &f(d.facts.visibility));
        put(bytes, self.precipitation, &f(d.facts.precipitation));
        put(bytes, self.wind, &f(d.facts.wind));
        put(bytes, self.gust, &f(d.facts.gust));
        put(bytes, self.lightning, &f(d.facts.lightning));
    }
}

/// og.WeatherState's written fields' offsets.
struct StateSlots {
    wetness: usize,
    puddles: usize,
    snow_depth: usize,
    dust: usize,
    strikes: usize,
    last_strike: usize,
    strike_position: usize,
    stream: usize,
}

impl StateSlots {
    fn of(l: &Layout) -> Result<StateSlots, String> {
        Ok(StateSlots {
            wetness: offset(l, "wetness", Kind::F32)?,
            puddles: offset(l, "puddles", Kind::F32)?,
            snow_depth: offset(l, "snowDepth", Kind::F32)?,
            dust: offset(l, "dust", Kind::F32)?,
            strikes: offset(l, "strikes", Kind::U32)?,
            last_strike: offset(l, "lastStrike", Kind::U32)?,
            strike_position: offset(l, "strikePosition", Kind::Vector3)?,
            stream: offset(l, "stream", Kind::U32)?,
        })
    }
}

/// og.LightningStrike's fields' offsets, and its bytes with every field at
/// its default.
struct StrikeSlots {
    blank: Vec<u8>,
    position: usize,
    strike: usize,
    distance: usize,
    thunder_delay: usize,
}

impl StrikeSlots {
    fn of(l: &Layout) -> Result<StrikeSlots, String> {
        Ok(StrikeSlots {
            blank: l.encode(None, None)?,
            position: offset(l, "position", Kind::Vector3)?,
            strike: offset(l, "strike", Kind::U32)?,
            distance: offset(l, "distance", Kind::F32)?,
            thunder_delay: offset(l, "thunderDelay", Kind::F32)?,
        })
    }
}

/// What og.weather reads and writes: the layouts and their fields' offsets,
/// resolved once.
struct Records {
    weather: (SchemaId, Layout, WeatherSlots),
    /// og.WeatherForm's, read once a game names it.
    form: Option<Layout>,
    state: (Layout, StateSlots),
    strike: StrikeSlots,
    camera: Option<Layout>,
}

/// Schedules og.weather, after the game's systems (it is added after
/// them): the weather they set this tick is drawn from it, the first tick
/// taking it as it is, and they read the state and strikes it left. It
/// writes og.Weather's drawn fields, reads og.Camera where a strike is
/// heard, and is granted og.WeatherState, og.LightningStrike and
/// og.WeatherForm when a game names them ([`enable`]).
pub(crate) fn install(world: &mut World, layouts: &BTreeMap<String, Layout>) -> Result<(), String> {
    let (Some(state), Some(strike), Some(weather)) = (
        layouts.get(STATE).cloned(),
        layouts.get(STRIKE).cloned(),
        layouts.get(WEATHER).cloned(),
    ) else {
        return Ok(());
    };
    // A world without og.Weather has no weather to draw.
    let Ok(weather_id) = world.id_by_name(WEATHER) else {
        return Ok(());
    };
    let mut reads = vec![];
    for name in [<og_core::Rng as og_core::Reflect>::NAME, CAMERA] {
        if world.id_by_name(name).is_ok() {
            reads.push(name.to_string());
        }
    }
    let camera = reads
        .iter()
        .any(|r| r == CAMERA)
        .then(|| layouts.get(CAMERA).cloned())
        .flatten();
    let records = Records {
        weather: (weather_id, weather.clone(), WeatherSlots::of(&weather)?),
        form: layouts.get(crate::bind::forms::WEATHER).cloned(),
        state: (state.clone(), StateSlots::of(&state)?),
        strike: StrikeSlots::of(&strike)?,
        camera,
    };
    world
        .add_system(
            SystemDesc {
                name: SYSTEM.into(),
                reads,
                writes: vec![WEATHER.into()],
                ..Default::default()
            },
            move |ctx| run(ctx, &records),
        )
        .map_err(|e| e.reason().to_string())
}

/// The lazy records' grant: og.weather writes the state, sends strikes and
/// reads the weathers a game declares.
pub(crate) fn enable(world: &mut World, name: &str) -> og_core::Result<()> {
    world.grant(SYSTEM, &[name])
}

/// As a tick starts: a 3D world nothing restyles takes og.WeatherState once
/// its weather would leave something on dry ground or strike
/// (og.Weather.settles).
pub(crate) fn before_tick(eng: &crate::engine::Engine, world: &mut World) {
    if world.id_by_name(STATE).is_err()
        && settles(eng, &Reader::World(world)).unwrap_or(false)
    {
        // (A record without a layout stays unregistered, as og.WindState.)
        let _ = crate::engine::lazy::ensure(eng, world, STATE);
    }
}

fn settles(eng: &crate::engine::Engine, r: &Reader<'_>) -> Result<bool, String> {
    let Some(drawn) = drawn_now(eng, r)? else {
        return Ok(false);
    };
    let dry = Ground::default();
    let left = step(dry, &rates(&Default::default()), &drawn, 1.0);
    if left == dry && drawn.facts.lightning <= 0.0 {
        return Ok(false);
    }
    let st = eng.state.borrow();
    let weather = r.declared_resource::<record::Weather>(st.layouts.get(WEATHER))?;
    Ok(st.profile != og_physics::PROFILE_2D
        && weather.is_some_and(|w| w.settles)
        && crate::present::fx::look::unstyled(
            r.declared_resource(st.layouts.get("og.Stylise"))?.as_ref(),
            r.declared_resource(st.layouts.get("og.MaterialStyle"))?
                .as_ref(),
        ))
}

/// One tick of og.Weather's drawn weather towards the game's: written back
/// only when it moved.
fn draw(ctx: &mut SystemContext<'_>, records: &Records, dt: f32) -> Result<DrawnWeather, String> {
    let (id, layout, slots) = &records.weather;
    let mut bytes = ctx.resource_bytes(*id).map_err(|e| e.to_string())?;
    let w: record::Weather = layout.read(&bytes)?;
    // The og.WeatherForm on an entity, once a game has named the component
    // (og.weather is granted it then).
    let forms = |bits: u64| {
        if bits == 0 {
            return None;
        }
        let form = records.form.as_ref()?;
        let id = ctx.id_by_name(crate::bind::forms::WEATHER).ok()?;
        let bytes = ctx.get_bytes(Entity::from_bits(bits), id).ok()?;
        form.read::<record::WeatherForm>(&bytes).ok()
    };
    let was = drawn(&w, &forms);
    let next = if w.drawn_intensity < 0.0 {
        was
    } else {
        was.follow(
            &named(w.kind, w.form, &forms),
            w.intensity,
            &overrides(&w),
            w.change,
            dt,
        )
    };
    if w.drawn_intensity >= 0.0 && next == was {
        return Ok(next);
    }
    slots.write(&mut bytes, &next, [w.form, w.drawn_form, w.fading_form]);
    ctx.set_resource_bytes(*id, &bytes)
        .map_err(|e| e.to_string())?;
    Ok(next)
}

/// Where og.Camera stands, the listener a strike is heard from (the world's
/// origin without one).
fn listener(ctx: &SystemContext<'_>, camera: Option<&Layout>) -> Vec3 {
    camera
        .and_then(|l| {
            let id = ctx.id_by_name(CAMERA).ok()?;
            let bytes = ctx.resource_bytes(id).ok()?;
            l.read::<record::Camera>(&bytes).ok()
        })
        .map_or(Vec3::ZERO, |c| c.position)
}

fn run(ctx: &mut SystemContext<'_>, records: &Records) -> og_core::Result<()> {
    let invalid = |e: String| og_core::Error::new(og_core::ErrorKind::Invalid, e);
    let time = ctx.time();
    let drawn = draw(ctx, records, time.dt()).map_err(invalid)?;
    let Ok(id) = ctx.id_by_name(STATE) else {
        return Ok(());
    };
    let (state, slots) = &records.state;
    let mut bytes = ctx.resource_bytes(id)?;
    let row = state
        .read::<record::WeatherState>(&bytes)
        .map_err(invalid)?;
    let was = bytes.clone();
    let next = step(
        Ground {
            wetness: row.wetness,
            puddles: row.puddles,
            snow_depth: row.snow_depth,
            dust: row.dust,
        },
        &rates(&row),
        &drawn,
        time.dt(),
    );
    put(&mut bytes, slots.wetness, &[next.wetness.to_bits()]);
    put(&mut bytes, slots.puddles, &[next.puddles.to_bits()]);
    put(&mut bytes, slots.snow_depth, &[next.snow_depth.to_bits()]);
    put(&mut bytes, slots.dust, &[next.dust.to_bits()]);
    let rate = drawn.facts.lightning.max(0.0);
    if rate > 0.0 {
        let mut rng = og_core::Rng::default();
        match row.stream {
            // The first draw: forked from the world's generator, so the
            // game's own sequence is not disturbed.
            0 => rng = ctx.resource::<og_core::Rng>()?.fork(SYSTEM),
            kept => rng.restore(kept),
        }
        // A strike this tick with probability rate per minute times dt.
        if (rng.next_f64() as f32) < rate / 60.0 * time.dt() {
            let (x, z) = disc(&mut rng);
            let r = row.lightning_radius.max(0.0);
            let at = row.lightning_center + Vec3::new(x * r, 0.0, z * r);
            let n = row.strikes + 1;
            put(&mut bytes, slots.strikes, &[n]);
            put(&mut bytes, slots.last_strike, &[time.tick as u32]);
            put(&mut bytes, slots.strike_position, &vec3(at));
            if let Ok(event) = ctx.id_by_name(STRIKE) {
                let s = &records.strike;
                let distance = at.distance(listener(ctx, records.camera.as_ref()));
                let mut e = s.blank.clone();
                put(&mut e, s.position, &vec3(at));
                put(&mut e, s.strike, &[n]);
                put(&mut e, s.distance, &[distance.to_bits()]);
                put(
                    &mut e,
                    s.thunder_delay,
                    &[thunder_delay(distance).to_bits()],
                );
                ctx.send_bytes(event, &e)?;
            }
        }
        put(&mut bytes, slots.stream, &[rng.save()]);
    }
    if bytes != was {
        ctx.set_resource_bytes(id, &bytes)?;
    }
    Ok(())
}
