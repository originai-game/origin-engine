//! A reference motion in mjlab's layout: an `.npz` (NumPy's zip of `.npy`
//! arrays, saved uncompressed by `np.savez`) of one or more clips, frame
//! after frame at `fps`, in MuJoCo's world (Z up):
//!
//! | array | shape | |
//! |---|---|---|
//! | `joint_pos`, `joint_vel` | `[T, J]` | the hinges, in the model's order |
//! | `body_pos_w`, `body_lin_vel_w`, `body_ang_vel_w` | `[T, B, 3]` | the character's bodies, in the model's order from its anchor (no world) |
//! | `body_quat_w` | `[T, B, 4]` | `w, x, y, z` |
//! | `fps` | `[1]` | frames per second |
//! | `starts`, `names` | `[C]` | each clip's first frame and name (one clip without them) |
//!
//! Read as it is: the numbers are the file's.

/// A reference motion's clips.
#[derive(Clone, Debug, Default)]
pub struct Reference<T = f32> {
    pub fps: f64,
    pub frames: usize,
    pub joints: usize,
    pub bodies: usize,
    pub joint_pos: Vec<T>,
    pub joint_vel: Vec<T>,
    pub body_pos_w: Vec<T>,
    pub body_quat_w: Vec<T>,
    pub body_lin_vel_w: Vec<T>,
    pub body_ang_vel_w: Vec<T>,
    /// Each clip's first frame, in order.
    pub starts: Vec<usize>,
    pub names: Vec<String>,
}

/// One `.npy` array: its shape and its numbers as f64 (or its strings).
pub(super) struct Array {
    pub dtype: String,
    pub shape: Vec<usize>,
    pub numbers: Vec<f64>,
    pub strings: Vec<String>,
}

pub(super) fn npy(name: &str, b: &[u8]) -> Result<Array, String> {
    let bad = |why: &str| format!("{name}: {why}");
    if !b.starts_with(b"\x93NUMPY") || b.len() < 10 {
        return Err(bad("not a .npy array"));
    }
    let (len, at) = match b[6] {
        1 => (usize::from(u16::from_le_bytes([b[8], b[9]])), 10),
        2 | 3 if b.len() >= 12 => (u32::from_le_bytes([b[8], b[9], b[10], b[11]]) as usize, 12),
        v => return Err(bad(&format!(".npy version {v}"))),
    };
    let header = b
        .get(at..at + len)
        .and_then(|h| std::str::from_utf8(h).ok())
        .ok_or_else(|| bad("its header is cut"))?;
    let data = &b[at + len..];
    let value = |key: &str| -> Result<&str, String> {
        let i = header
            .find(&format!("'{key}':"))
            .ok_or_else(|| bad(&format!("no {key}")))?;
        Ok(header[i + key.len() + 3..].trim_start())
    };
    let descr = value("descr")?;
    let descr = descr
        .strip_prefix('\'')
        .and_then(|d| d.split('\'').next())
        .ok_or_else(|| bad("its descr"))?;
    if value("fortran_order")?.starts_with("True") {
        return Err(bad("Fortran order"));
    }
    let shape = value("shape")?;
    let shape: Vec<usize> = shape
        .strip_prefix('(')
        .and_then(|s| s.split(')').next())
        .ok_or_else(|| bad("its shape"))?
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().map_err(|_| bad("its shape")))
        .collect::<Result<_, _>>()?;
    let n = shape
        .iter()
        .copied()
        .try_fold(1usize, usize::checked_mul)
        .ok_or_else(|| bad("shape overflow"))?;
    let take = |size: usize| {
        data.get(..n.checked_mul(size).ok_or_else(|| bad("size overflow"))?)
            .ok_or_else(|| bad("its data is shorter than its shape"))
    };
    let mut a = Array {
        dtype: descr.to_owned(),
        shape,
        numbers: Vec::new(),
        strings: Vec::new(),
    };
    match descr {
        "|b1" => a.numbers = take(1)?.iter().map(|&x| f64::from(x)).collect(),
        "<i4" => {
            a.numbers = take(4)?
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f64::from(i32::from_le_bytes(*c)))
                .collect()
        }
        "<f4" => {
            a.numbers = take(4)?
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f64::from(f32::from_le_bytes(*c)))
                .collect();
        }
        "<f8" => {
            a.numbers = take(8)?
                .as_chunks::<8>()
                .0
                .iter()
                .map(|c| f64::from_le_bytes(*c))
                .collect();
        }
        "<i8" => {
            a.numbers = take(8)?
                .as_chunks::<8>()
                .0
                .iter()
                .map(|c| i64::from_le_bytes(*c) as f64)
                .collect();
        }
        d if d.starts_with("<U") => {
            let chars: usize = d[2..].parse().map_err(|_| bad("its string width"))?;
            let width = chars
                .checked_mul(4)
                .filter(|&w| w > 0)
                .ok_or_else(|| bad("invalid string width"))?;
            a.strings = take(width)?
                .chunks_exact(width)
                .map(|s| {
                    s.as_chunks::<4>()
                        .0
                        .iter()
                        .map(|c| u32::from_le_bytes(*c))
                        .take_while(|c| *c != 0)
                        .filter_map(char::from_u32)
                        .collect()
                })
                .collect();
        }
        d => return Err(bad(&format!("dtype {d} is not read"))),
    }
    Ok(a)
}

