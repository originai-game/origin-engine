//! A world server's configuration: the worlds it serves, the interest grid,
//! the rates and caps, and the movement rules each avatar kind is held to.
//! Read from a JSON file (`og world-server --config F`):
//!
//! ```json
//! {
//!   "worlds": ["main", "plaza"],
//!   "cellSize": 128,
//!   "radius": 2,
//!   "maxVisible": 64,
//!   "tickHz": 20,
//!   "bytesPerSecond": 32768,
//!   "maxPlayers": 2000,
//!   "teleport": "any",
//!   "authority": "validate",
//!   "bounds": [-1e7, -1e4, -1e7, 1e7, 1e4, 1e7],
//!   "kinds": { "0": { "maxSpeed": 60 } }
//! }
//! ```
//!
//! `authority` is `validate` (each client moves its avatar and the server
//! checks every move against the rules) or `simulate` (the server moves
//! every avatar itself from its client's input, [`crate::sim`], and the
//! client predicts).

use crate::protocol::Authority;
use serde_json::Value;

/// The movement rules of one avatar kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KindRules {
    /// The fastest the avatar moves, m/s, between two accepted states.
    pub max_speed: f32,
}

impl Default for KindRules {
    fn default() -> KindRules {
        KindRules { max_speed: 60.0 }
    }
}

/// Whether a jump past the speed rule is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeleportPolicy {
    Any,
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// The worlds clients may join; empty takes any name.
    pub worlds: Vec<String>,
    pub cell_size: f64,
    pub radius: i32,
    pub max_visible: usize,
    pub tick_hz: u32,
    pub bytes_per_second: usize,
    pub max_players: usize,
    pub teleport: TeleportPolicy,
    /// Who moves the avatars.
    pub authority: Authority,
    pub bounds_min: [f64; 3],
    pub bounds_max: [f64; 3],
    /// Rules by kind; a kind not named takes kind 0's (or the default).
    pub kinds: Vec<(u32, KindRules)>,
    /// How long a lost client's avatar waits for it to come back, in ticks.
    pub linger_ticks: u32,
    /// The most events a second one client sends.
    pub events_per_second: u32,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            worlds: Vec::new(),
            cell_size: 128.0,
            radius: 2,
            max_visible: 64,
            tick_hz: 20,
            bytes_per_second: 32 * 1024,
            max_players: 2000,
            teleport: TeleportPolicy::Any,
            authority: Authority::Validate,
            bounds_min: [-1.0e7, -1.0e4, -1.0e7],
            bounds_max: [1.0e7, 1.0e4, 1.0e7],
            kinds: Vec::new(),
            linger_ticks: 200,
            events_per_second: 10,
        }
    }
}

impl Config {
    pub fn rules(&self, kind: u32) -> KindRules {
        let find = |k| self.kinds.iter().find(|(n, _)| *n == k).map(|(_, r)| *r);
        find(kind).or_else(|| find(0)).unwrap_or_default()
    }

    pub fn serves(&self, world: &str) -> bool {
        self.worlds.is_empty() || self.worlds.iter().any(|w| w == world)
    }

