//! Target-only captures. File indices are local to the jump table. Append
//! poses only after building the base database's search indices: no ordinary
//! candidate, block bound, gait label or recovery frame changes.
use super::super::reference::Array;
use super::{DQuat, DVec2, Database};

#[derive(Clone, Copy, Debug)]
pub struct Capture {
    pub entry: usize,
    pub takeoff: usize,
    pub land: usize,
    pub release: usize,
    pub height: f64,
    pub distance: f64,
    pub entry_speed: f64,
    pub takeoff_speed: f64,
}

// A broad jump can briefly pass standing height before sinking into a squat.
fn recovery(z: &[f64], entry: usize, land: usize) -> Option<usize> {
    z[land..]
        .windows(12)
        .position(|w| w.iter().all(|&v| v >= 0.95 * z[entry]))
        .map(|i| land + i)
}

impl Database {
    pub(super) fn read_jumps(
        &mut self,
        get: impl Fn(&str) -> Result<Array, String>,
    ) -> Result<(), String> {
        let column = |name: &str, dtype: &str, shape: Option<&[usize]>| {
            let a = get(name).map_err(|e| format!("{name} row 0: {e}"))?;
            if a.dtype != dtype
                || shape.map_or(a.shape.len() != 1, |s| a.shape != s)
                || a.numbers.is_empty()
            {
                let row = shape
                    .and_then(|s| s.first())
                    .zip(a.shape.first())
                    .map_or(0, |(want, got)| *want.min(got));
                return Err(format!(
                    "{name} row {row}: expected nonempty {dtype} {shape:?}, got {} {:?}",
                    a.dtype, a.shape
                ));
            }
            let width = a.shape.get(1).copied().unwrap_or(1);
            if let Some(i) = a.numbers.iter().position(|x| !x.is_finite()) {
                return Err(format!("{name} row {}: not finite", i / width));
            }
            Ok(a.numbers)
        };
        let base = self.frames;
        let ends = column("jump_ends", "<i4", None)?;
        let n = ends.len();
        let z = column("jump_root_z", "<f4", Some(&[n]))?;
        self.stand_com_z = column("jump_stand_com_z", "<f4", Some(&[]))?[0];
        if self.stand_com_z <= 0. {
            return Err("jump_stand_com_z row 0: expected positive height".into());
        }
        for (i, &end) in ends.iter().enumerate() {
            if end <= i as f64
                || end > n as f64
                || (i > 0 && ends[i - 1] > i as f64 && ends[i - 1] != end)
            {
                return Err(format!("jump_ends row {i}: invalid exclusive end {end}"));
            }
            if z[i] <= 0. {
                return Err(format!(
                    "jump_root_z row {i}: expected positive pelvis height"
                ));
            }
        }
        let entries = column("jump_entry", "<i4", None)?;
        let indices = |key| column(key, "<i4", Some(&[entries.len()]));
        let takeoff = indices("jump_takeoff")?;
        let land = indices("jump_land")?;
        let release = indices("jump_release")?;
        let metric = |key: &str| {
            let values = column(key, "<f4", Some(&[entries.len()]))?;
            if let Some(i) = values.iter().position(|&x| x < 0.) {
                return Err(format!("{key} row {i}: negative value"));
            }
            Ok(values)
        };
        let height = metric("jump_height")?;
        let distance = metric("jump_distance")?;
        let entry_speed = metric("jump_entry_speed")?;
        let takeoff_speed = metric("jump_takeoff_speed")?;
        for (i, &e) in entries.iter().enumerate() {
            if e < 0. || e >= n as f64 || (i > 0 && entries[i - 1] >= e) {
                return Err(format!(
                    "jump_entry row {i}: expected sorted frame inside jump table"
                ));
            }
            let end = ends[e as usize];
            for (field, x, min) in [
                ("jump_takeoff", takeoff[i], e + 1.),
                ("jump_land", land[i], takeoff[i] + 1.),
                ("jump_release", release[i], land[i]),
            ] {
                if x < min || x >= end {
                    return Err(format!("{field} row {i}: expected frame in {min}..{end}"));
                }
            }
            let recovered = recovery(&z[..end as usize], e as usize, land[i] as usize);
            if recovered != Some(release[i] as usize) {
                return Err(format!(
                    "jump_release row {i}: expected first 95% pelvis recovery, got {}",
                    release[i]
                ));
            }
            if i > 0 && release[i - 1] > e {
                return Err(format!("jump_entry row {i}: overlaps previous recovery"));
            }
            let c = Capture {
                entry: base + e as usize,
                takeoff: base + takeoff[i] as usize,
                land: base + land[i] as usize,
                release: base + release[i] as usize,
                height: height[i],
                distance: distance[i],
                entry_speed: entry_speed[i],
                takeoff_speed: takeoff_speed[i],
            };
            self.jumps.push(c);
        }
        let matrix = |key, width| column(key, "<f4", Some(&[n, width]));
        for (i, &[w, x, y, z]) in matrix("jump_root_local", 4)?
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
        {
            let q = DQuat::from_xyzw(x, y, z, w);
            if (q.length_squared() - 1.).abs() > 1e-4 {
                return Err(format!("jump_root_local row {i}: not a unit rotation"));
            }
            self.local.push(q);
        }
        self.z.extend(z);
        self.angles.extend(
            matrix("jump_joints", self.joints)?
                .into_iter()
                .map(|x| x as f32),
        );
        self.features.extend(
            matrix("jump_features", self.scale.len())?
                .into_iter()
                .map(|x| x as f32),
        );
        self.step.extend(
            matrix("jump_step_xy", 2)?
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(DVec2::from),
        );
        self.yaw.extend(
            column("jump_step_yaw", "<f4", Some(&[n]))?
                .into_iter()
                .map(|x| x as f32),
        );
        self.ends
            .extend(ends.into_iter().map(|x| base + x as usize));
        self.valid.resize(base + n, false);
        self.until.resize(base + n, 0);
        for c in &self.jumps {
            self.until[c.entry..c.release].fill(c.release);
        }
        Ok(())
    }
}

mod attempt;
pub(super) use attempt::Attempts;
pub use attempt::{JumpAttempt, JumpDecision, JumpReport, JumpTarget};
#[cfg(test)]
mod tests;