/// A zip's stored entries, by name (`np.savez` stores, never compresses).
pub(super) fn entries(b: &[u8]) -> Result<Vec<(String, &[u8])>, String> {
    let u16_at = |i: usize| {
        b.get(i..i + 2)
            .map(|x| usize::from(u16::from_le_bytes([x[0], x[1]])))
    };
    let u32_at = |i: usize| {
        b.get(i..i + 4)
            .map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize)
    };
    // The end of central directory record, within the last 64 KiB.
    let eocd = (0..b.len().saturating_sub(21))
        .rev()
        .take(65_557)
        .find(|&i| b[i..].starts_with(b"PK\x05\x06"))
        .ok_or("not an .npz (zip) file")?;
    let count = u16_at(eocd + 10).ok_or("the zip is cut")?;
    let mut at = u32_at(eocd + 16).ok_or("the zip is cut")?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let cut = || "the zip's directory is cut".to_string();
        if !b.get(at..).is_some_and(|x| x.starts_with(b"PK\x01\x02")) {
            return Err(cut());
        }
        let method = u16_at(at + 10).ok_or_else(cut)?;
        let size = u32_at(at + 20).ok_or_else(cut)?;
        let (name_len, extra, comment) = (
            u16_at(at + 28).ok_or_else(cut)?,
            u16_at(at + 30).ok_or_else(cut)?,
            u16_at(at + 32).ok_or_else(cut)?,
        );
        let local = u32_at(at + 42).ok_or_else(cut)?;
        let name = b
            .get(at + 46..at + 46 + name_len)
            .and_then(|n| std::str::from_utf8(n).ok())
            .ok_or_else(cut)?
            .to_string();
        if method != 0 {
            return Err(format!(
                "{name} is compressed: save the reference with np.savez, not np.savez_compressed"
            ));
        }
        let data_at = local
            + 30
            + u16_at(local + 26).ok_or_else(cut)?
            + u16_at(local + 28).ok_or_else(cut)?;
        let data = b.get(data_at..data_at + size).ok_or_else(cut)?;
        out.push((name, data));
        at += 46 + name_len + extra + comment;
    }
    Ok(out)
}

/// A numeric array of an `.npz`: its name, shape and numbers (as f64).
pub type Named = (String, Vec<usize>, Vec<f64>);

/// An `.npz`'s numeric arrays.
pub fn arrays(bytes: &[u8]) -> Result<Vec<Named>, String> {
    entries(bytes)?
        .into_iter()
        .map(|(n, b)| {
            let n = n.strip_suffix(".npy").unwrap_or(&n).to_string();
            npy(&n, b).map(|a| (n, a.shape, a.numbers))
        })
        .collect()
}