    /// Read a `world-server` JSON configuration document.
    pub fn parse(text: &str) -> Result<Config, String> {
        let root: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let obj = root
            .as_object()
            .ok_or_else(|| "world-server config must be a JSON object".to_string())?;
        let mut c = Config::default();
        let num = |v: &Value, key: &str| -> Result<f64, String> {
            v.as_f64()
                .filter(|n| n.is_finite())
                .ok_or_else(|| format!("{key} takes a finite number"))
        };
        for (key, value) in obj {
            let at = |m: &str| format!("{key} {m}");
            match key.as_str() {
                "worlds" => {
                    let arr = value
                        .as_array()
                        .ok_or_else(|| at("takes an array of strings"))?;
                    c.worlds = arr
                        .iter()
                        .map(|v| {
                            v.as_str()
                                .map(str::to_string)
                                .ok_or_else(|| at("takes an array of strings"))
                        })
                        .collect::<Result<_, _>>()?;
                }
                "cellSize" => c.cell_size = positive(num(value, key)?, &at)?,
                "radius" => c.radius = whole(num(value, key)?, 0.0, 8.0, &at)? as i32,
                "maxVisible" => c.max_visible = whole(num(value, key)?, 1.0, 1024.0, &at)? as usize,
                "tickHz" => c.tick_hz = whole(num(value, key)?, 1.0, 60.0, &at)? as u32,
                "bytesPerSecond" => {
                    c.bytes_per_second = whole(num(value, key)?, 1024.0, 1.0e8, &at)? as usize
                }
                "maxPlayers" => c.max_players = whole(num(value, key)?, 1.0, 1.0e6, &at)? as usize,
                "lingerTicks" => c.linger_ticks = whole(num(value, key)?, 0.0, 1.0e5, &at)? as u32,
                "eventsPerSecond" => {
                    c.events_per_second = whole(num(value, key)?, 0.0, 1000.0, &at)? as u32
                }
                "teleport" => {
                    c.teleport = match value.as_str() {
                        Some("any") => TeleportPolicy::Any,
                        Some("none") => TeleportPolicy::None,
                        _ => return Err(at("takes `\"any\"` or `\"none\"`")),
                    }
                }
                "authority" => {
                    c.authority = match value.as_str() {
                        Some("validate") => Authority::Validate,
                        Some("simulate") => Authority::Simulate,
                        _ => return Err(at("takes `\"validate\"` or `\"simulate\"`")),
                    }
                }
                "bounds" => {
                    let arr = value.as_array().ok_or_else(|| at("takes 6 numbers"))?;
                    if arr.len() != 6 {
                        return Err(at("takes 6 numbers"));
                    }
                    let v = arr
                        .iter()
                        .map(|x| num(x, key))
                        .collect::<Result<Vec<_>, _>>()?;
                    c.bounds_min = [v[0], v[1], v[2]];
                    c.bounds_max = [v[3], v[4], v[5]];
                    if (0..3).any(|a| c.bounds_min[a] >= c.bounds_max[a]) {
                        return Err(at("takes a min below its max on every axis"));
                    }
                }
                "kinds" => {
                    let map = value
                        .as_object()
                        .ok_or_else(|| at("takes an object mapping kind id to rules"))?;
                    for (k_str, rules_val) in map {
                        let k: u32 = k_str
                            .parse()
                            .map_err(|_| at(&format!("invalid kind id `{k_str}`")))?;
                        let rules_obj = rules_val
                            .as_object()
                            .ok_or_else(|| at(&format!("kind `{k_str}` must be an object")))?;
                        let mut r = KindRules::default();
                        for (field, fv) in rules_obj {
                            match field.as_str() {
                                "maxSpeed" => {
                                    r.max_speed = positive(num(fv, "maxSpeed")?, &|m| {
                                        format!("kinds.{k_str}.maxSpeed {m}")
                                    })? as f32
                                }
                                other => {
                                    return Err(at(&format!(
                                        "kind `{k_str}` has no field `{other}`"
                                    )));
                                }
                            }
                        }
                        c.kinds.retain(|(n, _)| *n != k);
                        c.kinds.push((k, r));
                    }
                }
                _ => return Err(format!("no setting `{key}`")),
            }
        }
        Ok(c)
    }
}

fn positive(v: f64, at: &dyn Fn(&str) -> String) -> Result<f64, String> {
    if v.is_finite() && v > 0.0 {
        Ok(v)
    } else {
        Err(at("takes a number above 0"))
    }
}

fn whole(v: f64, lo: f64, hi: f64, at: &dyn Fn(&str) -> String) -> Result<f64, String> {
    if v.fract() == 0.0 && (lo..=hi).contains(&v) {
        Ok(v)
    } else {
        Err(at(&format!("takes a whole number from {lo} to {hi}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_authority_is_validate_unless_the_file_says_simulate() {
        assert_eq!(Config::parse("{}").unwrap().authority, Authority::Validate);
        let named = |a: &str| Config::parse(&format!(r#"{{ "authority": {a} }}"#));
        assert_eq!(
            named(r#""validate""#).unwrap().authority,
            Authority::Validate
        );
        assert_eq!(
            named(r#""simulate""#).unwrap().authority,
            Authority::Simulate
        );
        assert_eq!(
            named(r#""server""#).unwrap_err(),
            r#"authority takes `"validate"` or `"simulate"`"#
        );
        assert!(named("1").is_err());
    }
}
