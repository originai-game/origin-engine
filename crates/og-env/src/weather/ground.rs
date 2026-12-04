//! What the weather leaves on the ground: wetness, puddles, snow and dust.

use super::drawn::DrawnWeather;

/// What the weather has left on the ground (og.WeatherState's numbers).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ground {
    pub wetness: f32,
    pub puddles: f32,
    pub snow_depth: f32,
    pub dust: f32,
}

/// How fast the ground follows the weather (og.WeatherState's settings):
/// times in seconds, snowfall and melt in metres per minute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rates {
    pub soak_time: f32,
    pub puddle_time: f32,
    pub dry_time: f32,
    pub drain_time: f32,
    pub puddle_limit: f32,
    pub snowfall: f32,
    pub melt: f32,
    pub dust_time: f32,
    pub wash_time: f32,
}

/// The rain the ground's times are for, in mm an hour: a moderate rain
/// (og.Weather's rain at intensity 1).
pub const RAIN_RATE: f32 = 4.0;
/// The snowfall og.WeatherState.snowfall is for, in mm of water an hour.
pub const SNOW_RATE: f32 = 1.0;
/// The visibility in blowing dust og.WeatherState.dustTime is for, in
/// metres.
pub const DUST_VISIBILITY: f32 = 1000.0;

/// How hard it rains, snows and blows dust in `drawn`, against the rates
/// the ground's settings are for ([`RAIN_RATE`], [`SNOW_RATE`],
/// [`DUST_VISIBILITY`]): the share of what falls that wets the ground
/// (drizzle, rain), the share that lies as snow, and the share that settles
/// as dust, as thick as one sees through it.
pub fn falling(drawn: &DrawnWeather) -> (f32, f32, f32) {
    let p = drawn.facts.precipitation.max(0.0);
    let rain = p * drawn.fall(|f| f.wet) / RAIN_RATE;
    let snow = p * drawn.fall(|f| f.snow) / SNOW_RATE;
    let dust = drawn.fall(|f| f.dust) * DUST_VISIBILITY / drawn.facts.visibility.max(1.0);
    (rain, snow, dust)
}

/// The rules: rain soaks the ground over soakTime and, once it is more than
/// half soaked, fills the puddles over puddleTime up to puddleLimit (above
/// it they drain down to it over drainTime); without rain both dry
/// (dryTime, drainTime). Snow settles at snowfall per minute and melts at
/// melt per minute when none falls, three times as fast in rain; snow
/// keeps the ground under it from drying no faster than it would. Blowing
/// dust settles over dustTime; it stays until rain washes it off over
/// washTime. Each rate is for its reference ([`falling`]) and scales with
/// the weather drawn.
pub fn step(s: Ground, rates: &Rates, drawn: &DrawnWeather, dt: f32) -> Ground {
    let (rain, snowing, dusting) = falling(drawn);
    let (rain, snowing, dusting) = (rain.min(4.0), snowing.min(4.0), dusting.min(4.0));
    let mut o = s;
    if rain > 0.0 {
        o.wetness += dt * rain / rates.soak_time.max(0.1);
        let limit = rates.puddle_limit.clamp(0.0, 1.0);
        if s.puddles > limit {
            o.puddles = (s.puddles - dt / rates.drain_time.max(0.1)).max(limit);
        } else if s.wetness > 0.5 {
            o.puddles = (s.puddles + dt * rain / rates.puddle_time.max(0.1)).min(limit);
        }
    } else {
        o.wetness -= dt / rates.dry_time.max(0.1);
        o.puddles -= dt / rates.drain_time.max(0.1);
    }
    if snowing > 0.0 {
        o.snow_depth += dt * snowing * rates.snowfall.max(0.0) / 60.0;
    } else {
        o.snow_depth -= dt * rates.melt.max(0.0) / 60.0 * (1.0 + 2.0 * rain);
    }
    o.dust += dt * dusting / rates.dust_time.max(0.1);
    o.dust -= dt * rain / rates.wash_time.max(0.1);
    o.dust = o.dust.clamp(0.0, 1.0);
    o.wetness = o.wetness.clamp(0.0, 1.0);
    o.puddles = o.puddles.clamp(0.0, 1.0);
    o.snow_depth = o.snow_depth.max(0.0);
    o
}