impl Reference {
    /// The reference motion in an `.npz` file's bytes.
    pub fn parse(bytes: &[u8]) -> Result<Reference, String> {
        let arrays: Vec<(String, Array)> = entries(bytes)?
            .into_iter()
            .map(|(n, b)| {
                let n = n.strip_suffix(".npy").unwrap_or(&n).to_string();
                npy(&n, b).map(|a| (n, a))
            })
            .collect::<Result<_, _>>()?;
        let get = |name: &str| {
            arrays
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, a)| a)
                .ok_or_else(|| format!("the reference has no {name}"))
        };
        let floats = |a: &Array| a.numbers.iter().map(|&x| x as f32).collect::<Vec<f32>>();
        let joint_pos = get("joint_pos")?;
        let [frames, joints] = joint_pos.shape[..] else {
            return Err("joint_pos is not [frames, joints]".into());
        };
        let body_pos = get("body_pos_w")?;
        let [_, bodies, _] = body_pos.shape[..] else {
            return Err("body_pos_w is not [frames, bodies, 3]".into());
        };
        for (name, width) in [
            ("joint_vel", vec![frames, joints]),
            ("body_pos_w", vec![frames, bodies, 3]),
            ("body_quat_w", vec![frames, bodies, 4]),
            ("body_lin_vel_w", vec![frames, bodies, 3]),
            ("body_ang_vel_w", vec![frames, bodies, 3]),
        ] {
            if get(name)?.shape != width {
                return Err(format!("{name} is {:?}, not {width:?}", get(name)?.shape));
            }
        }
        let fps = *get("fps")?.numbers.first().ok_or("fps is empty")?;
        if fps.is_nan() || fps <= 0.0 {
            return Err(format!("fps {fps} is not positive"));
        }
        let starts: Vec<usize> = match get("starts") {
            Ok(s) => s.numbers.iter().map(|&x| x as usize).collect(),
            Err(_) => vec![0],
        };
        if starts.first() != Some(&0)
            || starts.windows(2).any(|w| w[1] <= w[0] + 1)
            || starts.last().is_some_and(|&s| s + 1 >= frames)
        {
            return Err(format!(
                "starts {starts:?} are not clips of two frames or more in {frames}"
            ));
        }
        let names = match get("names") {
            Ok(n) => n.strings.clone(),
            Err(_) => (0..starts.len()).map(|i| format!("clip {i}")).collect(),
        };
        if names.len() != starts.len() {
            return Err(format!("{} names for {} clips", names.len(), starts.len()));
        }
        Ok(Reference {
            fps,
            frames,
            joints,
            bodies,
            joint_pos: floats(joint_pos),
            joint_vel: floats(get("joint_vel")?),
            body_pos_w: floats(body_pos),
            body_quat_w: floats(get("body_quat_w")?),
            body_lin_vel_w: floats(get("body_lin_vel_w")?),
            body_ang_vel_w: floats(get("body_ang_vel_w")?),
            starts,
            names,
        })
    }
}

impl<T: Copy + Into<f64>> Reference<T> {
    /// Clip `c`'s frames, `[first, end)`.
    pub fn clip(&self, c: usize) -> std::ops::Range<usize> {
        self.starts[c]..self.starts.get(c + 1).copied().unwrap_or(self.frames)
    }

    pub fn joint_pos(&self, t: usize) -> &[T] {
        &self.joint_pos[t * self.joints..(t + 1) * self.joints]
    }
    pub fn joint_vel(&self, t: usize) -> &[T] {
        &self.joint_vel[t * self.joints..(t + 1) * self.joints]
    }
    /// Body `b`'s (0, the anchor) position at frame `t`.
    pub fn pos(&self, t: usize, b: usize) -> [f64; 3] {
        let i = (t * self.bodies + b) * 3;
        std::array::from_fn(|k| self.body_pos_w[i + k].into())
    }
    /// Body `b`'s rotation, `w, x, y, z`.
    pub fn quat(&self, t: usize, b: usize) -> [f64; 4] {
        let i = (t * self.bodies + b) * 4;
        std::array::from_fn(|k| self.body_quat_w[i + k].into())
    }
    pub fn lin_vel(&self, t: usize, b: usize) -> [f64; 3] {
        let i = (t * self.bodies + b) * 3;
        std::array::from_fn(|k| self.body_lin_vel_w[i + k].into())
    }
    pub fn ang_vel(&self, t: usize, b: usize) -> [f64; 3] {
        let i = (t * self.bodies + b) * 3;
        std::array::from_fn(|k| self.body_ang_vel_w[i + k].into())
    }
}
