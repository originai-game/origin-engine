//! The learned model as plain arrays, and the sums that read it.
use glam::DVec3;

/// Displacement modes kept as they are stored: per mode and axis, the
/// vertices' quantised steps differenced along the vertex order, zigzagged,
/// all low bytes and then all high bytes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Modes {
    pub bytes: Vec<u8>,
    /// Metres per quantised step, one per mode.
    pub steps: Vec<f64>,
    pub vertices: usize,
}

impl Modes {
    /// Whether the bytes hold every mode.
    pub fn whole(&self) -> bool {
        self.bytes.len() == self.steps.len() * self.vertices * 6
    }

    /// Adds `scale` of a mode to `to`.
    pub fn add(&self, mode: usize, scale: f64, to: &mut [DVec3]) {
        if scale == 0.0 {
            return;
        }
        let size = self.vertices * 6;
        let (low, high) = self.bytes[mode * size..][..size].split_at(size / 2);
        let k = scale * self.steps[mode];
        for axis in 0..3 {
            let at = axis * self.vertices;
            let mut sum = 0i32;
            for ((p, l), h) in to
                .iter_mut()
                .zip(&low[at..at + self.vertices])
                .zip(&high[at..at + self.vertices])
            {
                let z = i32::from(u16::from_le_bytes([*l, *h]));
                sum += (z >> 1) ^ -(z & 1);
                p[axis] += k * f64::from(sum);
            }
        }
    }
}

/// Named vertex sets, a bit each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Groups {
    pub names: Vec<String>,
    pub bits: Vec<u64>,
}

impl Groups {
    /// The bit of a set; none for a name the model lacks.
    pub fn mask(&self, name: &str) -> u64 {
        self.names
            .iter()
            .position(|n| n == name)
            .map_or(0, |i| 1 << i)
    }
}

/// Skeleton modes, then body modes, lead the identity.
pub(super) const SKELETON: usize = 61;
pub(super) const BODY: usize = 100;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub template: Vec<DVec3>,
    pub modes: Modes,
    pub joint_names: Vec<String>,
    pub joint_parents: Vec<Option<usize>>,
    pub joint_template: Vec<DVec3>,
    /// `modes` rows of `joint_names` columns.
    pub joint_modes: Vec<DVec3>,
    /// Skeleton coefficients of one metre more height.
    pub tall: Vec<f64>,
    /// Metres of bust, waist, hip and thigh per unit of each body mode.
    pub girth_slopes: [Vec<f64>; 4],
    pub triangles: Vec<[u32; 3]>,
    pub groups: Groups,
    /// The head's vertices in the body, its triangles over them and their
    /// uvs by corner.
    pub head: Vec<u32>,
    pub head_triangles: Vec<[u32; 3]>,
    pub head_uvs: Vec<[f32; 2]>,
    pub head_groups: Groups,
    /// The bones that deform: the joints, then helpers sharing a twist.
    pub rig_names: Vec<String>,
    pub rig_controls: Vec<usize>,
    /// Four of the rig per vertex, heaviest first.
    pub bones: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub shape_names: Vec<String>,
    /// Over the head's vertices.
    pub shapes: Modes,
    pub face_names: Vec<String>,
    /// Each face's head vertices off the template's own.
    pub faces: Modes,
}

impl Model {
    /// Whether the arrays agree with each other; the reason names one that
    /// does not.
    pub fn check(&self) -> Result<(), String> {
        let (v, j, h) = (self.template.len(), self.joint_names.len(), self.head.len());
        let modes = self.modes.steps.len();
        let under = |t: &[[u32; 3]], n: usize| t.iter().flatten().all(|&i| (i as usize) < n);
        for (ok, name) in [
            (modes >= SKELETON + BODY, "modes"),
            (self.modes.vertices == v && self.modes.whole(), "modes"),
            (self.joint_parents.len() == j, "joint parents"),
            (
                self.joint_parents
                    .iter()
                    .enumerate()
                    .all(|(i, p)| p.is_none_or(|p| p < i)),
                "joint parents",
            ),
            (self.joint_template.len() == j, "joint template"),
            (self.joint_modes.len() == j * modes, "joint modes"),
            (self.tall.len() == SKELETON, "height modes"),
            (self.girth_slopes.iter().all(|g| g.len() == BODY), "girths"),
            (under(&self.triangles, v), "triangles"),
            (self.groups.bits.len() == v, "groups"),
            (self.head.iter().all(|&i| (i as usize) < v), "head"),
            (under(&self.head_triangles, h), "head triangles"),
            (self.head_uvs.len() == 3 * self.head_triangles.len(), "uvs"),
            (self.head_groups.bits.len() == h, "head groups"),
            (self.rig_names.len() >= j, "rig"),
            (self.rig_controls.len() == self.rig_names.len(), "rig"),
            (self.rig_controls.iter().all(|&c| c < j), "rig"),
            (self.bones.len() == v && self.weights.len() == v, "weights"),
            (
                self.bones
                    .iter()
                    .flatten()
                    .all(|&b| (b as usize) < self.rig_names.len()),
                "weights",
            ),
            (
                self.shapes.vertices == h
                    && self.shapes.whole()
                    && self.shapes.steps.len() == self.shape_names.len(),
                "expressions",
            ),
            (
                self.faces.vertices == h
                    && self.faces.whole()
                    && self.faces.steps.len() == self.face_names.len(),
                "faces",
            ),
        ] {
            if !ok {
                return Err(format!("the human model's {name} do not fit the rest"));
            }
        }
        Ok(())
    }

    pub(super) fn positions(&self, coefficients: &[f64]) -> Vec<DVec3> {
        let mut out = self.template.clone();
        for (i, &c) in coefficients.iter().enumerate() {
            self.modes.add(i, c, &mut out);
        }
        out
    }

    pub(super) fn joints(&self, coefficients: &[f64]) -> Vec<DVec3> {
        let mut out = self.joint_template.clone();
        for (row, &c) in self.joint_modes.chunks_exact(out.len()).zip(coefficients) {
            for (p, d) in out.iter_mut().zip(row) {
                *p += *d * c;
            }
        }
        out
    }

    /// Each named expression, over the head's vertices.
    pub(super) fn expressions(&self) -> Vec<Vec<DVec3>> {
        (0..self.shape_names.len())
            .map(|i| {
                let mut d = vec![DVec3::ZERO; self.head.len()];
                self.shapes.add(i, 1.0, &mut d);
                d
            })
            .collect()
    }

    /// A named face's head vertices, in a frame of its own.
    pub(super) fn face(&self, name: &str) -> Result<Vec<DVec3>, String> {
        let i = self.face_names.iter().position(|n| n == name);
        let i = i.ok_or_else(|| {
            let known = self.face_names.join(", ");
            format!("no face is named '{name}'; there are {known}")
        })?;
        let mut at: Vec<DVec3> = self
            .head
            .iter()
            .map(|&i| self.template[i as usize])
            .collect();
        self.faces.add(i, 1.0, &mut at);
        Ok(at)
    }

    pub(super) fn joint(&self, name: &str) -> usize {
        self.joint_names.iter().position(|n| n == name).unwrap_or(0)
    }

    /// Whether joint `i` is `top` or hangs from it.
    pub(super) fn under(&self, i: usize, top: usize) -> bool {
        core::iter::successors(Some(i), |&i| self.joint_parents[i]).any(|i| i == top)
    }
}
